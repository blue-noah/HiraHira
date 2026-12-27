use super::*;
use crate::unpack::unpack;

const FILE: &[u8] = include_bytes!("../../../../assets/build/amiga/loader.hhl");

/// Section `index` of `loader.hhl` in `file`: its bytes packed and its size unpacked.
fn section(file: &[u8], index: usize) -> Option<(&[u8], usize)> {
    let (offset, packed, size) = entry(file, index)?;
    Some((file.get(offset..offset + packed)?, size))
}

/// From `from` to `to` by `share` 256ths.
fn mix(from: Rgb, to: Rgb, share: u32) -> Rgb {
    let share = share.min(256);
    core::array::from_fn(|channel| {
        let value = (u32::from(from[channel]) * (256 - share) + u32::from(to[channel]) * share) / 256;
        u8::try_from(value).unwrap_or(u8::MAX)
    })
}

/// The colour `rgb` at `level` sixteenths of its light, the rest of the way towards the washi
/// `veil`: the game fades out to the paper and back in from it.
fn toward(rgb: Rgb, veil: Rgb, level: u32) -> Rgb {
    Veil::new(veil, level).apply(rgb)
}

/// The high and the low nibbles of `rgb`, as `LOCT` wants them.
const fn nibbles(rgb: Rgb) -> (u16, u16) {
    let [r, g, b] = rgb;
    let high = ((r as u16) >> 4) << 8 | ((g as u16) >> 4) << 4 | (b as u16) >> 4;
    let low = ((r as u16) & 15) << 8 | ((g as u16) & 15) << 4 | (b as u16) & 15;
    (high, low)
}

fn unpacked(index: usize) -> Vec<u8> {
    let (packed, size) = section(FILE, index).unwrap();
    let mut bytes = vec![0; size];
    assert_eq!(unpack(packed, &mut bytes), Some(size));
    bytes
}

#[test]
fn a_long_packet_arrives_little_by_little_but_never_all_before_it_is_back() {
    let left = |fields| {
        let read = (0, 32_000);
        Estimate { fields, read, rate: Some((320, 1)), coming: Some((16_000, 100)), ..Estimate::default() }
            .fields_left()
    };
    assert_eq!([100, 110, 147, 1000].map(left), [Some(100), Some(90), Some(53), Some(53)]);
}

#[test]
fn the_sprites_are_32_wide_whatever_the_system_chose() {
    assert_eq!((sprite_fmode(0x000F), sprite_fmode(0x0003), sprite_fmode(0)), (0x0007, 0x0007, 0x0004));
}

#[test]
fn the_game_fades_out_to_the_washi_and_back() {
    let (rgb, veil) = ([10, 200, 90], WASHI[0]);
    assert_eq!(toward(rgb, veil, 16), rgb);
    assert_eq!(toward(rgb, veil, 0), veil);
    assert_eq!(toward(rgb, veil, 99), rgb);
    let half = toward(rgb, veil, 8);
    assert!(half[0] > rgb[0] && half[0] < veil[0], "{half:?}");
}

#[test]
fn the_veil_mixes_the_colours_with_the_washi_by_sixteenths() {
    for level in 0..=17 {
        for washi in WASHI {
            for rgb in [[0, 0, 0], [255, 255, 255], [12, 200, 99], [0xEC, 0xA2, 0xB6]] {
                let veil = Veil::new(washi, level);
                assert_eq!(veil.apply(rgb), mix(washi, rgb, level.min(16) * 16), "{level} {rgb:?}");
            }
        }
    }
}

#[test]
fn the_time_left_comes_from_the_speed_measured() {
    let mut estimate = Estimate {
        read: (0, 100_000),
        paint_fields: 100,
        after_rows: 50,
        rows: (0, 512),
        ..Estimate::default()
    };
    assert_eq!(estimate.fields_left(), None, "the speed of the disk is not known yet");
    assert_eq!(estimate.progress(), 0);
    estimate.fields = 60;
    estimate.rate = Some((16_000, 40));
    estimate.read = (20_000, 80_000);
    assert_eq!(estimate.fields_left(), Some(350));
    assert_eq!(estimate.progress(), 60 * 1024 / 410);
    estimate.read = (100_000, 0);
    estimate.fields = 200;
    estimate.painting_from = Some(160);
    estimate.rows = (10, 512);
    assert_eq!(estimate.fields_left(), Some(100 * 502 / 512 + 50));
    estimate.rows = (256, 512);
    assert_eq!(estimate.fields_left(), Some(40 + 50));
    estimate.rows = (512, 512);
    estimate.rows_done_at = Some(200);
    assert_eq!(estimate.fields_left(), Some(50));
    estimate.fields = 300;
    assert_eq!(estimate.fields_left(), Some(0));
    assert_eq!(estimate.progress(), 1024);
}

