//! The Web Platform Status page (`/status`): what the game needs from the browser, each checked
//! live by the page's script, with what it is for and what to do when it is missing. The rows are
//! written here; the script in `templates/status.html` has one probe for each row's id, and a test
//! checks that every row has its probe.

/// How much the game needs a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Without it the game cannot start.
    Game,
    /// Without it the game starts, but loses something: the sound, the saved choices.
    Part,
    /// The game does not use it: it is listed because web games often need it.
    No,
}

impl Need {
    /// The word for the need, as the page writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Game => "required",
            Self::Part => "recommended",
            Self::No => "not used",
        }
    }
}

/// A feature of the browser the page checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    /// The id of the row, and of the script's probe.
    pub id: &'static str,
    /// The name of the feature.
    pub name: &'static str,
    /// How much the game needs it.
    pub need: Need,
    /// What the game uses it for.
    pub why: &'static str,
    /// What to do when it is missing.
    pub fix: &'static str,
}

/// The checks, in the order the page shows them: the first one missing explains the rest.
pub const CHECKS: &[Check] = &[
    Check {
        id: "secure-context",
        name: "Secure connection",
        need: Need::Game,
        why: "WebGPU only works on pages served over HTTPS, or from this computer.",
        fix: "Open the game from its own secure address: <a href=\"https://hirahira.keepcalm.fun/play\">play HiraHira</a>.",
    },
    Check {
        id: "webassembly",
        name: "WebAssembly",
        need: Need::Game,
        why: "The game is written in Rust and runs in the browser as WebAssembly.",
        fix: "Every current browser has it: update yours, and check that no security setting or policy turns \
              it off.",
    },
    Check {
        id: "webgpu",
        name: "WebGPU",
        need: Need::Game,
        why: "Every blossom, petal and koi is drawn on the graphics card with WebGPU.",
        fix: "Use Chrome or Edge, Safari 26 or later on Mac, or Firefox where WebGPU is turned on. On iPhone and \
              iPad every browser uses Safari's engine: update to iOS or iPadOS 26 and play in Safari. In Chrome \
              on Linux it may still need the <code>chrome://flags/#enable-unsafe-webgpu</code> flag.",
    },
    Check {
        id: "adapter",
        name: "Graphics adapter",
        need: Need::Game,
        why: "WebGPU has to find a graphics card, or a software stand-in, to draw on.",
        fix: "Turn on hardware acceleration in the browser's settings and update the graphics drivers. In \
              Chrome, <code>chrome://gpu</code> tells why WebGPU is off.",
    },
    Check {
        id: "device",
        name: "Graphics device",
        need: Need::Game,
        why: "The game asks for no optional feature and only the limits every WebGPU device guarantees.",
        fix: "Close other tabs or apps that use the graphics card, then reload; if it persists, restart the \
              browser.",
    },
    Check {
        id: "image-bitmap",
        name: "Image decoding in the background",
        need: Need::Game,
        why: "The painted gardens arrive after the game starts and the browser decodes them with \
              <code>createImageBitmap</code>.",
        fix: "Update your browser.",
    },
    Check {
        id: "audio",
        name: "Web Audio",
        need: Need::Part,
        why: "The music, the effects and the ambience are synthesised by the game and played through Web \
              Audio.",
        fix: "Without it the game plays in silence. Update your browser, or allow sound for this site.",
    },
    Check {
        id: "storage",
        name: "Local storage",
        need: Need::Part,
        why: "Your choices in the menu are saved in the page's local storage and come back next time.",
        fix: "Without it your choices last until the page closes. Allow this site to store data, or leave \
              private browsing.",
    },
    Check {
        id: "audio-worklet",
        name: "AudioWorklet",
        need: Need::No,
        why: "The game's sound uses plain Web Audio buffers, so it does not need AudioWorklet.",
        fix: "Nothing to do.",
    },
    Check {
        id: "gamepad",
        name: "Gamepad",
        need: Need::No,
        why: "HiraHira plays with the keyboard, the mouse or a touch screen; it does not read gamepads yet.",
        fix: "Nothing to do.",
    },
];

/// The rows of the page, in HTML: each starts as "checking" and the script fills it in.
#[must_use]
pub fn rows() -> String {
    CHECKS
        .iter()
        .map(|check| {
            format!(
                "        <li class=\"check\" data-check=\"{id}\" data-need=\"{need:?}\" data-state=\"checking\">
          <div class=\"check-head\">
            <h3>{name} <span class=\"need\">{word}</span></h3>
            <span class=\"badge\" role=\"status\">Checking…</span>
          </div>
          <p class=\"why\">{why}</p>
          <dl class=\"details\" hidden></dl>
          <p class=\"fix\" hidden>{fix}</p>
        </li>",
                id = check.id,
                need = check.need,
                name = check.name,
                word = check.need.word(),
                why = check.why,
                fix = check.fix,
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_check_has_its_probe_in_the_page_script() {
        let page = include_str!("../templates/status.html");
        for check in CHECKS {
            assert!(page.contains(&format!("\"{}\": async", check.id)), "{} has no probe", check.id);
        }
    }

    #[test]
    fn rows_start_as_checking_and_name_their_need() {
        let rows = rows();
        assert_eq!(rows.matches("data-state=\"checking\"").count(), CHECKS.len());
        assert!(
            rows.contains("data-need=\"Game\"")
                && rows.contains("data-need=\"Part\"")
                && rows.contains("data-need=\"No\"")
        );
        let words: Vec<&str> = [Need::Game, Need::Part, Need::No].map(Need::word).to_vec();
        assert_eq!(words, ["required", "recommended", "not used"]);
    }
}
