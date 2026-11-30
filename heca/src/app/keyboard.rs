//! App-level keyboard normalization helpers.
//!
//! These functions keep event-to-keybinding and event-to-terminal translation
//! logic out of `main.rs`.

use crate::keymap::KeyCombo;
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

/// Build a normalized key combo from the current key event and modifiers.
pub(crate) fn build_event_combo(
    logical_key: &Key,
    physical_key: &PhysicalKey,
    key_text: &str,
    modifiers: ModifiersState,
) -> KeyCombo {
    KeyCombo {
        key: normalize_key_text(
            logical_key,
            key_text,
            modifiers.shift_key(),
            modifiers.control_key() || modifiers.alt_key(),
            physical_key,
        ),
        ctrl: modifiers.control_key(),
        shift: modifiers.shift_key(),
        alt: modifiers.alt_key(),
        super_: modifiers.super_key(),
    }
}

/// Check if the current event matches the configured prefix combo.
pub(crate) fn is_prefix_match(
    event_combo: &KeyCombo,
    prefix_combo: &KeyCombo,
    logical_key: &Key,
    key_text: &str,
) -> bool {
    event_combo_matches(event_combo, prefix_combo)
        || (prefix_combo.ctrl
            && prefix_combo.key.len() == 1
            && prefix_combo
                .key
                .chars()
                .next()
                .expect("single-char prefix key")
                .is_ascii_lowercase()
            && {
                let expected_ctrl = (prefix_combo.key.as_bytes()[0] - b'a' + 1) as char;
                key_text == String::from(expected_ctrl)
                    || matches!(logical_key, Key::Character(c) if c.starts_with(expected_ctrl))
            })
}

/// Check if a key event's combo matches a configured KeyCombo.
/// Case-insensitive for alphabetic keys; exact otherwise.
pub(crate) fn event_combo_matches(event: &KeyCombo, configured: &KeyCombo) -> bool {
    if event.ctrl != configured.ctrl
        || event.shift != configured.shift
        || event.alt != configured.alt
        || event.super_ != configured.super_
    {
        return false;
    }

    if event.key.len() == 1 && configured.key.len() == 1 {
        let e = event.key.chars().next().expect("single-char event key");
        let c = configured
            .key
            .chars()
            .next()
            .expect("single-char configured key");
        e.eq_ignore_ascii_case(&c)
    } else {
        event.key.eq_ignore_ascii_case(&configured.key)
    }
}

/// Normalize a winit key event into a config-compatible key string.
/// **What key this physically is**, whatever a modifier did to the character it produced.
///
/// One table, because there were two: this one for punctuation and digits (so `Ctrl+[` matched a
/// config `[`) and a letters-only copy inside [`typed_candidate_char`] (so a picker's letter could
/// be typed while Ctrl was held). Two halves of one question, and only the half each caller
/// happened to need — which is why `Alt+l` matched nothing: the letters were in the copy that
/// keybindings do not read.
///
/// The codes are physical positions, so this answers for a US layout. That is why it is used only
/// when the character is unusable (see [`character_is_unusable`]) rather than in preference to it —
/// a layout that types `q` where US types `a` keeps its own answer whenever it produced one.
fn key_at_physical(physical_key: &PhysicalKey) -> Option<String> {
    let PhysicalKey::Code(code) = physical_key else {
        return None;
    };
    let named = format!("{code:?}");
    if let Some(letter) = named.strip_prefix("Key") {
        return Some(letter.to_ascii_lowercase());
    }
    if let Some(digit) = named.strip_prefix("Digit") {
        return Some(digit.to_string());
    }
    let punctuation = match code {
        winit::keyboard::KeyCode::BracketLeft => "[",
        winit::keyboard::KeyCode::BracketRight => "]",
        winit::keyboard::KeyCode::Semicolon => ";",
        winit::keyboard::KeyCode::Quote => "'",
        winit::keyboard::KeyCode::Comma => ",",
        winit::keyboard::KeyCode::Period => ".",
        winit::keyboard::KeyCode::Slash => "/",
        winit::keyboard::KeyCode::Backslash => "\\",
        winit::keyboard::KeyCode::Minus => "-",
        winit::keyboard::KeyCode::Equal => "=",
        winit::keyboard::KeyCode::Backquote => "`",
        _ => return None,
    };
    Some(punctuation.to_string())
}

