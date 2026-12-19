//! Configurable global hotkeys (spec J4, J-R1 items 1, 8, 9; J-R2 items 6, 10).
//!
//! Rules that need no OS live at the top and are unit tested; the
//! registration helpers below use the global-shortcut plugin.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

use crate::settings::{Hotkeys, HOTKEY_ACTIONS};

/// The first-launch alternative set (K-R3 UX 1): ⌘⌥⇧ / Ctrl+Alt+Shift + 7,
/// 8, 9, 0, mirroring F7–F10.
pub(crate) const ALTERNATIVES: [(&str, &str); 4] = [
    ("showHideBar", "CommandOrControl+Alt+Shift+Digit7"),
    ("capture", "CommandOrControl+Alt+Shift+Digit8"),
    ("region", "CommandOrControl+Alt+Shift+Digit9"),
    ("resultMenu", "CommandOrControl+Alt+Shift+Digit0"),
];

/// Parse an accelerator; an error names the problem for the tester.
pub(crate) fn parse(accel: &str) -> Result<Shortcut, String> {
    accel
        .parse::<Shortcut>()
        .map_err(|_| format!("{accel} is not a key combination the app can use."))
}

/// Why a key can't be used (`hotkey_check` codes, K-R3 copy `hk.*`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Refusal {
    /// `common`, `types`, `system`, `used` or `format`.
    pub code: &'static str,
    pub text: String,
}

fn refusal(code: &'static str, text: String) -> Refusal {
    Refusal { code, text }
}

/// Two keys that follow the rule, as examples in the `common` refusal
/// (Apple order ⌃⌥⇧⌘ on macOS).
fn examples() -> &'static str {
    if cfg!(target_os = "macos") {
        "⇧⌘F2 or ⌥⇧⌘K"
    } else {
        "Ctrl+Shift+F2 or Ctrl+Alt+Shift+K"
    }
}

/// How a key is shown: `⌃⌥⇧⌘F8` on macOS, `Ctrl+Alt+Shift+F8` elsewhere.
pub(crate) fn display(sc: &Shortcut) -> String {
    let key = format!("{:?}", sc.key);
    let key = key
        .strip_prefix("Key")
        .or_else(|| key.strip_prefix("Digit"))
        .unwrap_or(&key)
        .to_string();
    let m = sc.mods;
    if cfg!(target_os = "macos") {
        let mut out = String::new();
        for (flag, sym) in [
            (Modifiers::CONTROL, "⌃"),
            (Modifiers::ALT, "⌥"),
            (Modifiers::SHIFT, "⇧"),
            (Modifiers::SUPER, "⌘"),
        ] {
            if m.contains(flag) {
                out.push_str(sym);
            }
        }
        out + &key
    } else {
        let mut parts: Vec<&str> = Vec::new();
        for (flag, word) in [
            (Modifiers::CONTROL, "Ctrl"),
            (Modifiers::ALT, "Alt"),
            (Modifiers::SHIFT, "Shift"),
            (Modifiers::SUPER, "Win"),
        ] {
            if m.contains(flag) {
                parts.push(word);
            }
        }
        parts.push(&key);
        parts.join("+")
    }
}

fn is_f_key(c: Code) -> bool {
    use Code::*;
    [
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24,
    ]
    .contains(&c)
}

/// The virtual-key code of a letter or digit (Windows VK = ASCII).
fn letter_or_digit(c: Code) -> Option<u32> {
    let name = format!("{c:?}");
    let ch = name
        .strip_prefix("Key")
        .or_else(|| name.strip_prefix("Digit"))
        .filter(|r| r.len() == 1)?
        .chars()
        .next()?;
    ch.is_ascii_alphanumeric().then_some(u32::from(ch))
}

fn is_numpad(c: Code) -> bool {
    format!("{c:?}").starts_with("Numpad")
}

