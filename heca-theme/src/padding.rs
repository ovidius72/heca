//! **A space per side, resolved** — the one type for CSS `padding` and its longhands, shared by
//! the configuration that reads it and the layout that keeps it.

/// **A space per side, resolved**, in logical pixels — CSS `padding` with its `padding-left` …
/// longhands: the space between the panes area's edge and the columns, the air round the terminal
/// text, a mark's inset. Never negative: a side that asks for less is none.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Padding {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Padding {
    /// CSS's rule: `all` for every side, then each longhand written (`[left, right, top, bottom]`)
    /// deciding its own side. A negative value is none.
    pub fn css(all: f64, [left, right, top, bottom]: [Option<f64>; 4]) -> Self {
        let side = |longhand: Option<f64>| longhand.unwrap_or(all).max(0.0);
        Self {
            left: side(left),
            right: side(right),
            top: side(top),
            bottom: side(bottom),
        }
    }

    /// The same padding on every side.
    pub fn uniform(side: f64) -> Self {
        Self {
            left: side,
            right: side,
            top: side,
            bottom: side,
        }
    }
}