#[test]
fn the_file_has_its_sections_and_only_this_version_is_read() {
    for index in 0..10 {
        assert!(section(FILE, index).is_some(), "{index}");
    }
    assert!(section(FILE, 10).is_none());
    let mut other = FILE.to_vec();
    other[5] = 9;
    assert!(section(&other, 0).is_none());
    assert!(section(b"HHL", 0).is_none());
    // The head alone says where each section is, and the sections follow it.
    let head = &FILE[..HEAD];
    assert_eq!(entry(head, COMMON).map(|(offset, _, _)| offset), Some(HEAD));
    for index in 0..10 {
        let (offset, packed, size) = entry(head, index).unwrap();
        assert_eq!(section(FILE, index), Some((&FILE[offset..offset + packed], size)));
    }
    assert!(entry(&head[..HEAD - 1], 9).is_none());
    for index in FRONTS..FRONTS + 5 {
        assert_eq!(unpacked(index).len(), PLANE * FRONT);
    }
}

#[test]
fn the_common_section_has_the_slots_the_pieces_and_the_tables() {
    let bytes = unpacked(COMMON);
    let common = Common::parse(&bytes).unwrap();
    assert!(Common::parse(&bytes[..bytes.len() - 1]).is_none());
    assert!(Common::parse(&[0, 1]).is_none());
    let first = common.slot(0);
    assert!(first.x < CENTRE.0 && first.y > CENTRE.1 && first.tone == 0);
    for index in 0..SLOTS {
        let slot = common.slot(index);
        let (dx, dy) = (slot.x - CENTRE.0, slot.y - CENTRE.1);
        assert!((60 * 60..100 * 100).contains(&(dx * dx + dy * dy)), "{slot:?}");
    }
    assert_eq!((common.sine(0), common.sine(256), common.sine(768)), (0, 16384, -16384));
    assert!(common.scale(10) > common.scale(100));
    assert_eq!(common.class(200), 1);
    assert_eq!(common.radius(0), 192);
    let moment = &common.pieces[MOMENT];
    assert!(moment.width > 40 && moment.height == 18);
    assert!((0..moment.width).any(|x| common.tone(moment, x, 10) == 7));
}

#[test]
fn every_season_has_its_palette_and_shapes() {
    for index in 0..4 {
        let bytes = unpacked(SEASONS + index);
        let season = Season::parse(&bytes).unwrap();
        assert!(Season::parse(&bytes[..bytes.len() - 2]).is_none());
        let luma = |rgb: Rgb| rgb.iter().map(|&value| u32::from(value)).sum::<u32>();
        // The ink is darker than its paper, tone by tone.
        for band in [0, 15, 31] {
            let paper = luma(season.paper(band * 8 + 4));
            let tones: Vec<u32> = (1..=7).map(|tone| luma(season.ink(band, tone))).collect();
            assert!(tones[0] < paper && tones.windows(2).all(|pair| pair[1] < pair[0]), "{index} {band}");
            assert_ne!(season.fog(band, 7), season.paper(band * 8 + 4));
        }
        assert_eq!(season.constant(5), [0xB3, 0x30, 0x2F]);
        assert_eq!(season.constant(7), season.constant(13), "pairs 0 and 2 are one group");
        assert_ne!(season.constant(7), season.constant(10));
        let big = season.bobs[7][0];
        assert!(big.width <= 16 && big.height > 6);
        assert!((0..big.height).any(|row| season.row(&big, row) != 0));
        let sprite = season.sprites[3][0];
        assert!(sprite.width <= 32 && sprite.height > 10);
        assert!((0..sprite.height).any(|row| season.sprite_row(&sprite, row) != (0, 0)));
        let stamp = season.stamps[2][3];
        let (body, rim) = (0..stamp.height).fold((0, 0), |(body, rim), row| {
            let (b, r) = stamp_row(&season, &stamp, row);
            assert_eq!(b & r, 0);
            (body | b, rim | r)
        });
        assert!(rim != 0 && body != 0);
    }
}

