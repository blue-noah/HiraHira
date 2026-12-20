use super::*;

#[test]
fn the_card_is_washi_ink_and_the_seasons_flower() {
    for (season, &washi) in WASHI.iter().enumerate() {
        let colours = palette(season);
        assert_eq!(colours[usize::from(PAPER)], washi);
        assert_eq!(colours[usize::from(INK)], SUMI);
        let luma = |rgb: Rgb| rgb.iter().map(|&value| u32::from(value)).sum::<u32>();
        assert!(luma(colours[usize::from(FADED)]) < luma(washi));
        assert!(luma(colours[usize::from(FADED)]) > luma(SUMI));
        assert_ne!(colours[usize::from(BLOSSOM)], colours[usize::from(PAPER)]);
    }
    assert_eq!(palette(5), palette(1));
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
fn the_branch_rises_and_thins_towards_its_tip() {
    let (base, thick) = branch(BRANCH_LEFT);
    let (tip, thin) = branch(BRANCH_RIGHT);
    assert!(tip < base && thin < thick && thin >= 2, "{base} {tip} {thick} {thin}");
    assert_eq!(branch(0), branch(BRANCH_LEFT));
    assert_eq!(branch(400), branch(BRANCH_RIGHT));
    let (middle, _) = branch(i32::midpoint(BRANCH_LEFT, BRANCH_RIGHT));
    assert!(middle < i32::midpoint(base, tip), "it arches: {middle}");
}

#[test]
fn the_blossoms_open_along_the_branch_from_its_base() {
    let mut last = 0;
    for index in 0..BLOSSOMS {
        let ((x, y), along) = blossom(index);
        assert!(along > last || index == 0, "{index}: {along}");
        assert!(along < 1024);
        last = along;
        let (line, _) = branch(x);
        assert!((y - line).abs() >= 8, "beside the branch: {index}");
        let reach = i32::try_from(BLOOM_SIZE / 2).unwrap();
        let (width, height) = (i32::try_from(WIDTH).unwrap(), i32::try_from(HEIGHT).unwrap());
        assert!(x - reach >= 0 && y - reach >= 0 && x + reach < width && y + reach < height);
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
    // 16 000 bytes in 40 fields: 80 000 bytes left are 200 fields, then 100 for the rows and 50
    // after them.
    estimate.fields = 60;
    estimate.rate = Some((16_000, 40));
    estimate.read = (20_000, 80_000);
    assert_eq!(estimate.fields_left(), Some(350));
    assert_eq!(estimate.progress(), 60 * 1024 / 410);
    // All read; the rows guessed until a few are done, then measured.
    estimate.read = (100_000, 0);
    estimate.fields = 200;
    estimate.painting_from = Some(160);
    estimate.rows = (10, 512);
    assert_eq!(estimate.fields_left(), Some(100 * 502 / 512 + 50), "the guess until a few rows are done");
    estimate.rows = (256, 512);
    assert_eq!(estimate.fields_left(), Some(40 + 50));
    // The rows done: the work after them, as long as it was guessed, then nothing.
    estimate.rows = (512, 512);
    estimate.rows_done_at = Some(200);
    assert_eq!(estimate.fields_left(), Some(50));
    estimate.fields = 230;
    assert_eq!(estimate.fields_left(), Some(20));
    estimate.fields = 300;
    assert_eq!(estimate.fields_left(), Some(0));
    assert_eq!(estimate.progress(), 1024);
}

#[test]
fn the_time_left_is_said_in_words() {
    let mut line = [0; 20];
    assert_eq!(words(0, &mut line), b"a moment");
    assert_eq!(words(1, &mut line), b"a moment");
    assert_eq!(words(12, &mut line), b"about 12 seconds");
    assert_eq!(words(5000, &mut line), b"about 999 seconds");
    for &character in b"about 0123456789 secondsa moment" {
        assert!(ALPHABET.contains(&character), "{}", character as char);
    }
}

#[test]
fn the_titles_and_the_letters_are_written_with_the_fonts() {
    for (packed, width) in &TITLES {
        assert!(*width > 20 && *width < TITLE_WIDTH, "{width}");
        let inked = (0..TITLE_HEIGHT)
            .flat_map(|y| (0..TITLE_WIDTH).map(move |x| (x, y)))
            .filter(|&(x, y)| packed.tone(x, y) == 0)
            .count();
        assert!(inked > 50, "{inked}");
        // Centred: no ink at the far edges.
        assert!(
            (0..TITLE_HEIGHT)
                .all(|y| packed.tone(0, y) == NOTHING && packed.tone(TITLE_WIDTH - 1, y) == NOTHING)
        );
    }
    let (letters, advances) = &LETTERS;
    for (index, &advance) in advances.iter().enumerate() {
        assert!(advance >= 32, "{index}: {advance}");
        let inked = (0..SLOT_HEIGHT)
            .flat_map(|y| (0..SLOT).map(move |x| (x, y)))
            .any(|(x, y)| letters.tone(index * SLOT + x, y) != NOTHING);
        assert_eq!(inked, ALPHABET[index] != b' ', "{}", ALPHABET[index] as char);
    }
    assert_eq!(ink(0), Some(INK));
    assert_eq!(ink(1), Some(FADED));
    assert_eq!(ink(2), Some(FADED));
    assert_eq!(ink(NOTHING), None);
}

#[test]
fn the_chime_is_a_soft_plucked_wave_on_a_pentatonic_scale() {
    let wave = wave();
    assert!(wave.iter().all(|&sample| sample.unsigned_abs() < 110));
    assert!(wave.iter().any(|&sample| sample > 40) && wave.iter().any(|&sample| sample < -40));
    let hertz = |period: u16| 3_546_895 / (u32::from(period) * 32);
    assert_eq!(NOTES.map(hertz), [586, 659, 738, 879, 989, 1179]);
    assert!(NOTES.windows(2).all(|pair| pair[1] < pair[0]));
}

#[test]
fn a_blossom_opens_wider_at_each_step_with_its_heart_in_the_middle() {
    let petals = |stage: &[&[u8; BLOOM_SIZE]; BLOOM_SIZE]| {
        stage.iter().flat_map(|row| row.iter()).filter(|&&c| c != b'.').count()
    };
    for (bud, open) in BLOOM.iter().zip(&BLOOM[1..]) {
        assert!(petals(bud) < petals(open));
    }
    for stage in &BLOOM {
        assert_eq!(stage[BLOOM_SIZE / 2][BLOOM_SIZE / 2], b'h');
        assert!(stage.iter().flat_map(|row| row.iter()).all(|c| b".blh".contains(c)));
    }
}

#[test]
fn the_veil_mixes_the_colours_with_the_washi_by_sixteenths() {
    for level in 0..=17 {
        for washi in WASHI {
            for rgb in [[0, 0, 0], [255, 255, 255], [12, 200, 99], [0xEC, 0xA2, 0xB6]] {
                let veil = Veil::new(washi, level);
                assert_eq!(veil.apply(rgb), mix(washi, rgb, level.min(16) * 16), "{level} {rgb:?}");
                assert_eq!(toward(rgb, washi, level), veil.apply(rgb));
            }
        }
    }
    assert_eq!(Veil::new(WASHI[0], 16).apply([1, 2, 3]), [1, 2, 3]);
    assert_eq!(Veil::new(WASHI[0], 0).apply([1, 2, 3]), WASHI[0]);
}
