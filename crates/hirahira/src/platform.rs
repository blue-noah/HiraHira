//! What differs between macOS and the browser: clock, today's date, seed, window, start of the drawing
//! and of the event loop, settings, high scores, background gallery (ADR 0017) and where the
//! anonymous statistics go (ADR 0034).

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use core::cell::RefCell;
    use core::future::{Future, ready};
    use std::sync::{Arc, OnceLock, mpsc};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use hirahira_game::{HighScores, ScoresStore, Settings, SettingsStore, stats};
    use hirahira_garden::{Date, Season};
    use hirahira_render::{Bundled, Error, Gallery, Painting, Renderer, block_on, hang_everything};
    use winit::dpi::LogicalSize;
    use winit::event_loop::{EventLoop, EventLoopProxy};
    use winit::window::{Window, WindowAttributes};

    use crate::app::{App, Ready};
    use crate::quit::{WayOut, way_out};
    use crate::statistics::{Said, VERSION};
    use crate::telemetry;

    pub(crate) use std::time::Instant;

    /// The desktop app sends statistics only if the player turns them on in the menu (ADR 0034).
    /// On a phone they wait for a way to send them without the system's curl.
    pub(crate) const ASKS_FOR_STATISTICS: bool = !super::ON_A_PHONE;

    /// Where the events go: the website's endpoint, over HTTPS (ADR 0034).
    const ENDPOINT: &str = "https://hirahira.keepcalm.fun/api/stats";

    /// The end of a game, if the player has turned the statistics on: the whole event, with the
    /// GPU's vendor and generation, the band of the screen and the system's major version, goes
    /// to the endpoint (ADR 0034). The reports while the game goes on stay here.
    pub(crate) fn report_play(
        said: Said,
        opted_in: bool,
        renderer: Option<&Renderer>,
        window: Option<&Window>,
    ) {
        if !said.ended || !opted_in {
            return;
        }
        let (name, vendor) = renderer.map_or(("", 0), Renderer::adapter);
        let screen = window.and_then(Window::current_monitor).map_or(stats::UNKNOWN, |monitor| {
            let size = monitor.size().to_logical::<f64>(monitor.scale_factor());
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "screens are a few thousand points"
            )]
            stats::screen_band(size.width as u32, size.height as u32)
        });
        let os_major = if std::env::consts::OS == "macos" {
            std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist")
                .map_or(0, |plist| stats::macos_major(&plist))
        } else {
            0
        };
        let report = stats::Report {
            play: said.play,
            host: stats::Host {
                platform: stats::Platform::Desktop,
                version: VERSION,
                gpu: stats::Gpu::from_adapter(name, vendor),
                screen,
                browser: "none",
                browser_major: 0,
                os: stats::system_family(std::env::consts::OS),
                os_major,
            },
        };
        send(&report.to_json());
    }

    /// Sends an event with the system's curl, which macOS always has: HTTPS with the system's
    /// certificates, and not a single new dependency (ADR 0006, ADR 0034). It runs on its own, so a
    /// slow network never holds the game, nor the app that is closing; if it fails, nothing is
    /// retried.
    fn send(json: &str) {
        let spawned = std::process::Command::new("/usr/bin/curl")
            .args(["--silent", "--max-time", "10", "--proto", "=https", "--user-agent", "HiraHira"])
            .args(["--header", "Content-Type: application/json", "--data-binary", json, ENDPOINT])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        match spawned {
            Ok(mut child) => {
                std::thread::spawn(move || child.wait());
            }
            Err(error) => report(&error),
        }
    }

    /// On macOS the audio can start right away.
    pub(crate) const AUDIO_NEEDS_GESTURE: bool = false;

    /// On macOS quitting closes the app, like its window.
    pub(crate) const WAY_OUT: WayOut = way_out(false);

    /// Only the browser's app has a shortcut to today's garden (ADR 0052).
    pub(crate) const fn opens_on_today() -> bool {
        false
    }

    /// The telemetry is on if `HIRAHIRA_TELEMETRY` is set, and not to 0.
    pub(crate) fn telemetry_wanted() -> bool {
        std::env::var_os("HIRAHIRA_TELEMETRY").is_some_and(|value| !value.is_empty() && value != "0")
    }

    /// The telemetry counts from the start of the program.
    pub(crate) fn telemetry_clock(started: Instant) -> Duration {
        started.elapsed()
    }

    /// Writes a line of the telemetry on the terminal, with the memory of the process, which the
    /// system's `ps` knows: on a thread of its own, in order, so that asking does not slow the game.
    pub(crate) fn telemetry_write(line: &str) {
        static LINES: OnceLock<mpsc::Sender<String>> = OnceLock::new();
        let lines = LINES.get_or_init(|| {
            let (sender, lines) = mpsc::channel::<String>();
            std::thread::spawn(move || {
                for line in lines {
                    match resident_bytes() {
                        Some(ram) => eprintln!("{line} ram={ram}"),
                        None => eprintln!("{line}"),
                    }
                }
            });
            sender
        });
        let _ = lines.send(line.to_owned());
    }

    /// An app on a phone may not start another program: there the lines go without the memory.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    const fn resident_bytes() -> Option<u64> {
        None
    }

    /// The memory of this process that is in the machine's RAM, in bytes.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn resident_bytes() -> Option<u64> {
        let process = std::process::id().to_string();
        let said =
            std::process::Command::new("/bin/ps").args(["-o", "rss=", "-p", &process]).output().ok()?;
        let kilobytes: u64 = String::from_utf8(said.stdout).ok()?.trim().parse().ok()?;
        Some(kilobytes * 1024)
    }

    /// On macOS there is no page to go to: quitting closes the app.
    pub(crate) const fn visit(_: &str) {}

    /// A different seed for every game.
    pub(crate) fn seed() -> u32 {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.subsec_nanos());
        nanos ^ std::process::id().rotate_left(16)
    }

    /// Today's date, from the system clock: it chooses the season the game starts
    /// with (ADR 0022). It is the UTC date: at the turn of a month it can be off by a few hours.
    pub(crate) fn today() -> Date {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        Date::from_unix_seconds(i64::try_from(seconds).unwrap_or(i64::MAX))
    }

    pub(crate) fn window_attributes() -> WindowAttributes {
        let window = Window::default_attributes().with_title("HiraHira");
        // On a phone the window is the screen: asked for a size, iOS would give that one.
        if super::ON_A_PHONE {
            return window;
        }
        window
            .with_inner_size(LogicalSize::new(1200.0, 800.0))
            .with_min_inner_size(LogicalSize::new(480.0, 400.0))
    }

    /// Prepares the drawing right away, with the backgrounds of all the arenas embedded in the program
    /// already hung, and hands it to the event loop: the first frame already shows the garden. The
    /// paintings are decoded each on a thread of its own while the GPU gets ready, and hung in the
    /// usual order once it is.
    pub(crate) fn prepare_renderer(window: Arc<Window>, proxy: &EventLoopProxy<Ready>, first: Season) {
        let size = super::canvas(&window);
        let ready = std::thread::scope(|scope| {
            let decoding: Vec<_> = Season::all()
                .map(|season| (season, scope.spawn(move || block_on(Bundled.painting(season)))))
                .collect();
            block_on(async {
                let mut renderer = Renderer::new(window, size.width, size.height).await?;
                telemetry::mark("gpu", &[("gpu", &hirahira_render::gpu_bytes())]);
                let decoded = decoding
                    .into_iter()
                    .map(|(season, thread)| {
                        (season, thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
                    })
                    .collect();
                let mut broken = Ok(());
                hang_everything(&Decoded(RefCell::new(decoded)), first, |season, painting| match painting {
                    Ok(painting) => {
                        if let Err(error) = renderer.hang(season, painting) {
                            report(&error);
                        }
                    }
                    Err(error) => broken = Err(error),
                })
                .await;
                telemetry::mark("paintings", &[("gpu", &hirahira_render::gpu_bytes())]);
                broken.map(|()| Box::new(renderer))
            })
        });
        // If the loop is already closed there is nothing left to draw.
        let _ = proxy.send_event(Ready::Renderer(ready));
    }

    /// The paintings bundled in the program, already decoded: each is handed over once, and one that
    /// is not among them is decoded when it is asked for.
    struct Decoded(RefCell<Vec<(Season, Result<Painting, Error>)>>);

    impl Gallery for Decoded {
        type Error = Error;

        fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Error>> {
            let mut decoded = self.0.borrow_mut();
            let found =
                decoded.iter().position(|(its, _)| *its == season).map(|at| decoded.swap_remove(at).1);
            ready(found.unwrap_or_else(|| block_on(Bundled.painting(season))))
        }
    }

    /// On macOS the paintings of all the arenas are already hung.
    pub(crate) const fn request_paintings(_: &EventLoopProxy<Ready>, _: Season) {}

    pub(crate) fn run(event_loop: EventLoop<Ready>, mut app: App) -> Result<(), Box<dyn std::error::Error>> {
        event_loop.run_app(&mut app)?;
        app.error.map_or(Ok(()), Err)
    }

    pub(crate) fn report(error: &dyn std::error::Error) {
        eprintln!("HiraHira: {error}");
    }

    /// Only the browser's page has something to show when the game begins.
    pub(crate) const fn begin() {}

    /// On macOS an error that stops the game exits the program: writing it out is enough.
    pub(crate) fn halt(error: &dyn std::error::Error) {
        report(error);
    }

    /// The settings in `~/Library/Application Support/HiraHira/settings.toml`, and the high scores
    /// beside them in `scores.toml` (ADR 0027).
    pub(crate) struct Store {
        folder: Option<std::path::PathBuf>,
    }

    impl Store {
        pub(crate) fn open() -> Self {
            let folder = std::env::var_os("HOME")
                .map(|home| std::path::PathBuf::from(home).join("Library/Application Support/HiraHira"));
            Self { folder }
        }

        /// The text of the file `name` in the folder, if it can be read.
        fn read(&self, name: &str) -> Option<String> {
            self.folder.as_ref().and_then(|folder| std::fs::read_to_string(folder.join(name)).ok())
        }

        /// Writes `text` in the file `name`, making the folder if needed. If it cannot, it says
        /// why and the game goes on.
        fn write(&self, name: &str, text: &str) {
            let Some(folder) = &self.folder else { return };
            // Beside it first, and then in its place: a write cut short leaves the file of before.
            let beside = folder.join(format!("{name}.new"));
            let written = std::fs::create_dir_all(folder)
                .and_then(|()| std::fs::write(&beside, text))
                .and_then(|()| std::fs::rename(&beside, folder.join(name)));
            if let Err(error) = written {
                report(&error);
            }
        }
    }

    impl SettingsStore for Store {
        fn load(&mut self) -> Settings {
            self.read(SETTINGS).map_or_else(Settings::default, |text| Settings::from_toml(&text))
        }

        fn save(&mut self, settings: Settings) {
            self.write(SETTINGS, &settings.to_toml());
        }
    }

    impl ScoresStore for Store {
        fn load_scores(&mut self) -> HighScores {
            self.read(SCORES).map_or_else(HighScores::default, |text| HighScores::from_toml(&text))
        }

        fn save_scores(&mut self, scores: &HighScores) {
            self.write(SCORES, &scores.to_toml());
        }
    }

    /// The files in the folder.
    const SETTINGS: &str = "settings.toml";
    const SCORES: &str = "scores.toml";

    #[cfg(test)]
    mod tests {
        use hirahira_game::Pace;

        use super::*;

        #[test]
        fn settings_survive_a_restart_in_a_file() {
            let folder = std::env::temp_dir().join(format!("hirahira-settings-{}", std::process::id()));
            let path = folder.join("new");
            let mut store = Store { folder: Some(path.clone()) };
            assert_eq!(store.load(), Settings::default(), "without a file the defaults apply");
            let chosen =
                Settings { pace: Pace::Breeze, sound: false, ..Settings::default().with_blossoms(3) };
            store.save(chosen);
            assert!(path.join("settings.toml").exists());
            assert_eq!(Store { folder: Some(path) }.load(), chosen, "a new store reads the file again");
            let _ = std::fs::remove_dir_all(folder);
            let mut nowhere = Store { folder: None };
            nowhere.save(chosen);
            assert_eq!(nowhere.load(), Settings::default());
        }

        #[test]
        fn the_high_scores_survive_a_restart_in_a_file_beside_the_settings() {
            // Given a store in a new folder, with the settings already saved
            let folder = std::env::temp_dir().join(format!("hirahira-scores-{}", std::process::id()));
            let mut store = Store { folder: Some(folder.clone()) };
            store.save(Settings::default().with_blossoms(5));
            assert_eq!(store.load_scores(), HighScores::default(), "without a file the tables are empty");
            // When a season is written in the table for five blossoms
            let mut scores = HighScores::default();
            let initials = hirahira_game::Initials::new("DG.").unwrap();
            scores.table_mut(5).insert(hirahira_game::Entry { initials, score: 1200 });
            store.save_scores(&scores);
            // Then it is in scores.toml beside settings.toml, and a new store reads it again
            assert!(folder.join("scores.toml").exists() && folder.join("settings.toml").exists());
            let mut again = Store { folder: Some(folder.clone()) };
            assert_eq!(again.load_scores(), scores);
            assert_eq!(again.load().blossoms, 5, "the settings are untouched");
            // And a damaged file gives what it can, without stopping anyone from playing
            let text = std::fs::read_to_string(folder.join("scores.toml")).unwrap();
            std::fs::write(folder.join("scores.toml"), text.replace("1200", "lots")).unwrap();
            assert_eq!(again.load_scores(), HighScores::default());
            std::fs::write(folder.join("scores.toml"), [0xFF, 0xFE, 0x00]).unwrap();
            assert_eq!(again.load_scores(), HighScores::default(), "not even text");
            let _ = std::fs::remove_dir_all(folder);
            // And a store that cannot write says why and goes on
            let blocked = std::env::temp_dir().join(format!("hirahira-blocked-{}", std::process::id()));
            std::fs::write(&blocked, "a file where the folder should be").unwrap();
            let mut nowhere = Store { folder: Some(blocked.clone()) };
            nowhere.save_scores(&scores);
            assert_eq!(nowhere.load_scores(), HighScores::default());
            let _ = std::fs::remove_file(blocked);
            Store { folder: None }.save_scores(&scores);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use core::time::Duration;
    use std::sync::Arc;

    use hirahira_game::{HighScores, ScoresStore, Settings, SettingsStore};
    use hirahira_garden::{Date, Season};
    use hirahira_render::{Gallery, Painting, Renderer, hang_in_order};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use winit::event_loop::{EventLoop, EventLoopProxy};
    use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys};
    use winit::window::{Window, WindowAttributes};

    use crate::app::{App, Ready};
    use crate::quit::{WayOut, way_out};
    use crate::statistics::{Said, VERSION};
    use crate::telemetry;

    pub(crate) use web_time::Instant;

    /// In the browser there is no menu row: the page sends the statistics unless Do Not Track or
    /// Global Privacy Control is set (ADR 0034).
    pub(crate) const ASKS_FOR_STATISTICS: bool = false;

    /// The game's part of the statistics goes to the page as a `hirahira-play` event, whose detail
    /// is the JSON of [`hirahira_game::stats::Play::to_page`]: the page adds the browser, the
    /// system, the screen and the GPU, and sends it once per game, at its end or when the page is
    /// hidden (ADR 0034). The settings' switch is the desktop app's: here it does not count.
    pub(crate) fn report_play(said: Said, _: bool, _: Option<&Renderer>, _: Option<&Window>) {
        tell("hirahira-play", &said.play.to_page(VERSION, said.game, said.ended));
    }

    /// The pond has faded and the game begins: the page shows its keys, or its gestures.
    pub(crate) fn begin() {
        tell("hirahira-begin", "");
    }

    /// An event for the page, on its window. False if the page answers with `preventDefault`: it
    /// sees to it itself.
    fn tell(name: &str, detail: &str) -> bool {
        let init = web_sys::CustomEventInit::new();
        init.set_detail(&JsValue::from_str(detail));
        init.set_cancelable(true);
        if let Some(window) = web_sys::window()
            && let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict(name, &init)
        {
            return window.dispatch_event(&event).unwrap_or(true);
        }
        true
    }

    /// The page's address has `name` after its question mark.
    fn asked_for(name: &str) -> bool {
        let search = web_sys::window().and_then(|window| window.location().search().ok());
        search.is_some_and(|search| {
            search.trim_start_matches('?').split('&').any(|part| part.split('=').next() == Some(name))
        })
    }

    /// The telemetry is on if the page's address has `?telemetry`.
    pub(crate) fn telemetry_wanted() -> bool {
        asked_for("telemetry")
    }

    /// The game opens on today's garden if the page's address has `?today`, as from the installed
    /// app's shortcut (ADR 0052).
    pub(crate) fn opens_on_today() -> bool {
        asked_for("today")
    }

    /// The telemetry counts from when the page was asked for, so that the download of the game
    /// counts too.
    pub(crate) fn telemetry_clock(started: Instant) -> Duration {
        let since_page = web_sys::window().and_then(|window| window.performance()).map(|clock| clock.now());
        since_page.map_or_else(|| started.elapsed(), |now| Duration::from_secs_f64(now / 1000.0))
    }

    /// Writes a line of the telemetry in the browser's console, with the memory of the wasm.
    pub(crate) fn telemetry_write(line: &str) {
        const PAGE: usize = 65_536;
        let wasm = core::arch::wasm32::memory_size::<0>() * PAGE;
        console_log(&JsValue::from_str(&format!("{line} wasm={wasm}")));
    }

    /// Browsers start the audio only after a gesture of the player.
    pub(crate) const AUDIO_NEEDS_GESTURE: bool = true;

    /// A page cannot close itself: quitting goes back to the landing page.
    pub(crate) const WAY_OUT: WayOut = way_out(true);

    /// The browser leaves the game for `address` of the site, unless the page has somewhere better to
    /// go, as in the installed app or without a network (ADR 0052).
    pub(crate) fn visit(address: &str) {
        if !tell("hirahira-leave", address) {
            return;
        }
        let left = web_sys::window().map(|window| window.location().set_href(address));
        if let Some(Err(error)) = left {
            console_error(&error);
        }
    }

    /// A different seed for every game.
    pub(crate) fn seed() -> u32 {
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).unwrap_or_default();
        now.subsec_nanos() ^ u32::try_from(now.as_secs() & 0xFFFF_FFFF).unwrap_or(0).rotate_left(16)
    }

    /// Today's date, from the browser's clock: it chooses the season the game starts
    /// with (ADR 0022). It is the UTC date: at the turn of a month it can be off by a few hours.
    pub(crate) fn today() -> Date {
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).unwrap_or_default();
        Date::from_unix_seconds(i64::try_from(now.as_secs()).unwrap_or(i64::MAX))
    }

    /// The canvas is appended to the page, receives the keys and does not scroll the page with the arrows.
    pub(crate) fn window_attributes() -> WindowAttributes {
        Window::default_attributes()
            .with_title("HiraHira")
            .with_append(true)
            .with_focusable(true)
            .with_prevent_default(true)
    }

    /// In the browser the GPU answers asynchronously: the drawing reaches the loop when it is ready,
    /// without backgrounds. Then the paintings of the arena of `first` are downloaded, its season's
    /// first, and each one reaches the loop as soon as the browser has decoded it (ADR 0017).
    pub(crate) fn prepare_renderer(window: Arc<Window>, proxy: &EventLoopProxy<Ready>, first: Season) {
        let size = super::canvas(&window);
        let proxy = proxy.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let ready = Renderer::new(window, size.width, size.height).await.map(Box::new);
            let drawing = ready.is_ok();
            telemetry::mark("gpu", &[("gpu", &hirahira_render::gpu_bytes())]);
            let _ = proxy.send_event(Ready::Renderer(ready));
            if !drawing {
                return;
            }
            download(&proxy, first).await;
        });
    }

    /// Downloads the paintings of an arena chosen in the menu, the one of the season `first` first.
    pub(crate) fn request_paintings(proxy: &EventLoopProxy<Ready>, first: Season) {
        let proxy = proxy.clone();
        wasm_bindgen_futures::spawn_local(async move { download(&proxy, first).await });
    }

    /// Downloads the paintings of the arena of `first` and hands them to the loop one at a time.
    async fn download(proxy: &EventLoopProxy<Ready>, first: Season) {
        hang_in_order(&Downloads, first, rest, |season, painting| match painting {
            Ok(painting) => {
                let _ = proxy.send_event(Ready::Background(season, painting));
            }
            // Without the painting the season's colour remains, until it is asked for again and arrives.
            Err(error) => console_error(&error),
        })
        .await;
    }

    /// Lets `wait` pass, while the page goes on.
    async fn rest(wait: Duration) {
        let wait = i32::try_from(wait.as_millis()).unwrap_or(i32::MAX);
        let promise = js_sys::Promise::new(&mut |done, _| {
            if let Some(window) = web_sys::window() {
                let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&done, wait);
            }
        });
        let _ = JsFuture::from(promise).await;
    }

    /// The backgrounds version, which `scripts/build-web.sh` derives from their content: the
    /// address changes when the paintings change, and the browser can cache them for a long time.
    const BACKGROUNDS_VERSION: &str = match option_env!("HIRAHIRA_BACKGROUNDS_VERSION") {
        Some(version) => version,
        None => "dev",
    };

    /// The paintings published next to the game in `backgrounds/`, with the name the catalogue
    /// gives them, decoded by the browser.
    struct Downloads;

    impl Gallery for Downloads {
        type Error = JsValue;

        async fn painting(&self, season: Season) -> Result<Painting, JsValue> {
            let window = web_sys::window().ok_or_else(|| JsValue::from_str("HiraHira: no window"))?;
            let file = season.set().backdrop.file;
            let address = format!("backgrounds/{file}.webp?v={BACKGROUNDS_VERSION}");
            let response: web_sys::Response =
                JsFuture::from(window.fetch_with_str(&address)).await?.dyn_into()?;
            if !response.ok() {
                return Err(JsValue::from_str(&format!("HiraHira: {address}: {}", response.status())));
            }
            let blob: web_sys::Blob = JsFuture::from(response.blob()?).await?.dyn_into()?;
            telemetry::mark("downloaded", &[("name", &file), ("bytes", &blob.size())]);
            let bitmap = JsFuture::from(window.create_image_bitmap_with_blob(&blob)?).await?.dyn_into()?;
            Ok(Painting::Bitmap(bitmap))
        }
    }

    /// In the browser the event loop goes on after returning: errors reach the console.
    #[allow(clippy::unnecessary_wraps, reason = "same signature as the macOS version")]
    pub(crate) fn run(event_loop: EventLoop<Ready>, app: App) -> Result<(), Box<dyn std::error::Error>> {
        // Without this a program that stops says only "unreachable" in the browser, and the player sees
        // a still picture: the page says what to do.
        std::panic::set_hook(Box::new(|panic| {
            console_error(&JsValue::from_str(&format!("HiraHira: {panic}")));
            tell("hirahira-panic", &panic.to_string());
        }));
        event_loop.spawn_app(app);
        Ok(())
    }

    pub(crate) fn report(error: &dyn std::error::Error) {
        console_error(&JsValue::from_str(&format!("HiraHira: {error}")));
    }

    /// An error that stops the game, such as a WebGPU GPU that does not answer, also reaches the
    /// page as a `hirahira-halt` event: the page explains to the player what is missing instead of
    /// staying empty (ADR 0023).
    pub(crate) fn halt(error: &dyn std::error::Error) {
        report(error);
        tell("hirahira-halt", &error.to_string());
    }

    /// The settings key in the page's storage, and the high scores' beside it (ADR 0027).
    const KEY: &str = "hirahira-settings";
    const SCORES_KEY: &str = "hirahira-scores";

    /// The settings and the high scores in the page's `localStorage`.
    pub(crate) struct Store {
        storage: Option<web_sys::Storage>,
    }

    impl Store {
        pub(crate) fn open() -> Self {
            Self { storage: web_sys::window().and_then(|window| window.local_storage().ok().flatten()) }
        }
    }

    impl SettingsStore for Store {
        fn load(&mut self) -> Settings {
            let text = self.storage.as_ref().and_then(|storage| storage.get_item(KEY).ok().flatten());
            text.map_or_else(Settings::default, |text| Settings::from_toml(&text))
        }

        fn save(&mut self, settings: Settings) {
            if let Some(storage) = &self.storage
                && storage.set_item(KEY, &settings.to_toml()).is_err()
            {
                console_error(&JsValue::from_str("HiraHira: settings not saved"));
            }
        }
    }

    impl ScoresStore for Store {
        fn load_scores(&mut self) -> HighScores {
            let text = self.storage.as_ref().and_then(|storage| storage.get_item(SCORES_KEY).ok().flatten());
            text.map_or_else(HighScores::default, |text| HighScores::from_toml(&text))
        }

        fn save_scores(&mut self, scores: &HighScores) {
            if let Some(storage) = &self.storage
                && storage.set_item(SCORES_KEY, &scores.to_toml()).is_err()
            {
                console_error(&JsValue::from_str("HiraHira: high scores not saved"));
            }
        }
    }

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console, js_name = error)]
        fn console_error(message: &JsValue);
        #[wasm_bindgen(js_namespace = console, js_name = log)]
        fn console_log(message: &JsValue);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::*;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::*;

