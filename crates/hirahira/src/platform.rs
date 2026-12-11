//! Ciò che cambia tra macOS e browser: orologio, seme, finestra, avvio del disegno e del ciclo
//! degli eventi.

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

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
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::sync::Arc;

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