/// **Did a modifier leave anything a keybinding could name?**
///
/// A held modifier can rewrite the character the OS reports, and the two ways it does are not the
/// same: `Ctrl+l` empties the text or yields a control character, while macOS's Option turns `l`
/// into `¬`. Both mean the same thing here — *this character is not the key the user pressed* — so
/// the physical position is asked instead.
///
/// Asked as "is what we got unusable" rather than "is Alt held", because on a layout where Alt does
/// **not** rewrite anything, the character it produced is the right answer and the physical position
/// would be a US-layout guess. So the fallback is a repair, never a preference.
fn character_is_unusable(logical_key: &Key, key_text: &str) -> bool {
    let produced = match logical_key {
        Key::Character(c) => c.chars().next(),
        _ => key_text.chars().next(),
    };
    match produced {
        None => true,
        Some(c) => !c.is_ascii_graphic(),
    }
}

/// Named keys become their canonical name (Enter, Tab, ArrowLeft, etc.).
/// Character keys are lowercased so 'Q' from Shift+q matches config 'q'.
/// When `shift` is true, shifted symbols are mapped back to their unshifted
/// base key so that config "Shift+=" matches the event from Shift+Equal.
pub(crate) fn normalize_key_text(
    logical_key: &Key,
    key_text: &str,
    shift: bool,
    // **Whether a modifier that rewrites characters is held** — Ctrl, or Option on macOS. Not "is
    // Ctrl down": it was, and Alt got none of the repair below, so `Alt+l` matched nothing at all.
    rewriting_modifier: bool,
    physical_key: &PhysicalKey,
) -> String {
    // A modifier rewrote the character, so ask the keyboard which key it actually was.
    if rewriting_modifier
        && !matches!(logical_key, Key::Named(_))
        && character_is_unusable(logical_key, key_text)
        && let Some(key) = key_at_physical(physical_key)
    {
        return key;
    }

    let mut key = match logical_key {
        Key::Named(NamedKey::Escape) if rewriting_modifier => {
            if let PhysicalKey::Code(code) = physical_key {
                let mapped = match code {
                    winit::keyboard::KeyCode::BracketLeft => "[",
                    winit::keyboard::KeyCode::BracketRight => "]",
                    _ => "",
                };
                if !mapped.is_empty() {
                    return mapped.to_string();
                }
            }
            return "Escape".to_string();
        }
        Key::Named(n) => return format!("{:?}", n),
        Key::Character(c) => c.to_lowercase().to_string(),
        _ if !key_text.is_empty() => key_text.to_lowercase(),
        _ => return String::new(),
    };

    if shift {
        key = match key.as_str() {
            "+" => "=".to_string(),
            "_" => "-".to_string(),
            "{" => "[".to_string(),
            "}" => "]".to_string(),
            "|" => "\\".to_string(),
            ":" => ";".to_string(),
            "\"" => "'".to_string(),
            "<" => ",".to_string(),
            ">" => ".".to_string(),
            "?" => "/".to_string(),
            "!" => "1".to_string(),
            "@" => "2".to_string(),
            "#" => "3".to_string(),
            "$" => "4".to_string(),
            "%" => "5".to_string(),
            "^" => "6".to_string(),
            "&" => "7".to_string(),
            "*" => "8".to_string(),
            "(" => "9".to_string(),
            ")" => "0".to_string(),
            "~" => "`".to_string(),
            _ => key,
        };
    }

    key
}

/// Resolve a typed letter candidate from key text or physical key fallback.
pub(crate) fn typed_candidate_char(
    key_text: &str,
    physical_key: &PhysicalKey,
    shift: bool,
) -> Option<char> {
    // **Case is significant.** One picker hands out 52 letters — `a`-`z` then `A`-`Z` — so folding
    // everything to lowercase makes the capitals unreachable: the letter is drawn on screen and
    // pressing it matches nothing. It only stayed hidden while pickers never had more than 26
    // targets at once.
    key_text.chars().next().or_else(|| {
        // The physical fallback (macOS `Ctrl+letter` gives a control char, so `key_text` is empty)
        // names a KEY, not a character, so the shift state decides its case. The table is
        // `key_at_physical`, shared with keybinding matching — it used to be a letters-only copy
        // here, and keybindings had a copy with no letters, so each worked for exactly the case it
        // was written for.
        let key = key_at_physical(physical_key)?;
        let c = key.chars().next().filter(|c| c.is_ascii_alphabetic())?;
        Some(if shift {
            c.to_ascii_uppercase()
        } else {
            c.to_ascii_lowercase()
        })
    })
}