fn storm() -> (Vec<u8>, Storm) {
    let bytes = unpacked(COMMON);
    let storm = Storm::new(&Common::parse(&bytes).unwrap(), 7);
    (bytes, storm)
}

#[test]
fn the_storm_comes_towards_the_viewer_and_is_born_again_far_away() {
    let (bytes, mut storm) = storm();
    let common = Common::parse(&bytes).unwrap();
    assert_eq!(storm.count, PETALS);
    let mut landed = [0; FLIGHTS];
    let before = storm.petals[0];
    assert_eq!(storm.step(&common, 0, true, &mut landed), 0);
    assert!(storm.petals.iter().take(storm.count).all(|petal| petal.z >= NEAR && petal.z < FAR + 600));
    let after = storm.petals.iter().find(|petal| petal.r == before.r && petal.drift == before.drift).unwrap();
    assert!(after.z < before.z && after.theta != before.theta);
    for _ in 0..2000 {
        storm.step(&common, 0, true, &mut landed);
    }
    assert!(storm.count > PETALS - 10, "{}", storm.count);
    // In view, mostly: around the centre.
    let marks: Vec<Mark> =
        storm.petals[..storm.count].iter().map(|petal| storm.place(&common, petal)).collect();
    let inside = marks.iter().filter(|mark| (0..320).contains(&mark.x) && (0..256).contains(&mark.y)).count();
    assert!(inside > PETALS / 2, "{inside}");
    assert!(marks.iter().any(|mark| mark.class >= 8) || marks.iter().all(|mark| mark.class < 8));
    // Without new petals it empties.
    for _ in 0..3000 {
        storm.step(&common, 0, false, &mut landed);
    }
    assert_eq!(storm.count, 0);
}

#[test]
fn near_petals_drift_and_stay_sprites_in_view() {
    let (bytes, mut storm) = storm();
    let common = Common::parse(&bytes).unwrap();
    storm.gather(&common);
    let mut inside = 0;
    for step in 1..=200 {
        storm.drift(&common, 5);
        assert_eq!((storm.count, storm.next_slot, storm.field), (DRIFTING, 0, 5 * step));
        for petal in &storm.petals[..DRIFTING] {
            let mark = storm.place(&common, petal);
            assert!(petal.z >= NEAR && mark.class >= 8, "{petal:?}");
            inside += usize::from((0..320).contains(&mark.x) && (0..256).contains(&mark.y));
        }
    }
    // More than half of them, on average.
    assert!(inside > 200 * DRIFTING / 2, "{}", inside / 200);
}

#[test]
fn the_storm_thins_out_at_the_end_of_the_work() {
    assert_eq!(Storm::target(0), PETALS);
    assert_eq!(Storm::target(818), PETALS);
    assert_eq!(Storm::target(1024), PETALS / 4);
    assert_eq!(Storm::target(5000), PETALS / 4);
}

#[test]
fn petals_fly_to_the_ensō_as_the_work_goes_on() {
    let (bytes, mut storm) = storm();
    let common = Common::parse(&bytes).unwrap();
    let mut landed = [0; FLIGHTS];
    let mut stamped = Vec::new();
    for field in 0..1500_u32 {
        let progress = (field * 1024 / 1000).min(1024);
        let count = storm.step(&common, progress, true, &mut landed);
        stamped.extend_from_slice(&landed[..count]);
        for flight in storm.flights.iter().flatten() {
            let mark = storm.flying(&common, flight);
            assert!((-200..520).contains(&mark.x) && (-200..460).contains(&mark.y), "{mark:?}");
        }
    }
    assert_eq!(storm.next_slot, SLOTS);
    stamped.sort_unstable();
    assert_eq!(stamped, (0..SLOTS).collect::<Vec<_>>());
    assert_eq!(isqrt(-1), 0);
    assert_eq!(isqrt(99), 9);
}

