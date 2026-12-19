//! **One way to report a defect** — something the program reached that a correct program never
//! does: a part that is not there, a word that is no size, an event a State never declared.
//!
//! [`defect`] stops a debug build on the spot, with the message, so the mistake is found where it
//! is made; a release build says it once on standard error and carries on with whatever the caller
//! falls back to. Every crate reports through it, so the words, the prefix and the behaviour cannot
//! drift between copies — and a test can catch a report with `defects` (the `testing` feature)
//! and then check what happened next, which an assertion that panics never lets it do.
//!
//! ```ignore
//! let Some(part) = parts.get(name) else {
//!     heca_defect::defect(format!("a widget has no part in the area `{name}`"));
//!     return;
//! };
//! ```

use std::fmt::Display;

/// **Report a defect**: a debug build stops with `message`; a release build writes
/// `heca: <message>` to standard error and returns, so the caller's fallback runs.
///
/// With the `testing` feature, `defects` captures the message instead of stopping.
pub fn defect(message: impl Display) {
    let message = message.to_string();
    #[cfg(any(test, feature = "testing"))]
    if capture::keep(&message) {
        return;
    }
    eprintln!("heca: {message}");
    debug_assert!(false, "{message}");
}

/// **Run `f` and give back every defect it reported**, in order — instead of stopping at the first.
/// For a test that checks both what was said and what the program did after saying it.
///
/// ```ignore
/// let said = heca_defect::defects(|| { engine.compute(&mut root, room); });
/// assert_eq!(said.len(), 1);
/// ```
#[cfg(any(test, feature = "testing"))]
pub fn defects(f: impl FnOnce()) -> Vec<String> {
    capture::during(f)
}

#[cfg(any(test, feature = "testing"))]
mod capture {
    use std::cell::RefCell;

    thread_local! {
        /// What is being kept, while a [`defects`](super::defects) call runs on this thread.
        static KEPT: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    /// Keep `message` if a capture is running; `false` when none is.
    pub(super) fn keep(message: &str) -> bool {
        KEPT.with(|kept| match kept.borrow_mut().as_mut() {
            Some(list) => {
                list.push(message.to_owned());
                true
            }
            None => false,
        })
    }

    /// Run `f` with a capture open, and close it however `f` ends.
    pub(super) fn during(f: impl FnOnce()) -> Vec<String> {
        struct Open(Option<Vec<String>>);
        impl Drop for Open {
            fn drop(&mut self) {
                let outer = self.0.take();
                KEPT.with(|kept| *kept.borrow_mut() = outer);
            }
        }
        let outer = KEPT.with(|kept| kept.borrow_mut().replace(Vec::new()));
        let open = Open(outer);
        f();
        let said = KEPT
            .with(|kept| kept.borrow_mut().take())
            .unwrap_or_default();
        drop(open);
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_inside_a_capture_is_kept_and_does_not_stop() {
        let said = defects(|| {
            defect("one");
            defect(format_args!("two {}", 2));
        });
        assert_eq!(said, ["one", "two 2"]);
    }

    #[test]
    fn a_nested_capture_keeps_its_own_and_gives_the_outer_one_back() {
        let outer = defects(|| {
            defect("outer");
            let inner = defects(|| defect("inner"));
            assert_eq!(inner, ["inner"]);
            defect("outer again");
        });
        assert_eq!(outer, ["outer", "outer again"]);
    }

    #[test]
    #[should_panic(expected = "outside")]
    fn a_report_outside_a_capture_stops_a_debug_build() {
        defect("outside");
    }
}