/// **Is this key press just a modifier being held?**
///
/// Asked in two unrelated places for two unrelated reasons — a letter picker must not treat Shift
/// as "a wrong key" and cancel itself, and the terminal must not snap to the live bottom when you
/// merely reach for a modifier. Two copies of one question is a missing function, so this is it.
///
/// Read off the **logical** key: a modifier is a named key, and naming physical codes would have to
/// list left and right variants of everything and would still miss whatever a layout calls its own.
pub(crate) fn is_modifier_key(logical_key: &Key) -> bool {
    matches!(
        logical_key,
        Key::Named(
            NamedKey::Shift
                | NamedKey::Control
                | NamedKey::Alt
                | NamedKey::Super
                | NamedKey::Hyper
                | NamedKey::Meta
                | NamedKey::CapsLock
        )
    )
}

/// Convert a configured prefix combo to the literal bytes that should be
/// forwarded on double-prefix.
pub(crate) fn prefix_combo_to_literal_input(prefix_combo: &KeyCombo) -> Vec<u8> {
    if prefix_combo.alt || prefix_combo.super_ {
        return Vec::new();
    }

    if prefix_combo.ctrl {
        return match prefix_combo.key.as_str() {
            "[" => vec![0x1b],
            "\\" => vec![0x1c],
            "]" => vec![0x1d],
            _ if prefix_combo.key.len() == 1 => {
                let c = prefix_combo.key.as_bytes()[0];
                if c.is_ascii_lowercase() {
                    vec![c - b'a' + 1]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        };
    }

    if prefix_combo.shift || prefix_combo.key.len() != 1 {
        return match prefix_combo.key.as_str() {
            "enter" => vec![b'\r'],
            "tab" => vec![b'\t'],
            "escape" => vec![0x1b],
            "space" => vec![b' '],
            _ => Vec::new(),
        };
    }

    prefix_combo.key.as_bytes().to_vec()
}

/// Keep the platform's character for the terminal, including case and composed symbols.
pub(crate) fn terminal_key(
    logical: &Key,
    combo: &KeyCombo,
) -> Option<(heca_grid_ui::GridKey, heca_grid_ui::Modifiers)> {
    let key = match logical {
        Key::Character(text) => text.chars().next().map(heca_grid_ui::GridKey::Char)?,
        Key::Named(_) => heca_grid_ui::GridKey::from_name(&combo.key)?,
        _ => return None,
    };
    Some((key, crate::app::registry::combo_modifiers(combo)))
}

#[cfg(test)]
mod tests {
    use super::{
        build_event_combo, normalize_key_text, prefix_combo_to_literal_input, terminal_key,
        typed_candidate_char,
    };
    use crate::keymap::KeyCombo;
    use winit::keyboard::Key;
    use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

    /// **A binding on `Alt+l` must match the L key**, whatever Option turned the character into.
    ///
    /// macOS rewrites the character a modified key produces — Option+L types `¬` — so the combo
    /// heca compared against the config was `¬`, and no `Alt+…` binding could ever match. The
    /// repair existed for `Ctrl`, which empties the text instead, and was gated on Ctrl being
    /// held; Alt has the same problem for a different reason and got none of it.
    #[test]
    fn a_rewritten_character_is_read_off_the_key_that_was_pressed() {
        // Through `build_event_combo`, which is what the app actually calls — asserting
        // `normalize_key_text` directly proves nothing about whether Alt reaches it, and that is
        // exactly the wiring that was missing.
        let combo = build_event_combo(
            &Key::Character("¬".into()),
            &PhysicalKey::Code(KeyCode::KeyL),
            "¬",
            ModifiersState::ALT,
        );
        assert_eq!(combo.key, "l", "Option+L is the L key");
        assert!(combo.alt, "and it is still Alt that was held");

        let ctrl = build_event_combo(
            &Key::Character("\u{0c}".into()),
            &PhysicalKey::Code(KeyCode::KeyL),
            "",
            ModifiersState::CONTROL,
        );
        assert_eq!(
            ctrl.key, "l",
            "and so is Ctrl+L, which empties the text rather than replacing it",
        );
    }

    /// **The repair is a repair, never a preference.** A layout that produced a perfectly good
    /// character keeps it — the physical codes are US positions, so preferring them would bind
    /// AZERTY's `Alt+a` to whatever sits at the US `q`.
    #[test]
    fn a_character_the_layout_produced_is_kept_over_the_physical_position() {
        assert_eq!(
            normalize_key_text(
                &Key::Character("a".into()),
                "a",
                false,
                true,
                &PhysicalKey::Code(KeyCode::KeyQ),
            ),
            "a",
            "Alt+a on a layout that does not rewrite: the layout's answer wins",
        );
    }

    /// A named key is what it is called, and no modifier turns it into a letter.
    #[test]
    fn a_named_key_is_never_read_off_the_physical_position() {
        assert_eq!(
            normalize_key_text(
                &Key::Named(winit::keyboard::NamedKey::Enter),
                "",
                false,
                true,
                &PhysicalKey::Code(KeyCode::KeyL),
            ),
            "Enter",
        );
    }

    /// **The typed text wins, and its case is kept.** A picker hands out `a`-`z` then `A`-`Z`, so
    /// folding to lowercase makes every capital unreachable — drawn on screen, matching nothing.
    #[test]
    fn typed_candidate_char_prefers_key_text_and_keeps_its_case() {
        assert_eq!(
            typed_candidate_char("Q", &PhysicalKey::Code(KeyCode::KeyA), true),
            Some('Q')
        );
        assert_eq!(
            typed_candidate_char("q", &PhysicalKey::Code(KeyCode::KeyA), false),
            Some('q')
        );
    }

    /// The physical fallback (macOS `Ctrl+letter` empties `key_text`) names a KEY, not a character,
    /// so the shift state decides its case.
    #[test]
    fn typed_candidate_char_falls_back_to_physical_key() {
        assert_eq!(
            typed_candidate_char("", &PhysicalKey::Code(KeyCode::KeyZ), false),
            Some('z')
        );
        assert_eq!(
            typed_candidate_char("", &PhysicalKey::Code(KeyCode::KeyZ), true),
            Some('Z')
        );
    }

    /// A modifier being held is not a key a picker should answer — it is part of pressing the
    /// letter that follows.
    #[test]
    fn a_modifier_press_is_not_a_candidate_key() {
        use super::is_modifier_key;
        use winit::keyboard::{Key, NamedKey};
        assert!(is_modifier_key(&Key::Named(NamedKey::Shift)));
        assert!(is_modifier_key(&Key::Named(NamedKey::Control)));
        assert!(!is_modifier_key(&Key::Named(NamedKey::Escape)));
        assert!(!is_modifier_key(&Key::Character("a".into())));
    }

    #[test]
    fn prefix_combo_to_literal_input_uses_configured_ctrl_prefix() {
        assert_eq!(
            prefix_combo_to_literal_input(&KeyCombo::parse("Ctrl+a")),
            vec![0x01]
        );
        assert_eq!(
            prefix_combo_to_literal_input(&KeyCombo::parse("Ctrl+[")),
            vec![0x1b]
        );
    }

    #[test]
    fn terminal_keys_keep_the_platform_character_and_normalize_named_keys() {
        use heca_grid_ui::GridKey;
        use winit::keyboard::NamedKey;

        let (key, mods) = terminal_key(&Key::Character("X".into()), &KeyCombo::parse("Shift+x"))
            .expect("character key");
        assert_eq!(key, GridKey::Char('X'));
        assert!(mods.shift);

        let (key, _) = terminal_key(&Key::Named(NamedKey::F10), &KeyCombo::parse("F10"))
            .expect("function key");
        assert_eq!(key, GridKey::Function(10));
    }
}