#[test]
fn the_sprites_take_the_channels_of_their_group_one_row_apart() {
    let sprites = [(10, 20, 0), (12, 20, 0), (14, 20, 0), (16, 20, 0), (18, 20, 0), (31, 20, 0), (40, 16, 1)];
    let mut channels = [None; 7];
    assign(&sprites, &mut channels);
    assert_eq!(channels, [Some(0), Some(1), Some(4), Some(5), None, Some(0), Some(2)]);
    let (pos, ctl) = control(0, DUMMY_LINE, 1);
    assert_eq!(pos, (46 << 8) | 64);
    assert_eq!(ctl, 47 << 8);
    let (pos, ctl) = control(1, 220, 30);
    assert_eq!(pos, (0x0108 & 0xFF) << 8 | 64);
    assert_eq!(ctl, ((0x0126 & 0xFF) << 8) | 1 << 2 | 1 << 1 | 1);
}

#[test]
fn the_copper_list_writes_each_lines_paper_and_each_bands_colours() {
    let mut words = vec![0_u16; LIST_WORDS + 8];
    let layout = build(0x0003, &[0x1_0000; CHANNELS], |at, word| words[at] = word);
    assert_eq!(layout.words, LIST_WORDS);
    assert_eq!(words[LIST_WORDS - 2..LIST_WORDS], [0xFFFF, 0xFFFE]);
    assert_eq!(words[..2], [registers::FMODE, 0x0007]);
    assert_eq!(words[layout.sprites - 1], registers::SPR0PTH);
    assert_eq!(words[layout.sprites], 1);
    // The waits: every line once, the wrap after line 255 of the beam.
    let waits: Vec<u16> = words[..LIST_WORDS]
        .chunks(2)
        .filter(|pair| pair[0] & 1 == 1 && pair[1] == 0xFFFE)
        .map(|pair| pair[0])
        .collect();
    assert_eq!(waits.len(), 255 + 1 + 1);
    assert!(waits.contains(&0xFFDF));
    let bytes = unpacked(SEASONS);
    let season = Season::parse(&bytes).unwrap();
    let light = Light { storm: 16, all: 16, washi: WASHI[0] };
    Palette::of(&season).colour(&layout, light, false, |at, word| words[at] = word);
    let (high, low) = nibbles(season.paper(100));
    assert_eq!(words[layout.lines[100] - 1], registers::COLOR00);
    assert_eq!((words[layout.lines[100]], words[layout.lines[100] + 4]), (high, low));
    let (high, low) = nibbles(season.ink(12, 7));
    assert_eq!(words[layout.lines[96] + 8 + 12 - 1], registers::COLOR00 + 14);
    assert_eq!(words[layout.lines[96] + 8 + 12], high);
    assert_eq!(words[layout.lines[96] + 38 + 12 - 1], registers::COLOR00 + 14);
    assert_eq!(words[layout.lines[96] + 38 + 12], low);
    assert_eq!(words[layout.lines[96] + 8 + 2 * 7 - 1], registers::COLOR00 + 2 * 17);
    // The paper's halves next to each other in a band's first line too.
    assert_eq!(words[layout.lines[96] + 3], registers::COLOR00);
    let (high, _) = nibbles(season.constant(18));
    assert_eq!(words[layout.constants.0 + 2 * 19 - 1], registers::COLOR00 + 2 * 15);
    assert_eq!(words[layout.constants.0 + 2 * 19], high);
    // At the end everything is the washi.
    // With the storm only, the paper stays.
    let before = words.clone();
    Palette::of(&season)
        .colour(&layout, Light { storm: 0, all: 16, washi: WASHI[0] }, true, |at, word| words[at] = word);
    assert_eq!(words[layout.lines[100]], before[layout.lines[100]]);
    assert_ne!(words[layout.lines[96] + 8 + 2 * 7], before[layout.lines[96] + 8 + 2 * 7]);
    Palette::of(&season)
        .colour(&layout, Light { storm: 0, all: 0, washi: WASHI[0] }, false, |at, word| words[at] = word);
    let washi = nibbles(WASHI[0]);
    for y in [0, 7, 100, 255] {
        assert_eq!((words[layout.lines[y]], words[layout.lines[y] + 4]), washi);
    }
}

