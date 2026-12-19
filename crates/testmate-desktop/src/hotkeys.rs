//! Configurable global hotkeys (spec J4, J-R1 items 1, 8, 9; J-R2 items 6, 10).
//!
//! Rules that need no OS live at the top and are unit tested; the
//! registration helpers below use the global-shortcut plugin.

use std::collections::{BTreeMap, BTreeSet};

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

use crate::settings::{Hotkeys, HOTKEY_ACTIONS};

/// The first-launch alternative set (J-R2 item 10): ⌘/Ctrl+Alt+Shift+F7–F10.
pub(crate) const ALTERNATIVES: [(&str, &str); 4] = [
    ("showHideBar", "CommandOrControl+Alt+Shift+F7"),
    ("capture", "CommandOrControl+Alt+Shift+F8"),
    ("region", "CommandOrControl+Alt+Shift+F9"),
    ("resultMenu", "CommandOrControl+Alt+Shift+F10"),
];

/// Parse an accelerator; an error names the problem for the tester.
pub(crate) fn parse(accel: &str) -> Result<Shortcut, String> {
    accel
        .parse::<Shortcut>()
        .map_err(|_| format!("{accel} is not a key combination the app can use."))
}

/// Check a newly recorded key (J4 Record, J-R1 item 9): at least one of
/// ⌘/Ctrl/Alt, and not a key the system keeps for itself.
pub(crate) fn check_new(accel: &str) -> Result<Shortcut, String> {
    let sc = parse(accel)?;
    let needs = Modifiers::SUPER | Modifiers::CONTROL | Modifiers::ALT;
    if !sc.mods.intersects(needs) {
        return Err("Add ⌘, Ctrl or Alt: Shift alone is not enough.".into());
    }
    if reserved(&sc) {
        return Err("Reserved by the system".into());
    }
    Ok(sc)
}

/// Keys the OS keeps: ⌘Q/W/H/M/Tab/Space, ⌘⇧3/4/5, Ctrl+arrows, Alt+Tab,
/// Alt+F4, and any Windows-key combination.
pub(crate) fn reserved(sc: &Shortcut) -> bool {
    let m = sc.mods;
    let only = |want: Modifiers| m == want;
    let arrows = [Code::ArrowLeft, Code::ArrowRight, Code::ArrowUp, Code::ArrowDown];
    if cfg!(target_os = "macos") {
        let cmd_keys = [Code::KeyQ, Code::KeyW, Code::KeyH, Code::KeyM, Code::Tab, Code::Space];
        if only(Modifiers::SUPER) && cmd_keys.contains(&sc.key) {
            return true;
        }
        if only(Modifiers::SUPER | Modifiers::SHIFT) && [Code::Digit3, Code::Digit4, Code::Digit5].contains(&sc.key) {
            return true;
        }
    } else if m.contains(Modifiers::SUPER) {
        return true;
    }
    (only(Modifiers::CONTROL) && arrows.contains(&sc.key))
        || (only(Modifiers::ALT) && [Code::Tab, Code::F4].contains(&sc.key))
}

/// Actions whose key is the same as another action's: action → the other.
pub(crate) fn duplicates(hk: &Hotkeys) -> BTreeMap<&'static str, &'static str> {
    let parsed: Vec<(&'static str, u32)> = hk
        .pairs()
        .into_iter()
        .filter(|(_, k)| !k.is_empty())
        .filter_map(|(a, k)| Some((a, parse(k).ok()?.id())))
        .collect();
    let mut out = BTreeMap::new();
    for (i, (a, id)) in parsed.iter().enumerate() {
        if let Some((other, _)) = parsed
            .iter()
            .enumerate()
            .find(|(j, (_, o))| *j != i && o == id)
            .map(|(_, p)| p)
        {
            out.insert(*a, *other);
        }
    }
    out
}

/// `hotkeyStates`: `ok`, `conflict`, `duplicate:<action>` or `none`.
pub(crate) fn states(hk: &Hotkeys, conflicts: &BTreeSet<String>) -> BTreeMap<&'static str, String> {
    let dups = duplicates(hk);
    hk.pairs()
        .into_iter()
        .map(|(a, k)| {
            let s = if k.is_empty() {
                "none".to_string()
            } else if let Some(o) = dups.get(a) {
                format!("duplicate:{o}")
            } else if conflicts.contains(a) || parse(k).is_err() {
                "conflict".to_string()
            } else {
                "ok".to_string()
            };
            (a, s)
        })
        .collect()
}

/// The action a pressed shortcut belongs to (the first one, for duplicates).
pub(crate) fn action_for(hk: &Hotkeys, sc: &Shortcut) -> Option<&'static str> {
    HOTKEY_ACTIONS.iter().copied().find(|a| {
        hk.get(a)
            .filter(|k| !k.is_empty())
            .and_then(|k| parse(k).ok())
            .is_some_and(|p| p.id() == sc.id())
    })
}

// ---------------------------------------------------------------- registration

/// Register one key unless it is ours already. `false` = used by another app.
pub(crate) fn register(app: &AppHandle, accel: &str) -> bool {
    let Ok(sc) = parse(accel) else { return false };
    let gs = app.global_shortcut();
    gs.is_registered(sc) || gs.register(sc).is_ok()
}

