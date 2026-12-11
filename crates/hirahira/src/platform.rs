//! Ciò che cambia tra macOS e browser: orologio, seme, finestra, avvio del disegno e del ciclo
//! degli eventi.

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

    use hirahira_game::{Settings, SettingsStore};
    use hirahira_render::{Renderer, block_on};
    use winit::dpi::LogicalSize;
    use winit::event_loop::{EventLoop, EventLoopProxy};
    use winit::window::{Window, WindowAttributes};

    use crate::app::{App, Ready};

    pub(crate) use std::time::Instant;

    /// Su macOS l'audio può partire subito.
    pub(crate) const AUDIO_NEEDS_GESTURE: bool = false;

    /// Un seme diverso a ogni partita.
    pub(crate) fn seed() -> u32 {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.subsec_nanos());
        nanos ^ std::process::id().rotate_left(16)
    }

    pub(crate) fn window_attributes() -> WindowAttributes {
        Window::default_attributes()
            .with_title("HiraHira")
            .with_inner_size(LogicalSize::new(1200.0, 800.0))
            .with_min_inner_size(LogicalSize::new(480.0, 400.0))
    }

    /// Prepara il disegno subito e lo consegna al ciclo degli eventi.
    pub(crate) fn prepare_renderer(window: Arc<Window>, proxy: &EventLoopProxy<Ready>) {
        let size = window.inner_size();
        let ready = block_on(Renderer::new(window, size.width, size.height));
        // Se il ciclo è già chiuso non c'è più niente da disegnare.
        let _ = proxy.send_event(ready);
    }

    pub(crate) fn run(event_loop: EventLoop<Ready>, mut app: App) -> Result<(), Box<dyn std::error::Error>> {
        event_loop.run_app(&mut app)?;
        app.error.map_or(Ok(()), Err)
    }

    pub(crate) fn report(error: &dyn std::error::Error) {
        eprintln!("HiraHira: {error}");
    }

    /// Le impostazioni in `~/Library/Application Support/HiraHira/settings.toml`.
    pub(crate) struct Store {
        path: Option<std::path::PathBuf>,
    }

    impl Store {
        pub(crate) fn open() -> Self {
            let path = std::env::var_os("HOME").map(|home| {
                std::path::PathBuf::from(home).join("Library/Application Support/HiraHira/settings.toml")
            });
            Self { path }
        }
    }

    impl SettingsStore for Store {
        fn load(&mut self) -> Settings {
            let text = self.path.as_ref().and_then(|path| std::fs::read_to_string(path).ok());
            text.map_or_else(Settings::default, |text| Settings::from_toml(&text))
        }

        fn save(&mut self, settings: Settings) {
            let Some(path) = &self.path else { return };
            let written = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(path, settings.to_toml()));
            if let Err(error) = written {
                report(&error);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use hirahira_game::Pace;

        use super::*;

        #[test]
        fn settings_survive_a_restart_in_a_file() {
            let folder = std::env::temp_dir().join(format!("hirahira-settings-{}", std::process::id()));
            let path = folder.join("nuova/settings.toml");
            let mut store = Store { path: Some(path.clone()) };
            assert_eq!(store.load(), Settings::default(), "senza file valgono quelle predefinite");
            let chosen =
                Settings { pace: Pace::Breeze, sound: false, ..Settings::default().with_blossoms(3) };
            store.save(chosen);
            assert_eq!(Store { path: Some(path) }.load(), chosen, "un archivio nuovo rilegge il file");
            let _ = std::fs::remove_dir_all(folder);
            let mut nowhere = Store { path: None };
            nowhere.save(chosen);
            assert_eq!(nowhere.load(), Settings::default());
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::sync::Arc;

    use hirahira_game::{Settings, SettingsStore};
    use hirahira_render::Renderer;
    use wasm_bindgen::JsValue;
    use winit::event_loop::{EventLoop, EventLoopProxy};
    use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys};
    use winit::window::{Window, WindowAttributes};

    use crate::app::{App, Ready};

    pub(crate) use web_time::Instant;

    /// I browser fanno partire l'audio solo dopo un gesto del giocatore.
    pub(crate) const AUDIO_NEEDS_GESTURE: bool = true;

    /// Un seme diverso a ogni partita.
    pub(crate) fn seed() -> u32 {
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).unwrap_or_default();
        now.subsec_nanos() ^ u32::try_from(now.as_secs() & 0xFFFF_FFFF).unwrap_or(0).rotate_left(16)
    }

    /// Il canvas si aggiunge alla pagina, riceve i tasti e non fa scorrere la pagina con le frecce.
    pub(crate) fn window_attributes() -> WindowAttributes {
        Window::default_attributes()
            .with_title("HiraHira")
            .with_append(true)
            .with_focusable(true)
            .with_prevent_default(true)
    }

    /// Nel browser la GPU risponde in modo asincrono: il disegno arriva al ciclo quando è pronto.
    pub(crate) fn prepare_renderer(window: Arc<Window>, proxy: &EventLoopProxy<Ready>) {
        let size = window.inner_size();
        let proxy = proxy.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let ready = Renderer::new(window, size.width, size.height).await;
            let _ = proxy.send_event(ready);
        });
    }

    /// Nel browser il ciclo degli eventi continua dopo il ritorno: gli errori arrivano in console.
    #[allow(clippy::unnecessary_wraps, reason = "stessa firma della versione per macOS")]
    pub(crate) fn run(event_loop: EventLoop<Ready>, app: App) -> Result<(), Box<dyn std::error::Error>> {
        event_loop.spawn_app(app);
        Ok(())
    }

    pub(crate) fn report(error: &dyn std::error::Error) {
        console_error(&JsValue::from_str(&format!("HiraHira: {error}")));
    }

    /// La chiave delle impostazioni nello spazio della pagina.
    const KEY: &str = "hirahira-settings";

    /// Le impostazioni nel `localStorage` della pagina.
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
                console_error(&JsValue::from_str("HiraHira: impostazioni non salvate"));
            }
        }
    }

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console, js_name = error)]
        fn console_error(message: &JsValue);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::*;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::*;
