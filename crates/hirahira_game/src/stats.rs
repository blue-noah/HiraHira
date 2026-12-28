//! Anonymous play statistics (ADR 0034): what a game sends when it ends, all of it coarse, so that
//! no event can tell one player from another.
//!
//! An event has a fixed set of fields, [`FIELDS`], and nothing else: how long the game was played
//! in whole minutes, how many seasons it reached, a band of the score and of the frame rate, the GPU's
//! vendor and architecture, a band of the screen size, the families of browser and system with
//! their major version only, and the app's version. No identifier, no address, no full description
//! of the GPU or of the browser.
//!
//! Here the values are made coarse and written as JSON. The desktop app builds the whole event
//! ([`Report`]) and sends it only if the player has turned the statistics on; in the browser the
//! game hands the page its part ([`Play::to_page`]), and the page adds what only it can know and
//! sends it, unless Do Not Track or Global Privacy Control is set. The endpoint accepts exactly these
//! values: the lists below are written into the page's script by the site generator, and its tests
//! check that the endpoint's lists are the same.

use core::time::Duration;

/// The version of the event's schema: the endpoint accepts only this one.
pub const SCHEMA: u8 = 1;
/// The longest game counted, in minutes: a longer one counts as this long.
pub const MOST_MINUTES: u16 = 600;
/// The most seasons counted: a game that reaches more counts as this many.
pub const MOST_SEASONS: u8 = 99;
/// The highest major version counted for a browser or a system: a higher one counts as unknown, 0.
pub const MOST_MAJOR: u16 = 999;
/// What a band says when nothing was measured.
pub const UNKNOWN: &str = "unknown";

/// The bands of the game's score, from nothing.
pub const SCORE_BANDS: [&str; 6] = ["0", "1-99", "100-999", "1000-9999", "10000-99999", "100000+"];
/// The bands of the median frame rate, in frames per second: 60 Hz and 120 Hz screens fall in
/// different bands.
pub const FPS_BANDS: [&str; 7] = ["<15", "15-29", "30-49", "50-69", "70-109", "110-149", "150+"];
/// The bands of the screen's long side, in logical pixels: phones, tablets and laptops, desktops,
/// large and very large screens.
pub const SCREEN_BANDS: [&str; 6] = ["<800", "800-1279", "1280-1919", "1920-2559", "2560-3839", "3840+"];
/// The GPU vendors named as they are; any other is "other", and an unknown one is empty.
pub const GPU_VENDORS: [&str; 13] = [
    "apple",
    "amd",
    "intel",
    "nvidia",
    "qualcomm",
    "arm",
    "imagination",
    "microsoft",
    "google",
    "mesa",
    "samsung",
    "broadcom",
    "other",
];
/// The browser families; "none" is the desktop app, which has no browser.
pub const BROWSERS: [&str; 8] = ["chrome", "edge", "firefox", "safari", "opera", "samsung", "other", "none"];
/// The system families.
pub const SYSTEMS: [&str; 7] = ["macos", "windows", "linux", "android", "ios", "chromeos", "other"];
/// What the browser page finds when it asks for WebGPU: it can play; the browser has no WebGPU; it
/// has it, but no GPU for it; or asking failed.
pub const WEBGPU: [&str; 4] = ["ok", "missing", "no-adapter", "failed"];
/// The longest GPU architecture kept: a longer one is dropped.
pub const ARCH_LENGTH: usize = 24;

/// The fields of an event, in the order they are written, with what each one says: the site's
/// Statistics section lists them from here.
pub const FIELDS: [(&str, &str); 14] = [
    ("v", "the version of this list"),
    ("platform", "web, desktop, amiga-web or msx-web"),
    ("version", "the game's version"),
    ("minutes", "how long the game was played, rounded to whole minutes"),
    ("seasons", "how many seasons the game reached"),
    ("score", "the score, as a band such as 1000-9999"),
    ("fps", "the median frame rate, as a band such as 50-69"),
    ("gpu_vendor", "the GPU's maker, such as apple or nvidia"),
    ("gpu_arch", "the GPU's architecture, such as rdna-3, never its full name"),
    ("screen", "the screen's long side, as a band such as 1280-1919"),
    ("browser", "the browser's family, such as firefox"),
    ("browser_major", "the browser's major version"),
    ("os", "the system's family, such as macos"),
    ("os_major", "the system's major version, when it is known"),
];