/// Release one key, unless another action still uses it.
pub(crate) fn release(app: &AppHandle, hk: &Hotkeys, accel: &str) {
    let Ok(sc) = parse(accel) else { return };
    let still_used = hk
        .pairs()
        .iter()
        .any(|(_, k)| parse(k).is_ok_and(|p| p.id() == sc.id()));
    let gs = app.global_shortcut();
    if !still_used && gs.is_registered(sc) {
        let _ = gs.unregister(sc);
    }
}

/// Register every assigned key; returns the actions that failed.
pub(crate) fn register_all(app: &AppHandle, hk: &Hotkeys) -> BTreeSet<String> {
    hk.pairs()
        .into_iter()
        .filter(|(_, k)| !k.is_empty())
        .filter(|(_, k)| !register(app, k))
        .map(|(a, _)| a.to_string())
        .collect()
}

/// Release every key (while Record listens, J4).
pub(crate) fn unregister_all(app: &AppHandle, hk: &Hotkeys) {
    let gs = app.global_shortcut();
    for (_, k) in hk.pairs() {
        if let Ok(sc) = parse(k) {
            if gs.is_registered(sc) {
                let _ = gs.unregister(sc);
            }
        }
    }
}

/// Hand focus back to the app under test (`bar_release_focus`). Best effort.
pub(crate) mod focus {
    /// Remember the foreground window before the result menu takes focus (Windows).
    pub(crate) fn remember() -> Option<isize> {
        imp::foreground()
    }

    /// Give focus back: Windows to the remembered window; macOS hides the
    /// app so the previous app becomes active, then shows the bar again.
    pub(crate) fn release(app: &tauri::AppHandle, previous: Option<isize>) {
        imp::release(app, previous);
    }

    #[cfg(target_os = "windows")]
    #[allow(unsafe_code)]
    mod imp {
        #[link(name = "user32")]
        extern "system" {
            fn GetForegroundWindow() -> isize;
            fn SetForegroundWindow(hwnd: isize) -> i32;
        }

        pub fn foreground() -> Option<isize> {
            // SAFETY: no arguments; returns a window handle or 0.
            let h = unsafe { GetForegroundWindow() };
            (h != 0).then_some(h)
        }

        pub fn release(_app: &tauri::AppHandle, previous: Option<isize>) {
            if let Some(h) = previous {
                // SAFETY: a handle from GetForegroundWindow; a stale one only makes the call fail.
                let _ = unsafe { SetForegroundWindow(h) };
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    mod imp {
        use tauri::Manager;

        pub(super) fn foreground() -> Option<isize> {
            None
        }

        pub(super) fn release(app: &tauri::AppHandle, _previous: Option<isize>) {
            #[cfg(target_os = "macos")]
            {
                let _ = app.hide();
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            if let Some(w) = app.get_webview_window("main") {
                // Shown again without taking the keyboard focus back.
                let _ = w.set_focusable(false);
                let _ = w.show();
                let _ = w.set_focusable(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicates_are_found_both_ways() {
        let mut hk = Hotkeys::default();
        assert!(duplicates(&hk).is_empty());
        hk.pass = "CommandOrControl+Shift+F8".into();
        let d = duplicates(&hk);
        assert_eq!(d.get("pass"), Some(&"capture"));
        assert_eq!(d.get("capture"), Some(&"pass"));
        let st = states(&hk, &BTreeSet::new());
        assert_eq!(st["pass"], "duplicate:capture");
        assert_eq!(st["region"], "ok");
        assert_eq!(st["fail"], "none");
        // Spelling and order do not matter.
        hk.pass = "shift+CmdOrCtrl+f8".into();
        assert_eq!(duplicates(&hk).get("pass"), Some(&"capture"));
    }

    #[test]
    fn conflict_state_and_lookup() {
        let hk = Hotkeys::default();
        let conflicts: BTreeSet<String> = ["region".to_string()].into();
        assert_eq!(states(&hk, &conflicts)["region"], "conflict");
        let sc = parse("CommandOrControl+Shift+F10").unwrap();
        assert_eq!(action_for(&hk, &sc), Some("resultMenu"));
        assert_eq!(action_for(&hk, &parse("Alt+F1").unwrap()), None);
    }

    #[test]
    fn recorded_keys_need_a_modifier_and_not_a_reserved_one() {
        assert!(check_new("CommandOrControl+Shift+F8").is_ok());
        assert!(check_new("Alt+P").is_ok());
        assert!(check_new("Shift+F8").unwrap_err().contains("Shift alone"));
        assert!(check_new("F8").is_err());
        assert_eq!(check_new("Alt+F4").unwrap_err(), "Reserved by the system");
        assert_eq!(check_new("Alt+Tab").unwrap_err(), "Reserved by the system");
        assert_eq!(check_new("Control+ArrowLeft").unwrap_err(), "Reserved by the system");
        if cfg!(target_os = "macos") {
            assert_eq!(check_new("Command+Q").unwrap_err(), "Reserved by the system");
            assert_eq!(check_new("Command+Shift+4").unwrap_err(), "Reserved by the system");
        } else {
            assert_eq!(check_new("Super+P").unwrap_err(), "Reserved by the system");
        }
        assert!(check_new("nonsense+key").is_err());
    }

    #[test]
    fn alternatives_cover_f7_to_f10_and_are_valid() {
        for (a, k) in ALTERNATIVES {
            assert!(HOTKEY_ACTIONS.contains(&a));
            assert!(check_new(k).is_ok(), "{k}");
        }
        assert!(ALTERNATIVES.iter().any(|(_, k)| k.ends_with("F7")));
    }
}