/// The game runs on a phone.
pub(crate) const ON_A_PHONE: bool = cfg!(any(target_os = "ios", target_os = "android"));

/// The player can close the game from the game: an app for iOS does not close itself.
pub(crate) const CAN_QUIT: bool = !cfg!(target_os = "ios");

/// The strips of `window` under the clock, the camera and the home bar: on iOS, what winit leaves out
/// of the inner size.
pub(crate) fn insets(window: &winit::window::Window) -> hirahira_game::Insets {
    if !cfg!(target_os = "ios") {
        return hirahira_game::Insets::NONE;
    }
    let (Ok(outer), Ok(inner)) = (window.outer_position(), window.inner_position()) else {
        return hirahira_game::Insets::NONE;
    };
    let (whole, clear) = (window.outer_size().cast::<f32>(), window.inner_size().cast::<f32>());
    let (outer, inner) = (outer.cast::<f32>(), inner.cast::<f32>());
    let (left, top) = (inner.x - outer.x, inner.y - outer.y);
    hirahira_game::Insets {
        left,
        top,
        right: whole.width - clear.width - left,
        bottom: whole.height - clear.height - top,
    }
}

/// The size of the picture. On iOS winit's inner size leaves out the notch and the home bar, but the
/// picture is laid over the whole screen, and the touches are counted from its corner.
pub(crate) fn canvas(window: &winit::window::Window) -> winit::dpi::PhysicalSize<u32> {
    if cfg!(target_os = "ios") { window.outer_size() } else { window.inner_size() }
}