/// The fields of the note the browser page sends when it opens (ADR 0043), whether or not the game
/// can start: how many browsers cannot play. The site lists them from here too.
pub const OPENING_FIELDS: [(&str, &str); 9] = [
    ("v", "the version of this list"),
    ("webgpu", "whether the browser can draw the game: ok, missing, no-adapter or failed"),
    ("screen", "the screen's size, long side first, such as 1512x982"),
    ("pixel_ratio", "how many of the screen's dots make one of those pixels, such as 2"),
    ("language", "the browser's first language, such as it, without the country"),
    ("browser", "the browser's family, such as firefox"),
    ("browser_major", "the browser's major version"),
    ("os", "the system's family, such as ios"),
    ("os_major", "the system's major version, when it is known"),
];

/// Where the game was played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    /// The browser version, in WebAssembly.
    Web,
    /// The desktop app.
    Desktop,
    /// The Amiga 1200 version, in the emulator of the Amiga site.
    AmigaWeb,
    /// The MSX2++ version, in the emulator of the MSX site.
    MsxWeb,
}

impl Platform {
    /// The name the event gives it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Desktop => "desktop",
            Self::AmigaWeb => "amiga-web",
            Self::MsxWeb => "msx-web",
        }
    }
}

/// How many frames were drawn at each band of frame rate, while the game was being played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Frames {
    counts: [u32; FPS_BANDS.len()],
}

/// The lowest frame rate of every band of [`FPS_BANDS`].
const FPS_FLOORS: [f32; FPS_BANDS.len()] = [0.0, 15.0, 30.0, 50.0, 70.0, 110.0, 150.0];

impl Frames {
    /// A frame drawn `elapsed` after the previous one. A frame of no time, or of more than a
    /// second, is a pause or a hiccup, not a frame rate: it does not count.
    pub fn record(&mut self, elapsed: Duration) {
        if elapsed.is_zero() || elapsed > Duration::from_secs(1) {
            return;
        }
        let fps = 1.0 / elapsed.as_secs_f32();
        let band = FPS_FLOORS.iter().rposition(|floor| fps >= *floor).unwrap_or(0);
        self.counts[band] = self.counts[band].saturating_add(1);
    }

    /// The band of the median frame rate, or [`UNKNOWN`] if no frame was counted.
    #[must_use]
    pub fn median(&self) -> &'static str {
        let total: u64 = self.counts.iter().copied().map(u64::from).sum();
        let mut seen = 0;
        for (band, count) in FPS_BANDS.iter().zip(self.counts) {
            seen += u64::from(count);
            if total > 0 && 2 * seen >= total {
                return band;
            }
        }
        UNKNOWN
    }
}

/// The whole minutes of `played`, rounded to the nearest, up to [`MOST_MINUTES`].
#[must_use]
pub fn minutes(played: Duration) -> u16 {
    let rounded = (played.as_secs() + 30) / 60;
    u16::try_from(rounded).unwrap_or(u16::MAX).min(MOST_MINUTES)
}

/// The band of `score` in [`SCORE_BANDS`].
#[must_use]
pub fn score_band(score: u32) -> &'static str {
    let band = match score {
        0 => 0,
        1..=99 => 1,
        100..=999 => 2,
        1_000..=9_999 => 3,
        10_000..=99_999 => 4,
        _ => 5,
    };
    SCORE_BANDS[band]
}

/// The band of a screen of `width` × `height` logical pixels in [`SCREEN_BANDS`], by its long
/// side; [`UNKNOWN`] for a screen of no size.
#[must_use]
pub fn screen_band(width: u32, height: u32) -> &'static str {
    let band = match width.max(height) {
        0 => return UNKNOWN,
        1..=799 => 0,
        800..=1_279 => 1,
        1_280..=1_919 => 2,
        1_920..=2_559 => 3,
        2_560..=3_839 => 4,
        _ => 5,
    };
    SCREEN_BANDS[band]
}