#[test]
fn the_hooks_are_found_in_the_system_list_and_show_a_buffer() {
    let back = [0x0010_0000, 0x0010_0028, 0x0010_0050];
    let mut list = vec![0x2C01, 0xFFFE, 0x0100, 0x7201, 0x0108, 0xFFF8, 0x010A, 0xFFF8, 0x01FC, 0x0003];
    for (plane, address) in [(0, 0x0008_0000_u32), (1, back[0]), (2, 0x0008_2800), (3, back[1]), (5, back[2])]
    {
        #[allow(clippy::cast_possible_truncation, reason = "a test")]
        list.extend([0x0E0 + 4 * plane, (address >> 16) as u16, 0x0E2 + 4 * plane, address as u16]);
    }
    list.extend([0x0100, 0x0200, 0xFFFF, 0xFFFE]);
    let hooks = Hooks::find(&list, &back).unwrap();
    assert_eq!(hooks.bplcon0, (3, 0x7201));
    assert_eq!(hooks.fmode, 3);
    assert_eq!(hooks.lines, (0x2C, 0x2C));
    let writes = hooks.writes(0x0012_0000);
    assert_eq!(writes[0], (3, 0x7601));
    assert_eq!(writes[1], (7, 0x0048));
    assert_eq!(writes[2..4], [(hooks.pointers[0][0], 0x0012), (hooks.pointers[0][1], 0)]);
    assert_eq!(writes[7], (hooks.pointers[2][1], 0x50));
    assert!(Hooks::find(&list, &[1, 2, 3]).is_none());
    // Past line 255 the waits count on.
    let mut late = vec![0xFFDF, 0xFFFE, 0x0501, 0xFFFE];
    late.extend_from_slice(&list[2..]);
    assert_eq!(Hooks::find(&late, &back).unwrap().lines, (0x105, 0x105));
}

#[test]
fn the_time_left_is_said_in_pieces() {
    let bytes = unpacked(COMMON);
    let common = Common::parse(&bytes).unwrap();
    let mut pieces = [0; 6];
    assert_eq!(status(1, &mut pieces), 1);
    assert_eq!(pieces[0], MOMENT);
    assert_eq!(status(12, &mut pieces), 4);
    assert_eq!(pieces[..4], [ABOUT, 1, 2, SECONDS]);
    assert_eq!(status(5000, &mut pieces), 5);
    let mut lefts = [0; 6];
    let count = status(12, &mut pieces);
    status_lefts(&common, &pieces[..count], 100, &mut lefts);
    let width = status_width(&common, &pieces[..count]);
    assert!(lefts[1] > lefts[0] + 30 && lefts[3] > lefts[2]);
    assert!((90..150).contains(&width), "{width}");
}

#[test]
fn a_sprite_frame_s_rows_are_its_longs() {
    let bytes = unpacked(SEASONS);
    let season = Season::parse(&bytes).unwrap();
    let shape = season.sprites[2][5];
    let rows = season.sprite_rows(&shape);
    assert_eq!(rows.len(), 8 * shape.height);
    let (a, b) = season.sprite_row(&shape, 3);
    assert_eq!(rows[24..32], [a.to_be_bytes(), b.to_be_bytes()].concat()[..]);
}

#[test]
fn while_the_game_paints_the_storm_calms_down_a_few_petals_a_field() {
    let bytes = unpacked(COMMON);
    let common = Common::parse(&bytes).unwrap();
    let mut storm = Storm::new(&common, 7);
    let mut landed = [0; FLIGHTS];
    storm.most = CALM;
    let _ = storm.step(&common, 0, true, &mut landed);
    assert!(storm.count < PETALS && storm.count > CALM, "{}", storm.count);
    for _ in 0..PETALS {
        let _ = storm.step(&common, 0, true, &mut landed);
    }
    assert!(storm.count <= CALM, "{}", storm.count);
}

#[test]
fn packed_colours_mix_and_veil_as_the_bytes_do() {
    let colours: [Rgb; 5] = [[0, 0, 0], [255, 255, 255], [222, 138, 164], [17, 200, 3], WASHI[2]];
    for &from in &colours {
        for &to in &colours {
            for share in [0, 1, 77, 128, 255, 256, 300] {
                assert_eq!(mix_packed(pack(from), pack(to), share), pack(mix(from, to, share)));
            }
            for level in [0, 3, 8, 16, 20] {
                assert_eq!(veil_packed(pack(from), pack(to), level), pack(Veil::new(to, level).apply(from)));
            }
        }
        assert_eq!(nibbles_packed(pack(from)), nibbles(from));
    }
}
