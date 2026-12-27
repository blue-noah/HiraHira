//! The keys of the MSX's game, whose crate is not in the workspace: the tests of its tables run here. And the
//! touch buttons of its player in the browser, which press those keys.

#[path = "../../../msx/hirahira-msx/src/keys.rs"]
#[allow(dead_code)]
mod keys;

use hirahira_controls::{Action, Platform, ways};

#[test]
fn every_touch_button_of_the_player_is_a_key_of_the_game() {
    let page = include_str!("../../../msx/player/index.html");
    let codes: Vec<&str> =
        page.split("data-code=\"").skip(1).map(|rest| rest.split('"').next().unwrap()).collect();
    let does = |code: &str, action: Action| {
        ways(Platform::Msx, action).iter().copied().flatten().any(|key| key.code() == code)
    };
    for code in &codes {
        assert!(Action::ALL.into_iter().any(|action| does(code, action)), "{code} does nothing");
        assert!(page.contains(&format!("{code}: ")), "{code} has no key code");
    }
    // With the buttons alone the game can be played, paused, resumed and left.
    for action in Action::ALL.into_iter().filter(|&action| !ways(Platform::Msx, action).is_empty()) {
        // Yes and No are chosen with the arrows and Space, and leaving is Esc's; the sound is a row of the menu.
        let through_others = matches!(action, Action::Yes | Action::No | Action::Quit | Action::Sound);
        assert!(through_others || codes.iter().any(|code| does(code, action)), "no button to {action:?}");
    }
}