/// The hotkey rule (K-R3 rule 1, tightened by F07 P2-1). Allowed:
/// (a) F1–F24 with Shift plus ⌘, Ctrl or Alt — a single-modifier F-key is
/// often owned by the OS or assistive tech (⌘F5 VoiceOver, ⌃F2 menu bar,
/// Ctrl+F4 close tab, Alt+F11 VBA); or (b) a letter or digit with Alt,
/// Shift and ⌘ (macOS; ⌃⌥ without ⌘ is VoiceOver) or Ctrl (elsewhere).
/// Everything else, and the system's own keys, are refused. `layout` is
/// the Windows "does it type a character" check, used only when a key is
/// recorded.
fn rule(sc: &Shortcut, layout: bool) -> Result<(), Refusal> {
    let key = display(sc);
    if reserved(sc) {
        return Err(refusal(
            "system",
            format!("{key} is kept by the system. Try another key."),
        ));
    }
    if is_numpad(sc.key) {
        return Err(refusal(
            "common",
            format!("{key} is on the number pad. Use the number keys above the letters, not the number pad."),
        ));
    }
    let m = sc.mods;
    let cmd = m.contains(Modifiers::SUPER);
    let ctrl = m.contains(Modifiers::CONTROL);
    let alt = m.contains(Modifiers::ALT);
    let shift = m.contains(Modifiers::SHIFT);
    let ok = if is_f_key(sc.key) {
        shift && (cmd || ctrl || alt)
    } else if let Some(vk) = letter_or_digit(sc.key) {
        let main = if cfg!(target_os = "macos") { cmd } else { ctrl };
        if main && alt && shift {
            if layout && types_char(vk) {
                return Err(refusal(
                    "types",
                    format!("{key} types a character on your keyboard. Try another key."),
                ));
            }
            !app_standard(sc)
        } else if alt && !cmd && !ctrl {
            // Alt / Option (+ Shift) with a letter or digit types a
            // character (macOS always, many Windows layouts): say so.
            return Err(refusal(
                "types",
                format!("{key} types a character on your keyboard. Try another key."),
            ));
        } else {
            false
        }
    } else {
        false
    };
    if ok {
        Ok(())
    } else {
        Err(refusal(
            "common",
            format!(
                "{key} is used by other apps (Copy, Paste…). Try a key like {}.",
                examples()
            ),
        ))
    }
}

/// Keys that pass the shape of the rule but that apps rely on: ⌥⇧⌘V
/// (Paste and Match Style in Notes, Mail, Pages, TextEdit).
fn app_standard(sc: &Shortcut) -> bool {
    cfg!(target_os = "macos") && sc.mods == Modifiers::SUPER | Modifiers::ALT | Modifiers::SHIFT && sc.key == Code::KeyV
}

/// Check a key against the rule without the layout check (stored keys,
/// `validate()`).
pub(crate) fn check_stored(accel: &str) -> Result<Shortcut, Refusal> {
    let sc = parse(accel).map_err(|t| refusal("format", t))?;
    rule(&sc, false)?;
    Ok(sc)
}

/// Check a newly recorded key (Record, `hotkey_check`, `hotkey_set`): the
/// rule, plus on Windows whether it types a character on this layout.
#[cfg(test)]
pub(crate) fn check_new(accel: &str) -> Result<Shortcut, String> {
    check_recorded(accel).map_err(|r| r.text)
}

fn check_recorded(accel: &str) -> Result<Shortcut, Refusal> {
    let sc = parse(accel).map_err(|t| refusal("format", t))?;
    rule(&sc, true)?;
    Ok(sc)
}

/// `hotkey_check {action, accelerator}`: `None` when the key can be used
/// for `action` with the current keys `hk`.
pub(crate) fn check_for(hk: &Hotkeys, action: &str, accel: &str) -> Option<Refusal> {
    let sc = match check_recorded(accel) {
        Ok(sc) => sc,
        Err(r) => return Some(r),
    };
    used_by(hk, action, accel).map(|other| {
        let name = label(other);
        refusal(
            "used",
            format!(
                "{} is already used by {name}. Press another key, or clear it from {name} first.",
                display(&sc)
            ),
        )
    })
}

/// What the load-time check did to the stored keys (E2, K-R3 UX 2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sanitized {
    /// (action, old key) refused by the rule now: `hk.migrated`.
    pub migrated: Vec<(&'static str, String)>,
    /// (dropped action, keeping action, key): `hk.dup`.
    pub duplicates: Vec<(&'static str, &'static str, String)>,
}

