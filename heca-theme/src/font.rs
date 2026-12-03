//! **The monospace font's proportions** — one place for the shares every text measure and the
//! `ch` unit are computed with.

/// Approximate advance width of a monospace glyph as a fraction of font size — the width CSS
/// calls `1ch`.
pub const MONO_ADVANCE_RATIO: f32 = 0.6;

/// Approximate line height as a fraction of font size.
pub const MONO_LINE_RATIO: f32 = 1.4;