/// The GPU, as vendor and architecture: never its full name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Gpu {
    /// One of [`GPU_VENDORS`], or empty if unknown.
    pub vendor: &'static str,
    /// Lowercase letters, digits and dashes, at most [`ARCH_LENGTH`], or empty if unknown.
    pub arch: String,
}

impl Gpu {
    /// The GPU of the desktop app, from what the graphics driver says: its PCI vendor, when it has
    /// one, and its name. Only the vendor is kept and, for Apple's chips, their generation, such as
    /// `m2`, without Pro, Max or Ultra.
    #[must_use]
    pub fn from_adapter(name: &str, pci_vendor: u32) -> Self {
        let lower = name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
        let vendor = match pci_vendor {
            0x106B => "apple",
            0x1002 | 0x1022 => "amd",
            0x8086 => "intel",
            0x10DE => "nvidia",
            0x5143 => "qualcomm",
            0x13B5 => "arm",
            0x1010 => "imagination",
            0x1414 => "microsoft",
            0x144D => "samsung",
            0x14E4 => "broadcom",
            0 if lower.trim().is_empty() => "",
            0 if has(&["apple"]) => "apple",
            0 if has(&["amd", "radeon"]) => "amd",
            0 if has(&["intel"]) => "intel",
            0 if has(&["nvidia", "geforce", "quadro"]) => "nvidia",
            _ => "other",
        };
        let generation = lower.split_whitespace().find(|word| {
            word.len() <= 3
                && word.strip_prefix('m').is_some_and(|digits| {
                    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
                })
        });
        let arch = match (vendor, generation) {
            ("apple", Some(generation)) => generation.to_owned(),
            _ => String::new(),
        };
        Self { vendor, arch }
    }
}

/// The family of the system the desktop app was built for, from [`std::env::consts::OS`].
#[must_use]
pub fn system_family(os: &str) -> &'static str {
    match os {
        "macos" => "macos",
        "windows" => "windows",
        "linux" => "linux",
        _ => "other",
    }
}

/// The major version of macOS, from the text of
/// `/System/Library/CoreServices/SystemVersion.plist`: 0 if it cannot be read.
#[must_use]
pub fn macos_major(plist: &str) -> u16 {
    let Some((_, after)) = plist.split_once("<key>ProductVersion</key>") else { return 0 };
    let version = after
        .trim_start()
        .strip_prefix("<string>")
        .and_then(|rest| rest.split_once("</string>"))
        .map_or("", |(version, _)| version);
    major(version)
}

/// The major version in `version`, such as 15 in "15.2": 0 if there is none or it is beyond
/// [`MOST_MAJOR`].
#[must_use]
pub fn major(version: &str) -> u16 {
    let digits = version.split('.').next().unwrap_or_default();
    digits.parse::<u16>().ok().filter(|major| *major <= MOST_MAJOR).unwrap_or(0)
}

/// What a game was: all of it coarse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Play {
    /// The time played without pauses, in whole minutes, up to [`MOST_MINUTES`].
    pub minutes: u16,
    /// The seasons reached, the first included, up to [`MOST_SEASONS`].
    pub seasons: u8,
    /// One of [`SCORE_BANDS`].
    pub score: &'static str,
    /// One of [`FPS_BANDS`], or [`UNKNOWN`].
    pub fps: &'static str,
}

impl Play {
    /// A game played for `played`, that reached `seasons` seasons with `score` points, with the
    /// frames `frames`.
    #[must_use]
    pub fn new(played: Duration, seasons: u32, score: u32, frames: &Frames) -> Self {
        Self {
            minutes: minutes(played),
            seasons: u8::try_from(seasons).unwrap_or(u8::MAX).clamp(1, MOST_SEASONS),
            score: score_band(score),
            fps: frames.median(),
        }
    }

    /// The game's part of the event, for the browser page that sends it: the fields of the game
    /// and the version, then the number of the game in this page and whether it has ended, which
    /// the page uses to send once per game and never sends.
    #[must_use]
    pub fn to_page(&self, version: &str, game: u32, ended: bool) -> String {
        format!(
            "{{\"version\":\"{version}\",\"minutes\":{},\"seasons\":{},\"score\":\"{}\",\"fps\":\"{}\",\"game\":{game},\"end\":{ended}}}",
            self.minutes, self.seasons, self.score, self.fps
        )
    }
}