/// Clear stored keys the rule refuses, and for a key used twice keep it on
/// the first action in the fixed order (K-R2 item 2, K-R3 rule 4).
pub(crate) fn sanitize(hk: &mut Hotkeys) -> Sanitized {
    let mut out = Sanitized::default();
    let mut seen: Vec<(&'static str, u32)> = Vec::new();
    for action in HOTKEY_ACTIONS {
        let key = hk.get(action).unwrap_or("").trim().to_string();
        if key.is_empty() {
            continue;
        }
        match check_stored(&key) {
            Err(_) => {
                hk.set(action, "");
                out.migrated.push((action, key));
            }
            Ok(sc) => match seen.iter().find(|(_, id)| *id == sc.id()) {
                Some((keeper, _)) => {
                    hk.set(action, "");
                    out.duplicates.push((action, keeper, key));
                }
                None => seen.push((action, sc.id())),
            },
        }
    }
    out
}

/// `validate()` for hotkeys (E2): every key follows the rule and no two
/// actions share one. The error names the action.
pub(crate) fn validate(hk: &Hotkeys) -> Result<(), (String, String)> {
    let mut seen: Vec<(&'static str, u32)> = Vec::new();
    for (action, key) in hk.pairs() {
        if key.trim().is_empty() {
            continue;
        }
        let sc = check_stored(key).map_err(|r| (action.to_string(), r.text))?;
        if let Some((other, _)) = seen.iter().find(|(_, id)| *id == sc.id()) {
            return Err((
                action.to_string(),
                format!(
                    "{} is already used by {}. One key can run only one action.",
                    display(&sc),
                    label(other)
                ),
            ));
        }
        seen.push((action, sc.id()));
    }
    Ok(())
}

/// The 12-action set after "Use these" (E7): every alternative key passes
/// the rule (with the layout check) and the whole set is unique. The error
/// names the key and the action that blocks it; nothing is applied then.
pub(crate) fn alternatives_set(current: &Hotkeys) -> Result<Hotkeys, String> {
    let mut next = current.clone();
    for (action, key) in ALTERNATIVES {
        check_recorded(key).map_err(|r| r.text)?;
        next.set(action, key);
    }
    for (action, key) in ALTERNATIVES {
        if let Some(other) = used_by(&next, action, key) {
            let shown = shown(key);
            return Err(format!(
                "{shown} is already used by {}, so no key was changed. Clear it from {} first.",
                label(other),
                label(other)
            ));
        }
    }
    validate(&next).map_err(|(a, m)| format!("{}: {m}", label(&a)))?;
    Ok(next)
}

/// Windows (K-R3 rule 1): does Ctrl+Alt+Shift with this key type a
/// character on the current keyboard layout? One `ToUnicodeEx` call.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn types_char(vk: u32) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetKeyboardLayout(thread: u32) -> isize;
        fn MapVirtualKeyExW(code: u32, map_type: u32, hkl: isize) -> u32;
        fn ToUnicodeEx(vk: u32, scan: u32, state: *const u8, buf: *mut u16, len: i32, flags: u32, hkl: isize) -> i32;
    }
    // VK_SHIFT, VK_CONTROL, VK_MENU and their left-hand keys held down.
    let mut state = [0u8; 256];
    for k in [0x10usize, 0x11, 0x12, 0xA0, 0xA2, 0xA4] {
        state[k] = 0x80;
    }
    let mut buf = [0u16; 8];
    // SAFETY: plain Win32 calls with buffers that live for the call; flag 4
    // leaves the keyboard state (dead keys) untouched.
    let n = unsafe {
        let hkl = GetKeyboardLayout(0);
        let scan = MapVirtualKeyExW(vk, 0, hkl);
        ToUnicodeEx(vk, scan, state.as_ptr(), buf.as_mut_ptr(), buf.len() as i32, 4, hkl)
    };
    // A dead key (n < 0) also types; control characters (Ctrl+letter) do not count.
    n < 0 || buf[..n.clamp(0, 8) as usize].iter().any(|&c| c >= 0x20)
}

/// Only Windows has AltGr: elsewhere ⌘/Ctrl+Alt+Shift types nothing.
#[cfg(not(target_os = "windows"))]
fn types_char(_vk: u32) -> bool {
    false
}

/// Keys the OS keeps: ⌘Q/W/H/M/Tab/Space, ⌘⇧3/4/5, ⌥⇧⌘Q (log out at
/// once), ⌃⌥ with a letter or digit and no ⌘ (VoiceOver's VO keys) on
/// macOS; Ctrl+arrows, Alt+Tab, Alt+F4, and any Windows-key combination.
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
        if only(Modifiers::SUPER | Modifiers::ALT | Modifiers::SHIFT) && sc.key == Code::KeyQ {
            return true;
        }
        if m.contains(Modifiers::CONTROL | Modifiers::ALT)
            && !m.contains(Modifiers::SUPER)
            && letter_or_digit(sc.key).is_some()
        {
            return true;
        }
    } else if m.contains(Modifiers::SUPER) {
        return true;
    }
    (only(Modifiers::CONTROL) && arrows.contains(&sc.key))
        || (only(Modifiers::ALT) && [Code::Tab, Code::F4].contains(&sc.key))
}

