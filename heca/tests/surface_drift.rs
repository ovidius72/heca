//! **A new surface does not get added to the registry.**
//!
//! A link in AGENTS.md does not stop anyone. The surface rules were already marked
//! "required reading before adding any layer, surface, overlay/modal, exposé, or a button on a new
//! surface", in bold, and the notification toast was mounted through the registry anyway — where it
//! received no pointer events at all, so its close button did nothing and hovering it highlighted
//! the pane behind. Nothing failed. Nothing warned.
//!
//! This is what warns. Same shape as `heca-grid-ui/tests/prop_drift.rs`, which stopped a fourteenth
//! hand-written `layout.hidden` after thirteen had already gone in.

mod common;

/// LayerRegistry::seat places the widget in the window tree. Only existing surfaces
/// need registry bookkeeping. Track both the shared entry point and every caller,
/// so extracting the common mount cannot silently admit a new surface.
const MOUNT: &str = "mount_registered_overlay";
const KNOWN_REGISTRATIONS: &[(&str, &str)] = &[
    ("layers.insert(", MOUNT),
    ("layers.add_named(", "register_named_layer"),
    (MOUNT, "open_modal"),
    (MOUNT, "present_menu"),
    (MOUNT, "open_command_palette"),
];

/// The code lines of `src`, numbered from 1, with a method chain joined onto the line it continues.
///
/// rustfmt puts `state` and `.layers` and `.insert(..)` on lines of their own as soon as a call
/// is long enough, so a guard that matched one line at a time went blind the first time a file
/// was formatted. Comments are dropped: a door named in prose is not a door used.
fn code_lines(src: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    for (i, line) in src.lines().enumerate() {
        // A trailing comment ends at the physical newline, before the next method.
        let code = line.split_once("//").map_or(line, |(head, _)| head).trim();
        if code.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some((_, joined)) if code.starts_with('.') => joined.push_str(code),
            _ => out.push((i + 1, code.to_owned())),
        }
    }
    out
}

#[test]
fn comments_cannot_hide_a_registration_or_create_one() {
    let source = "// layers.add_named(…)\nstate // owner\n    .layers // target\n    .insert(id);";
    assert_eq!(code_lines(source), [(2, "state.layers.insert(id);".into())]);
}

/// The name of the function whose body holds line `line_no` (1-based) of `src`: the nearest
/// `fn name(` above it.
fn enclosing_fn(src: &str, line_no: usize) -> Option<String> {
    src.lines()
        .take(line_no)
        .collect::<Vec<_>>()
        .iter()
        .rev()
        .find_map(|l| {
            let t = l.trim_start();
            let at = t.find("fn ")?;
            let head = &t[..at];
            if !head.is_empty() && !head.ends_with(' ') {
                return None;
            }
            let name: String = t[at + 3..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            (!name.is_empty() && t[at + 3 + name.len()..].starts_with(['(', '<'])).then_some(name)
        })
}

/// The registry's own module — the folder holding `struct LayerRegistry` — where the doors are
/// defined and tested.
fn registry_module() -> String {
    let (file, _) = common::source_defining("pub(crate) struct LayerRegistry");
    file.rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/"))
        .unwrap_or(file)
}

/// A surface added directly and one going through the shared helper must both
/// be visible. Count references to the helper as well as calls to catch aliases.
fn registrations() -> Vec<(String, usize, &'static str, String)> {
    let own = registry_module();
    let mut out = Vec::new();
    for (file, src) in common::all_sources() {
        if file.starts_with(&own) {
            continue;
        }
        for (line_no, code) in code_lines(&src) {
            for entry in [
                "layers.insert(",
                "layers.add_named(",
                "layers.add_view(",
                MOUNT,
            ] {
                for (offset, _) in code.match_indices(entry) {
                    if entry == MOUNT && code[..offset].ends_with("fn ") {
                        continue;
                    }
                    let caller = enclosing_fn(&src, line_no).unwrap_or_default();
                    out.push((file.clone(), line_no, entry, caller));
                }
            }
        }
    }
    out
}

/// New surfaces belong directly in the tree. No generic exemption for the host.
#[test]
fn a_new_surface_is_placed_in_the_tree_not_registered() {
    let offenders: Vec<_> = registrations()
        .into_iter()
        .filter(|(_, _, entry, caller)| !KNOWN_REGISTRATIONS.contains(&(*entry, caller.as_str())))
        .map(|(file, line, entry, caller)| format!("heca/src/{file}:{line} ({entry} in {caller})"))
        .collect();
    assert!(
        offenders.is_empty(),
        "Place new surfaces in the tree instead of registering them:\n{}",
        offenders.join("\n"),
    );
}

/// Each former surface and its entry point must still correspond one to one.
/// A stale name could otherwise grant a later surface permission to register.
#[test]
fn the_known_surface_list_is_exactly_what_still_registers() {
    let found = registrations();
    for &(entry, caller) in KNOWN_REGISTRATIONS {
        let count = found
            .iter()
            .filter(|(_, _, used, owner)| *used == entry && owner == caller)
            .count();
        assert_eq!(count, 1, "expected exactly one {entry} in {caller}");
    }
}

/// **A menu row must be wired by the one conversion, whoever contributed it.**
///
/// Rows a component contributes to somebody else's menu were built by hand and wired to
/// `SubmitOverlay`, which resolves the overlay and hands the chosen id to a *completion*. A menu
/// presented from a widget's own declaration has no completion — nobody registers one — so a
/// contributed row opened fine and then did **nothing at all** when chosen.
///
/// Nothing failed. It went unnoticed while contributions were the rare case; the moment a pane's
/// whole menu arrived that way, every entry in it was dead.
///
/// A lint, like its neighbours: what it guards is a *second* way of doing something, and the suite
/// was green with the menu entries doing nothing at all.
#[test]
fn contributed_menu_rows_go_through_the_one_conversion() {
    let (_, src) = common::source_defining("fn merge_contributions(");

    let at = src
        .find("fn merge_contributions(")
        .expect("merge_contributions moved — move this guard with it");
    let body = &src[at..];
    let end = body.find("\n}\n").map(|i| i + 2).unwrap_or(body.len());
    let body = &body[..end];

    assert!(
        body.contains("menu_from_items("),
        "merge_contributions no longer goes through `menu_from_items`.\n\
         That is the one place an entry becomes a row — it wires the row to run the entry's own \
         action, dispatched by name through the central gate. Anything else builds a second kind \
         of row that looks identical and behaves differently.",
    );
    assert!(
        !body.contains("MenuItem::new()"),
        "merge_contributions builds a menu row by hand.\n\
         A row built here is wired by whatever this function remembers to wire, which is how \
         contributed rows ended up carrying an overlay-resolve that lands on a completion nobody \
         registers — they opened, and did nothing at all, and nothing failed.",
    );
}