/// What the desktop app knows of the machine it runs on, all of it coarse.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Host {
    /// Where the game is played.
    pub platform: Platform,
    /// The game's version, such as 0.1.0.
    pub version: &'static str,
    /// The GPU.
    pub gpu: Gpu,
    /// One of [`SCREEN_BANDS`], or [`UNKNOWN`].
    pub screen: &'static str,
    /// One of [`BROWSERS`].
    pub browser: &'static str,
    /// The browser's major version, 0 if unknown.
    pub browser_major: u16,
    /// One of [`SYSTEMS`].
    pub os: &'static str,
    /// The system's major version, 0 if unknown.
    pub os_major: u16,
}

/// A whole event: the game, and where it was played.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Report {
    /// The game.
    pub play: Play,
    /// Where it was played.
    pub host: Host,
}

impl Report {
    /// The event in JSON, with the fields of [`FIELDS`] in their order and nothing else. Every
    /// text comes from the lists above, or has only letters, digits, dashes and dots: nothing needs
    /// escaping.
    #[must_use]
    pub fn to_json(&self) -> String {
        let (play, host) = (&self.play, &self.host);
        format!(
            "{{\"v\":{SCHEMA},\"platform\":\"{}\",\"version\":\"{}\",\"minutes\":{},\"seasons\":{},\"score\":\"{}\",\"fps\":\"{}\",\"gpu_vendor\":\"{}\",\"gpu_arch\":\"{}\",\"screen\":\"{}\",\"browser\":\"{}\",\"browser_major\":{},\"os\":\"{}\",\"os_major\":{}}}",
            host.platform.key(),
            host.version,
            play.minutes,
            play.seasons,
            play.score,
            play.fps,
            host.gpu.vendor,
            host.gpu.arch,
            host.screen,
            host.browser,
            host.browser_major.min(MOST_MAJOR),
            host.os,
            host.os_major.min(MOST_MAJOR),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(elapsed: &[Duration]) -> Frames {
        let mut frames = Frames::default();
        for frame in elapsed {
            frames.record(*frame);
        }
        frames
    }

    fn hz(rate: u32) -> Duration {
        Duration::from_secs(1) / rate
    }

    #[test]
    fn minutes_are_rounded_to_the_nearest_and_capped_at_ten_hours() {
        assert_eq!(minutes(Duration::ZERO), 0);
        assert_eq!(minutes(Duration::from_secs(29)), 0);
        assert_eq!(minutes(Duration::from_secs(30)), 1);
        assert_eq!(minutes(Duration::from_secs(150)), 3);
        assert_eq!(minutes(Duration::from_hours(10)), 600);
        assert_eq!(minutes(Duration::from_secs(u64::MAX / 2)), MOST_MINUTES);
    }

    #[test]
    fn the_score_falls_in_bands_by_its_order_of_magnitude() {
        let bands = [0, 1, 99, 100, 999, 1_000, 9_999, 10_000, 99_999, 100_000, u32::MAX].map(score_band);
        assert_eq!(
            bands,
            [
                "0",
                "1-99",
                "1-99",
                "100-999",
                "100-999",
                "1000-9999",
                "1000-9999",
                "10000-99999",
                "10000-99999",
                "100000+",
                "100000+"
            ]
        );
    }

    #[test]
    fn the_screen_falls_in_bands_by_its_long_side() {
        assert_eq!(screen_band(0, 0), UNKNOWN);
        assert_eq!(screen_band(390, 844), "800-1279", "a phone held upright counts by its height");
        assert_eq!(screen_band(360, 640), "<800");
        assert_eq!(screen_band(1440, 900), "1280-1919");
        assert_eq!(screen_band(1920, 1080), "1920-2559");
        assert_eq!(screen_band(2560, 1440), "2560-3839");
        assert_eq!(screen_band(5120, 2880), "3840+");
    }

    #[test]
    fn the_median_frame_rate_is_a_band_and_pauses_do_not_count() {
        assert_eq!(Frames::default().median(), UNKNOWN, "nothing measured");
        assert_eq!(frames(&[Duration::ZERO, Duration::from_secs(2)]).median(), UNKNOWN);
        assert_eq!(frames(&[hz(60); 10]).median(), "50-69");
        assert_eq!(frames(&[hz(120); 10]).median(), "110-149");
        assert_eq!(frames(&[hz(144); 10]).median(), "110-149");
        assert_eq!(frames(&[hz(240); 3]).median(), "150+");
        assert_eq!(frames(&[Duration::from_millis(900); 3]).median(), "<15");
        assert_eq!(frames(&[hz(20), hz(40), hz(80)]).median(), "30-49");
        // The median, not the mean: a few slow frames do not move it.
        let mut mostly_smooth = vec![hz(60); 7];
        mostly_smooth.extend([Duration::from_millis(500); 3]);
        assert_eq!(frames(&mostly_smooth).median(), "50-69");
        // Half and half: the lower band.
        assert_eq!(frames(&[hz(30), hz(60)]).median(), "30-49");
    }

    #[test]
    fn a_frame_count_does_not_overflow() {
        let mut frames = Frames { counts: [u32::MAX, 0, 0, 0, 0, 0, 0] };
        frames.record(Duration::from_millis(500));
        assert_eq!(frames.counts[0], u32::MAX);
        assert_eq!(frames.median(), "<15");
    }

    #[test]
    fn the_desktop_gpu_keeps_only_the_vendor_and_apples_generation() {
        let gpu = |name, pci| {
            let Gpu { vendor, arch } = Gpu::from_adapter(name, pci);
            (vendor, arch)
        };
        assert_eq!(gpu("Apple M2 Pro", 0), ("apple", "m2".into()));
        assert_eq!(gpu("Apple M4 Max", 0x106B), ("apple", "m4".into()));
        assert_eq!(gpu("Apple M10", 0), ("apple", "m10".into()));
        assert_eq!(gpu("Apple Paravirtual device", 0), ("apple", String::new()));
        assert_eq!(gpu("AMD Radeon Pro 5500M", 0), ("amd", String::new()), "5500m is no generation");
        assert_eq!(gpu("Radeon RX 7900", 0), ("amd", String::new()));
        assert_eq!(gpu("Intel(R) UHD Graphics 630", 0), ("intel", String::new()));
        assert_eq!(gpu("NVIDIA GeForce RTX 4090", 0), ("nvidia", String::new()));
        assert_eq!(gpu("GeForce GTX 1080", 0), ("nvidia", String::new()));
        assert_eq!(gpu("llvmpipe (LLVM 17.0.6, 256 bits)", 0), ("other", String::new()));
        assert_eq!(gpu("  ", 0), ("", String::new()));
        assert_eq!(gpu("Anything at all", 0x1234), ("other", String::new()));
        assert_eq!(gpu("Mali M7", 0x13B5), ("arm", String::new()), "a generation only for Apple");
        assert_eq!(gpu("Apple M", 0), ("apple", String::new()));
        let pci = [0x1002, 0x1022, 0x8086, 0x10DE, 0x5143, 0x13B5, 0x1010, 0x1414, 0x144D, 0x14E4]
            .map(|vendor| Gpu::from_adapter("", vendor).vendor);
        assert_eq!(
            pci,
            [
                "amd",
                "amd",
                "intel",
                "nvidia",
                "qualcomm",
                "arm",
                "imagination",
                "microsoft",
                "samsung",
                "broadcom"
            ]
        );
        for (name, vendor) in [("Apple M1", 0), ("X", 0x1234), ("", 0)] {
            let gpu = Gpu::from_adapter(name, vendor);
            assert!(gpu.vendor.is_empty() || GPU_VENDORS.contains(&gpu.vendor));
            assert!(gpu.arch.len() <= ARCH_LENGTH);
        }
    }

    #[test]
    fn the_system_is_a_family_with_its_major_version() {
        assert_eq!(
            ["macos", "windows", "linux", "freebsd"].map(system_family),
            ["macos", "windows", "linux", "other"]
        );
        let plist = "<plist><dict>\n\t<key>ProductName</key>\n\t<string>macOS</string>\n\t<key>ProductVersion</key>\n\t<string>15.2</string>\n</dict></plist>";
        assert_eq!(macos_major(plist), 15);
        assert_eq!(macos_major(&plist.replace("15.2", "26")), 26);
        assert_eq!(macos_major(""), 0, "no file");
        assert_eq!(macos_major("<key>ProductVersion</key><integer>3</integer>"), 0);
        assert_eq!(macos_major("<key>ProductVersion</key><string>15.2"), 0, "cut short");
        assert_eq!(major("1000.1"), 0, "beyond any real version");
        assert_eq!(major("x.1"), 0);
        assert_eq!(major("131.0.6778"), 131);
    }

    #[test]
    fn a_game_is_made_coarse() {
        let play = Play::new(Duration::from_secs(754), 3, 4_210, &frames(&[hz(60); 4]));
        assert_eq!(play, Play { minutes: 13, seasons: 3, score: "1000-9999", fps: "50-69" });
        let endless = Play::new(Duration::from_secs(99_999), 500, 0, &Frames::default());
        assert_eq!(endless, Play { minutes: 600, seasons: 99, score: "0", fps: UNKNOWN });
        assert_eq!(Play::new(Duration::ZERO, 0, 0, &Frames::default()).seasons, 1, "the first season counts");
    }

    #[test]
    fn the_page_receives_the_game_and_its_number_without_anything_else() {
        let play = Play { minutes: 2, seasons: 1, score: "100-999", fps: "110-149" };
        assert_eq!(
            play.to_page("0.1.0", 3, true),
            "{\"version\":\"0.1.0\",\"minutes\":2,\"seasons\":1,\"score\":\"100-999\",\"fps\":\"110-149\",\"game\":3,\"end\":true}"
        );
    }

    fn report() -> Report {
        Report {
            play: Play { minutes: 13, seasons: 3, score: "1000-9999", fps: "50-69" },
            host: Host {
                platform: Platform::Desktop,
                version: "0.1.0",
                gpu: Gpu::from_adapter("Apple M2 Pro", 0),
                screen: screen_band(1512, 982),
                browser: "none",
                browser_major: 0,
                os: "macos",
                os_major: 15,
            },
        }
    }

    #[test]
    fn the_event_has_exactly_the_fields_of_the_schema_in_order() {
        let json = report().to_json();
        assert_eq!(
            json,
            "{\"v\":1,\"platform\":\"desktop\",\"version\":\"0.1.0\",\"minutes\":13,\"seasons\":3,\"score\":\"1000-9999\",\"fps\":\"50-69\",\"gpu_vendor\":\"apple\",\"gpu_arch\":\"m2\",\"screen\":\"1280-1919\",\"browser\":\"none\",\"browser_major\":0,\"os\":\"macos\",\"os_major\":15}"
        );
        let keys: Vec<&str> = json
            .trim_matches(['{', '}'])
            .split(',')
            .map(|pair| pair.split_once(':').unwrap().0.trim_matches('"'))
            .collect();
        assert_eq!(keys, FIELDS.map(|(key, _)| key));
        assert!(json.len() < 512, "well below the endpoint's limit");
        assert!(
            json.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"{}\":,.-+<_ ".contains(&byte)),
            "nothing to escape"
        );
    }

    #[test]
    fn major_versions_beyond_the_limit_are_capped() {
        let mut odd = report();
        odd.host.browser_major = 5_000;
        odd.host.os_major = 1_000;
        assert!(
            odd.to_json().contains("\"browser_major\":999") && odd.to_json().contains("\"os_major\":999")
        );
    }

    #[test]
    fn every_platform_has_its_name() {
        assert_eq!(
            [Platform::Web, Platform::Desktop, Platform::AmigaWeb, Platform::MsxWeb].map(Platform::key),
            ["web", "desktop", "amiga-web", "msx-web"]
        );
    }

    #[test]
    fn every_field_says_what_it_is() {
        assert!(FIELDS.iter().chain(&OPENING_FIELDS).all(|(key, what)| !key.is_empty() && !what.is_empty()));
        assert!(SCORE_BANDS.contains(&score_band(5)) && FPS_BANDS.len() == FPS_FLOORS.len());
        assert!(BROWSERS.contains(&"none") && SYSTEMS.contains(&"macos"));
    }
}