/// The other action that already has this key, if any. Two actions can never
/// share a key: only one of them would ever run.
pub(crate) fn used_by(hk: &Hotkeys, action: &str, accel: &str) -> Option<&'static str> {
    let id = parse(accel).ok()?.id();
    hk.pairs()
        .into_iter()
        .filter(|(a, k)| *a != action && !k.is_empty())
        .find(|(_, k)| parse(k).map(|s| s.id()).ok() == Some(id))
        .map(|(a, _)| a)
}

/// The name the Hotkeys list shows for an action.
pub(crate) fn label(action: &str) -> &str {
    match action {
        "capture" => "Capture",
        "region" => "Region",
        "resultMenu" => "Result menu",
        "showHideBar" => "Show or hide bar",
        "pass" => "Pass",
        "fail" => "Fail",
        "blocked" => "Blocked",
        "skip" => "Skip",
        "next" => "Next",
        "previous" => "Previous",
        "undo" => "Undo",
        "focusBar" => "Focus bar",
        other => other,
    }
}

/// `hotkeyStates`: `ok`, `conflict` or `none` (K: no `duplicate:` state).
pub(crate) fn states(hk: &Hotkeys, conflicts: &BTreeSet<String>) -> BTreeMap<&'static str, String> {
    hk.pairs()
        .into_iter()
        .map(|(a, k)| {
            let s = if k.is_empty() {
                "none"
            } else if conflicts.contains(a) || parse(k).is_err() {
                "conflict"
            } else {
                "ok"
            };
            (a, s.to_string())
        })
        .collect()
}

/// The action a pressed shortcut belongs to.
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
    AppRegistrar(app).register(accel)
}

/// Release one key, unless another action still uses it.
pub(crate) fn release(app: &AppHandle, hk: &Hotkeys, accel: &str) {
    release_with(&mut AppRegistrar(app), hk, accel);
}

/// Global key registration, behind a seam so all-or-nothing changes can be
/// tested without the OS (E7-1).
pub(crate) trait Registrar {
    fn is_ours(&self, accel: &str) -> bool;
    /// `false` when another app has the key.
    fn register(&mut self, accel: &str) -> bool;
    fn unregister(&mut self, accel: &str);
}

/// The real registrar: the global-shortcut plugin.
pub(crate) struct AppRegistrar<'a>(pub &'a AppHandle);

impl Registrar for AppRegistrar<'_> {
    fn is_ours(&self, accel: &str) -> bool {
        parse(accel).is_ok_and(|sc| self.0.global_shortcut().is_registered(sc))
    }

    fn register(&mut self, accel: &str) -> bool {
        let Ok(sc) = parse(accel) else { return false };
        let gs = self.0.global_shortcut();
        gs.is_registered(sc) || gs.register(sc).is_ok()
    }

    fn unregister(&mut self, accel: &str) {
        if let Ok(sc) = parse(accel) {
            let _ = self.0.global_shortcut().unregister(sc);
        }
    }
}

fn uses(hk: &Hotkeys, accel: &str) -> bool {
    let Ok(sc) = parse(accel) else { return false };
    hk.pairs()
        .iter()
        .any(|(_, k)| parse(k).is_ok_and(|p| p.id() == sc.id()))
}

/// Release one key through `reg`, unless an action in `hk` still uses it.
pub(crate) fn release_with(reg: &mut dyn Registrar, hk: &Hotkeys, accel: &str) {
    if !uses(hk, accel) && reg.is_ours(accel) {
        reg.unregister(accel);
    }
}

/// "Use alternative keys" (E7): all four or none. Every new key is
/// registered first; if one fails, the keys added so far are released, the
/// old keys stay and nothing is saved. Then `save` runs once; only after it
/// succeeds are the old keys released.
pub(crate) fn apply_alternatives(
    current: &Hotkeys,
    reg: &mut dyn Registrar,
    save: impl FnOnce(&Hotkeys) -> Result<(), String>,
) -> Result<Hotkeys, String> {
    let next = alternatives_set(current)?;
    let mut added: Vec<&str> = Vec::new();
    let rollback = |reg: &mut dyn Registrar, added: &[&str]| {
        for k in added {
            release_with(reg, current, k);
        }
    };
    for (_, key) in ALTERNATIVES {
        if reg.is_ours(key) {
            continue;
        }
        if !reg.register(key) {
            rollback(reg, &added);
            return Err(format!("{} is used by another app, so no key was changed.", shown(key)));
        }
        added.push(key);
    }
    if let Err(e) = save(&next) {
        rollback(reg, &added);
        return Err(e);
    }
    for (action, _) in ALTERNATIVES {
        if let Some(old) = current.get(action).filter(|k| !k.is_empty()) {
            release_with(reg, &next, old);
        }
    }
    Ok(next)
}

