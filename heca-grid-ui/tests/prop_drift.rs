//! The guard that stops a widget capability from becoming unreachable again.
//!
//! `Input::placeholder` and `ScrollRegion`'s horizontal axis existed for months and could not be
//! set from a description. Nothing failed, because nothing was checking — the declarative surface
//! was a hand-written list somewhere else, and a list nobody is forced to update falls behind.
//!
//! This reads the widget sources and fails when an `impl` block full of builders has no generated
//! surface. It is a lint, not a unit test: it inspects code rather than behaviour, on purpose,
//! because the defect it guards against is *absence* — and absence is invisible to a test that
//! only exercises what exists.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A separate adapter may use the method markers without a generated `SetProp`.
/// A host-only block such as CommandPalette's mode helpers cannot take its place.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Builders {
    WithProps,
    WithoutProps,
}

use Builders::{WithProps, WithoutProps};

/// Each entry covers one implementation without `#[props]` and explains why.
///
/// This is an **exceptions** list, so it fails closed: a new widget is required to have a surface
/// unless someone consciously excuses it here and says why. That is the opposite of the list that
/// caused the original defect, which required someone to remember to *add* to it.
const NO_SURFACE_REQUIRED: &[(&str, Builders, &str)] = &[
    (
        "ScrollBar",
        WithProps,
        "ScrollBarState binds the live dimensions and offset in the registry",
    ),
    ("Visibility", WithoutProps, "wrapper around a signal"),
    (
        "CommandPalette",
        WithoutProps,
        "mode callbacks and scope configuration in modes.rs are host-only",
    ),
    (
        "ContextMenu",
        WithProps,
        "host-owned overlay: it holds a Menu and shows it; the Menu's items are the property surface",
    ),
    (
        "Menu",
        WithoutProps,
        "its rows are MenuItem values carrying closures, which static data cannot supply — the items are the property surface",
    ),
    (
        "Grid",
        WithoutProps,
        "track templates are List-valued and handled by the Grid arm",
    ),
    (
        "ToastSpec",
        WithProps,
        "a value describing a toast, not a widget; the Toast built from it carries the properties",
    ),
    (
        "ToastAction",
        WithoutProps,
        "one entry in a ToastSpec's list, not a widget. A DESCRIBED toast declares its actions as children (an ordinary described Button per action), so the description path never meets this type",
    ),
    (
        "GridCell",
        WithoutProps,
        "a value describing one cell, and everything it carries is a live host signal — a selection light and a hover — which static data cannot supply",
    ),
];

/// Keep the entire relative path, including nested components and private builder files.
fn rust_sources(root: &Path, mut visit: impl FnMut(&Path, &str)) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).expect("source directory") {
            let path = entry.expect("source entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let relative = path.strip_prefix(root).expect("source under root");
                visit(
                    relative,
                    &std::fs::read_to_string(&path).expect("Rust source"),
                );
            }
        }
    }
}

/// A host-only implementation can coexist with a generated one for the same widget.
/// A host-only exception can never excuse an orphaned `#[prop]`.
fn unannotated_builders() -> BTreeMap<(String, Builders), Vec<PathBuf>> {
    let mut missing = BTreeMap::<_, Vec<_>>::new();
    let widgets = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/widgets");
    rust_sources(&widgets, |file, source| {
        for (ty, builders) in unannotated_blocks(source) {
            missing
                .entry((ty.to_owned(), builders))
                .or_default()
                .push(file.to_path_buf());
        }
    });
    missing
}

/// `pub fn name(mut self, ..) -> Self` — the builder shape. Accessors taking `&self` are not part
/// of the property surface and are ignored.
fn is_builder(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("pub fn ")
        && (t.contains("(mut self,") || t.contains("(self,"))
        && t.contains("-> Self")
}

/// Like the macro, match a bare or qualified attribute by its final path segment.
fn marker(line: &str, name: &str) -> bool {
    line.trim()
        .strip_prefix("#[")
        .and_then(|attr| attr.split_once(']'))
        .is_some_and(|(path, _)| path.trim().rsplit("::").next() == Some(name))
}

