//! Where quitting leads, after the question has been answered yes (ADR 0026). On macOS the app
//! exits as when the window is closed; in the browser a page cannot close itself, so the
//! landing page comes back in its place.

/// The landing page of the site: the game is at `/play`.
pub(crate) const LANDING: &str = "/";

/// The way out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WayOut {
    /// The event loop ends, as when the window is closed: the settings are already saved.
    Close,
    /// The browser goes to this address of the site.
    Visit(&'static str),
}

/// The way out of the game in a browser, or in a window of its own.
pub(crate) const fn way_out(in_browser: bool) -> WayOut {
    if in_browser { WayOut::Visit(LANDING) } else { WayOut::Close }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_macos_quitting_closes_the_app_like_its_window() {
        assert_eq!(way_out(false), WayOut::Close);
    }

    #[test]
    fn in_the_browser_quitting_goes_back_to_the_landing_page_not_to_the_game() {
        assert_eq!(way_out(true), WayOut::Visit("/"));
        assert_ne!(LANDING, "/play");
    }

    #[test]
    fn this_build_takes_the_way_out_of_its_platform() {
        let expected = if cfg!(target_arch = "wasm32") { WayOut::Visit(LANDING) } else { WayOut::Close };
        assert_eq!(crate::platform::WAY_OUT, expected);
    }
}