/// How a stored accelerator is shown to the tester.
pub(crate) fn shown(accel: &str) -> String {
    parse(accel).map_or_else(|_| accel.to_string(), |sc| display(&sc))
}

/// `hotkey_set` registration (F07-2): register the new key. If another app
/// has it, nothing changes — the old key stays registered (and keeps its
/// state) — and the error says so. `old_works`: the old key is registered.
pub(crate) fn register_new(reg: &mut dyn Registrar, accel: &str, old: &str, old_works: bool) -> Result<(), String> {
    if reg.is_ours(accel) || reg.register(accel) {
        return Ok(());
    }
    let new = shown(accel);
    Err(if old.is_empty() {
        format!("{new} is used by another app. No key was set.")
    } else if old_works {
        format!("{new} is used by another app. Your key {} still works.", shown(old))
    } else {
        format!("{new} is used by another app, so the key was not changed.")
    })
}

/// Register every assigned key through `reg`; returns the actions that
/// failed (start-up, resume after Record, Try again).
pub(crate) fn register_all_with(reg: &mut dyn Registrar, hk: &Hotkeys) -> BTreeSet<String> {
    hk.pairs()
        .into_iter()
        .filter(|(_, k)| !k.is_empty())
        .filter(|(_, k)| !(reg.is_ours(k) || reg.register(k)))
        .map(|(a, _)| a.to_string())
        .collect()
}