/// Check the attributes attached to each inherent impl, independently of its neighbours.
fn unannotated_blocks(src: &str) -> Vec<(&str, Builders)> {
    let lines: Vec<&str> = src.lines().collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("impl ") else {
            continue;
        };
        let Some(ty) = rest.strip_suffix(" {") else {
            continue;
        };
        // Skip trait impls (`impl Trait for Type`) and generics — only inherent blocks matter.
        if ty.contains(" for ") || ty.contains('<') || !ty.chars().all(|c| c.is_alphanumeric()) {
            continue;
        }
        let annotated = lines[..i]
            .iter()
            .rev()
            .map(|line| line.trim())
            .take_while(|line| line.is_empty() || line.starts_with("#[") || line.starts_with("//"))
            .any(|line| marker(line, "props"));
        if annotated {
            continue;
        }
        let mut body = lines[i + 1..].iter().take_while(|l| !l.starts_with('}'));
        if body.clone().any(|line| marker(line, "prop")) {
            found.push((ty, WithProps));
        } else if body.any(|line| is_builder(line)) {
            found.push((ty, WithoutProps));
        }
    }
    found
}

#[test]
fn host_only_builders_cannot_mask_an_orphaned_property() {
    // Distinct owners make a missed attribute and a false match visible even together.
    let source = r#"
#[props]
#[cfg(all())]
impl Generated {
    #[prop]
    pub fn first(self, value: bool) -> Self { self }
}
// #[heca_grid_ui_macros::props]
impl Split {
    #[heca_grid_ui_macros::prop]
    pub fn second(self, value: bool) -> Self { self }
}
impl Split {
    pub fn callback(self, f: impl Fn()) -> Self { self }
}
"#;
    assert_eq!(
        unannotated_blocks(source),
        [("Split", WithProps), ("Split", WithoutProps)]
    );
}

/// Every widget whose builders a description could plausibly want has a generated property
/// surface — or an explicit, reasoned exception.
///
/// When this fails, the fix is almost always one line: put `#[heca_grid_ui_macros::props]` on the
/// impl block and `#[heca_grid_ui_macros::prop]` on the builders that carry data. Add to
/// `NO_SURFACE_REQUIRED` only when the widget genuinely cannot be driven by static data, and say
/// why — the reason is the point.
#[test]
fn every_builder_bearing_widget_has_a_generated_property_surface() {
    let mut missing = Vec::new();
    for ((ty, builders), files) in unannotated_builders() {
        if files.len() == 1
            && NO_SURFACE_REQUIRED
                .iter()
                .any(|&(name, kind, _)| name == ty && kind == builders)
        {
            continue;
        }
        for file in files {
            missing.push(format!("  {ty} ({})", file.display()));
        }
    }

    assert!(
        missing.is_empty(),
        "these widgets have builder methods but no generated property surface, so a description \
         cannot reach them — exactly how Input::placeholder and ScrollRegion's second axis went \
         missing.\n\n{}\n\nAdd #[heca_grid_ui_macros::props] to the impl block and \
         #[heca_grid_ui_macros::prop] to the data-carrying builders, or add an entry to \
         NO_SURFACE_REQUIRED in this file with the reason it cannot be driven by static data.",
        missing.join("\n"),
    );
}

/// Remove an exception as soon as the last unannotated implementation goes away.
#[test]
fn every_exception_still_covers_builders() {
    let unannotated = unannotated_builders();
    for &(ty, builders, _) in NO_SURFACE_REQUIRED {
        assert!(
            unannotated.contains_key(&(ty.to_owned(), builders)),
            "Remove the stale NO_SURFACE_REQUIRED entry for {ty}",
        );
    }
}

/// **Nothing writes `style.layout.hidden` by hand.**
///
/// `hidden` is the engine's `display: none`, so flipping it moves every sibling — it is a *layout*
/// change, and the pass that re-places them has to be asked for. `Base::set_hidden` does both, and
/// only asks when the value actually changed (so a widget syncing itself inside `remeasure` cannot
/// request a pass every pass).
///
/// Written by hand it is right half the time and silent the other half: a dock's rows ended up
/// painted on top of each other and a sidebar row stayed collapsed with its content already
/// arrived, both because the value was correct and nobody had moved anything. Thirteen call sites
/// carried that copy; this is what stops a fourteenth.
#[test]
fn nothing_sets_hidden_without_asking_for_the_layout_it_needs() {
    let mut offenders = Vec::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    rust_sources(&root, |path, src| {
        // The style module defines the field. Base owns changes to visibility.
        if path.ends_with("style.rs") || path.ends_with("component/base/presence.rs") {
            return;
        }
        for (i, line) in src.lines().enumerate() {
            if line.contains("layout.hidden =") {
                offenders.push(format!("{}:{}  {}", path.display(), i + 1, line.trim()));
            }
        }
    });
    assert!(
        offenders.is_empty(),
        "these write `layout.hidden` directly, so they change the layout without asking for the \
         pass that re-places everything after them. Use `Base::set_hidden(bool)`:\n  {}",
        offenders.join("\n  "),
    );
}