/// Register every assigned key; returns the actions that failed.
pub(crate) fn register_all(app: &AppHandle, hk: &Hotkeys) -> BTreeSet<String> {
    register_all_with(&mut AppRegistrar(app), hk)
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

    /// Give focus back: Windows to the remembered window; macOS resigns the
    /// bar panel's key status (or hides the app so the previous app becomes
    /// active), then shows the bar again without focus (crate::bar_window).
    pub(crate) fn release(app: &tauri::AppHandle, previous: Option<isize>) {
        crate::bar_window::release_focus(app, previous);
    }

    #[cfg(target_os = "windows")]
    #[allow(unsafe_code)]
    mod imp {
        #[link(name = "user32")]
        extern "system" {
            fn GetForegroundWindow() -> isize;
        }

        pub fn foreground() -> Option<isize> {
            // SAFETY: no arguments; returns a window handle or 0.
            let h = unsafe { GetForegroundWindow() };
            (h != 0).then_some(h)
        }
    }

    #[cfg(not(target_os = "windows"))]
    mod imp {
        pub(super) fn foreground() -> Option<isize> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_by_names_the_other_action_whatever_the_spelling() {
        let hk = Hotkeys::default();
        assert_eq!(used_by(&hk, "pass", "shift+CmdOrCtrl+f8"), Some("capture"));
        assert_eq!(
            used_by(&hk, "capture", "CommandOrControl+Shift+F8"),
            None,
            "its own key"
        );
        assert_eq!(used_by(&hk, "pass", "CommandOrControl+Alt+P"), None);
        assert_eq!(label("resultMenu"), "Result menu");
    }

    #[test]
    fn conflict_state_and_lookup() {
        let mut hk = Hotkeys::default();
        let conflicts: BTreeSet<String> = ["region".to_string()].into();
        let st = states(&hk, &conflicts);
        assert_eq!(st["region"], "conflict");
        assert_eq!(st["capture"], "ok");
        assert_eq!(st["fail"], "none");
        let sc = parse("CommandOrControl+Shift+F10").unwrap();
        assert_eq!(action_for(&hk, &sc), Some("resultMenu"));
        assert_eq!(action_for(&hk, &parse("Alt+F1").unwrap()), None);
        // No "duplicate:" state any more (E2).
        hk.pass = hk.capture.clone();
        assert!(!states(&hk, &BTreeSet::new())
            .values()
            .any(|v| v.starts_with("duplicate")));
    }

    /// U4-1 ★: ⌘C, ⌥E, Ctrl+Alt+Q and Ctrl+Shift+P are refused; ⌘⇧F8 and
    /// ⌘⌥⇧P are allowed (2de3510 allowed Alt+P and ⌘C).
    #[test]
    fn the_k_r3_hotkey_rule_u4_1() {
        // ⌥E / ⌥⇧P type a character (é, ∏ on a Mac): the tester sees why.
        for typing in ["Alt+E", "Alt+P", "Alt+Shift+P", "Alt+Digit7"] {
            let r = check_stored(typing).unwrap_err();
            assert_eq!(r.code, "types", "{typing}");
            assert!(
                r.text.ends_with("types a character on your keyboard. Try another key."),
                "{}",
                r.text
            );
        }
        for bad in [
            "CommandOrControl+C",
            "Control+Shift+P",
            "CommandOrControl+Shift+P",
            "Shift+F8",
            "F8",
            "CommandOrControl+Alt+Shift+Space",
            "CommandOrControl+Alt+Shift+ArrowUp",
            "CommandOrControl+Alt+Shift+Comma",
            "CommandOrControl+Comma",
        ] {
            let r = check_stored(bad).unwrap_err();
            assert_eq!(r.code, "common", "{bad}");
            assert!(
                r.text.contains("is used by other apps (Copy, Paste…). Try a key like "),
                "{}",
                r.text
            );
        }
        for good in [
            "CommandOrControl+Shift+F8",
            "Alt+Shift+F12",
            "Control+Shift+F2",
            "CommandOrControl+Alt+Shift+P",
            "CommandOrControl+Alt+Shift+Digit7",
            "CommandOrControl+Shift+F24",
        ] {
            assert!(check_new(good).is_ok(), "{good}");
        }
        assert_eq!(check_stored("Alt+F4").unwrap_err().code, "system");
        assert!(check_stored("Alt+F4")
            .unwrap_err()
            .text
            .ends_with("is kept by the system. Try another key."));
        assert_eq!(check_stored("nonsense+key").unwrap_err().code, "format");
        if cfg!(target_os = "macos") {
            // Apple order ⌃⌥⇧⌘ (owner decision F07-21).
            assert_eq!(display(&parse("CommandOrControl+Alt+Shift+P").unwrap()), "⌥⇧⌘P");
            assert_eq!(display(&parse("Control+Alt+Shift+Super+P").unwrap()), "⌃⌥⇧⌘P");
            assert!(check_stored("Control+Alt+Q").is_err());
        } else {
            assert_eq!(check_stored("Control+Alt+Q").unwrap_err().code, "common");
            assert_eq!(check_stored("Super+F8").unwrap_err().code, "system");
            assert_eq!(display(&parse("Control+Alt+Shift+Digit7").unwrap()), "Ctrl+Alt+Shift+7");
        }
    }

    /// F07 P2-1 ★: keys the OS or assistive tech owns, which the K-R3 rule
    /// accepted: a single-modifier F-key (⌘F5 VoiceOver, ⌥⌘F5, ⌃F2 menu bar,
    /// Ctrl+F4 close tab, Ctrl+F5 reload, Alt+F11 VBA), ⌃⌥⇧ + letter
    /// (VoiceOver VO+Shift), ⌥⇧⌘Q (log out) and ⌥⇧⌘V (Paste and Match Style).
    #[test]
    fn os_and_assistive_tech_keys_are_refused_p2_1() {
        for bad in [
            "CommandOrControl+F5",
            "CommandOrControl+Alt+F5",
            "Control+F2",
            "Control+F4",
            "Control+F5",
            "Control+F6",
            "Alt+F8",
            "Alt+F11",
            "Alt+F12",
            "CommandOrControl+F8",
            "Alt+F2",
        ] {
            let r = check_stored(bad).unwrap_err();
            assert_eq!(r.code, "common", "{bad}");
        }
        if cfg!(target_os = "macos") {
            for system in [
                "Control+Alt+Shift+M",
                "Control+Alt+Shift+K",
                "Control+Alt+K",
                "Super+Alt+Shift+Q",
            ] {
                assert_eq!(check_stored(system).unwrap_err().code, "system", "{system}");
            }
            assert_eq!(check_stored("Super+Alt+Shift+V").unwrap_err().code, "common");
            assert!(check_stored("Control+Super+Alt+Shift+K").is_ok(), "⌃⌥⇧⌘K has ⌘");
            let r = check_stored("Control+Alt+Shift+P").unwrap_err();
            assert_eq!(r.text, "⌃⌥⇧P is kept by the system. Try another key.");
            let r = check_stored("CommandOrControl+C").unwrap_err();
            assert!(r.text.ends_with("Try a key like ⇧⌘F2 or ⌥⇧⌘K."), "{}", r.text);
        } else {
            assert!(check_stored("Control+Alt+Shift+K").is_ok());
            let r = check_stored("Control+C").unwrap_err();
            assert!(
                r.text.ends_with("Try a key like Ctrl+Shift+F2 or Ctrl+Alt+Shift+K."),
                "{}",
                r.text
            );
        }
        // A stored key the new rule refuses is cleared with the
        // "can't be used any more" notice (K-R3 UX 2).
        let mut hk = Hotkeys {
            pass: "Alt+F2".into(),
            ..Hotkeys::default()
        };
        let out = sanitize(&mut hk);
        assert_eq!(out.migrated, vec![("pass", "Alt+F2".to_string())]);
        assert!(hk.pass.is_empty());
    }

    /// F07 P2-4: a number-pad digit is refused with a reason that makes
    /// sense ("…with a letter or number" read as a contradiction).
    #[test]
    fn numpad_digits_say_use_the_top_row_p2_4() {
        let r = check_stored("CommandOrControl+Alt+Shift+Numpad8").unwrap_err();
        assert_eq!(r.code, "common");
        assert!(
            r.text
                .ends_with("is on the number pad. Use the number keys above the letters, not the number pad."),
            "{}",
            r.text
        );
    }

    #[test]
    fn hotkey_check_names_the_action_that_has_the_key() {
        let hk = Hotkeys::default();
        let r = check_for(&hk, "pass", "CommandOrControl+Shift+F8").unwrap();
        assert_eq!(r.code, "used");
        assert!(r
            .text
            .ends_with("is already used by Capture. Press another key, or clear it from Capture first."));
        assert_eq!(
            check_for(&hk, "capture", "CommandOrControl+Shift+F8"),
            None,
            "its own key"
        );
        assert_eq!(check_for(&hk, "pass", "CommandOrControl+Alt+Shift+P"), None);
        assert_eq!(check_for(&hk, "pass", "Alt+P").unwrap().code, "types");
        assert_eq!(check_for(&hk, "pass", "Control+Shift+P").unwrap().code, "common");
    }

    /// E2 ★ and K-R3 UX 2: stored keys that break the rule are cleared with
    /// a migration note; a key used twice stays on the first action in the
    /// fixed order. 2de3510 kept both.
    #[test]
    fn sanitize_migrates_and_keeps_the_first_of_a_duplicate() {
        let mut hk = Hotkeys {
            pass: "CommandOrControl+Shift+F8".into(),
            fail: "Alt+P".into(),
            skip: "CommandOrControl+Alt+Shift+K".into(),
            next: "CommandOrControl+Alt+Shift+K".into(),
            ..Hotkeys::default()
        };
        let out = sanitize(&mut hk);
        assert_eq!(out.migrated, vec![("fail", "Alt+P".to_string())]);
        assert_eq!(
            out.duplicates,
            vec![
                ("pass", "capture", "CommandOrControl+Shift+F8".to_string()),
                ("next", "skip", "CommandOrControl+Alt+Shift+K".to_string()),
            ]
        );
        assert_eq!(hk.capture, "CommandOrControl+Shift+F8");
        assert!(hk.pass.is_empty() && hk.fail.is_empty() && hk.next.is_empty());
        assert_eq!(hk.skip, "CommandOrControl+Alt+Shift+K");
        assert!(validate(&hk).is_ok());
        hk.undo = hk.skip.clone();
        assert_eq!(validate(&hk).unwrap_err().0, "undo");
    }

    /// E7-1 ★: Pass already has one of the alternative keys: "Use these"
    /// changes nothing and the error names it (2de3510 applied the first
    /// keys and then stopped half-way).
    #[test]
    fn alternatives_are_all_or_nothing_e7_1() {
        let current = Hotkeys {
            pass: "CommandOrControl+Alt+Shift+Digit9".into(),
            ..Hotkeys::default()
        };
        let e = alternatives_set(&current).unwrap_err();
        assert!(e.contains("already used by Pass"), "{e}");
        let next = alternatives_set(&Hotkeys::default()).unwrap();
        assert_eq!(next.capture, "CommandOrControl+Alt+Shift+Digit8");
        assert_eq!(next.result_menu, "CommandOrControl+Alt+Shift+Digit0");
    }

    #[test]
    fn defaults_and_alternatives_follow_the_rule() {
        assert!(validate(&Hotkeys::default()).is_ok());
        for (a, k) in ALTERNATIVES {
            assert!(HOTKEY_ACTIONS.contains(&a));
            assert!(check_new(k).is_ok(), "{k}");
        }
        let digits: Vec<&str> = ALTERNATIVES.iter().map(|(_, k)| &k[k.len() - 1..]).collect();
        assert_eq!(digits, ["7", "8", "9", "0"]);
    }

    /// A fake OS: keys in `taken` belong to another app.
    #[derive(Default)]
    struct FakeReg {
        ours: BTreeSet<String>,
        taken: BTreeSet<String>,
    }

    impl Registrar for FakeReg {
        fn is_ours(&self, accel: &str) -> bool {
            self.ours.contains(accel)
        }
        fn register(&mut self, accel: &str) -> bool {
            if self.taken.contains(accel) {
                return false;
            }
            self.ours.insert(accel.to_string());
            true
        }
        fn unregister(&mut self, accel: &str) {
            self.ours.remove(accel);
        }
    }

    /// E7-1 ★: a registration that fails partway rolls back: the new keys
    /// are released, the old keys stay registered, nothing is saved. On
    /// success the file is saved once and the old keys are released.
    #[test]
    fn alternatives_roll_back_when_a_key_fails_partway_e7_1() {
        let current = Hotkeys::default();
        let mut reg = FakeReg::default();
        for (_, k) in current.pairs() {
            if !k.is_empty() {
                reg.ours.insert(k.to_string());
            }
        }
        let before = reg.ours.clone();
        // The third alternative (Digit9) belongs to another app.
        reg.taken.insert(ALTERNATIVES[2].1.to_string());
        let mut saves = 0;
        let e = apply_alternatives(&current, &mut reg, |_| {
            saves += 1;
            Ok(())
        })
        .unwrap_err();
        assert!(e.ends_with("is used by another app, so no key was changed."), "{e}");
        assert_eq!(saves, 0, "nothing saved");
        assert_eq!(reg.ours, before, "new keys released, old keys kept");

        // A failed save rolls back the same way.
        reg.taken.clear();
        let e = apply_alternatives(&current, &mut reg, |_| Err("disk full".into())).unwrap_err();
        assert_eq!(e, "disk full");
        assert_eq!(reg.ours, before);

        let mut saves = 0;
        let next = apply_alternatives(&current, &mut reg, |_| {
            saves += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(saves, 1, "saved once");
        for (action, key) in ALTERNATIVES {
            assert_eq!(next.get(action), Some(key));
            assert!(reg.ours.contains(key));
            let old = current.get(action).unwrap();
            assert!(old.is_empty() || !reg.ours.contains(old), "old {action} key released");
        }
    }

    /// F07-2 ★: a recorded key another app holds is an error that names the
    /// old key; nothing is registered, and the old key stays ours (the row
    /// keeps "OK", no Home banner). Before, the old working key was marked
    /// "Used by another app".
    #[test]
    fn a_taken_new_key_is_an_error_and_the_old_key_stays_f07_2() {
        let mut reg = FakeReg::default();
        let old = "CommandOrControl+Shift+F9";
        reg.ours.insert(old.into());
        reg.taken.insert("CommandOrControl+Shift+F12".into());
        let e = register_new(&mut reg, "CommandOrControl+Shift+F12", old, true).unwrap_err();
        assert_eq!(
            e,
            format!(
                "{} is used by another app. Your key {} still works.",
                shown("CommandOrControl+Shift+F12"),
                shown(old)
            )
        );
        assert!(reg.ours.contains(old) && reg.ours.len() == 1);
        let e = register_new(&mut reg, "CommandOrControl+Shift+F12", "", false).unwrap_err();
        assert!(e.ends_with("is used by another app. No key was set."), "{e}");
        let e = register_new(&mut reg, "CommandOrControl+Shift+F12", old, false).unwrap_err();
        assert!(
            e.ends_with("is used by another app, so the key was not changed."),
            "{e}"
        );
        assert!(register_new(&mut reg, "CommandOrControl+Shift+F11", old, true).is_ok());
        assert!(reg.ours.contains("CommandOrControl+Shift+F11"));
    }

    /// F07-9: Try again registers the keys again; a key the other app has
    /// given back is no longer a conflict.
    #[test]
    fn retry_clears_a_conflict_once_the_other_app_lets_go_f07_9() {
        let hk = Hotkeys::default();
        let mut reg = FakeReg::default();
        reg.taken.insert(hk.region.clone());
        let failed = register_all_with(&mut reg, &hk);
        assert_eq!(failed, BTreeSet::from(["region".to_string()]));
        reg.taken.clear();
        assert!(register_all_with(&mut reg, &hk).is_empty());
        assert!(reg.ours.contains(&hk.region));
    }
}
