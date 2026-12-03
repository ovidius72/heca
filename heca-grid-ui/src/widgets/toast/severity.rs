//! [`ToastSeverity`] — what a notification *is*, and the theme colour that says so.
//!
//! It is a vocabulary, not a palette: the four members name a meaning, and each resolves to a
//! theme token at paint time. Nothing here holds a colour, so a theme reload re-tones every card
//! that is already on screen.

use crate::widgets::Glyph;

/// Severity of a [`Toast`](super::Toast), mapped to theme tokens at paint time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum ToastSeverity {
    /// Informational (accent).
    #[default]
    Info,
    /// Success (positive).
    Success,
    /// Warning.
    Warning,
    /// Danger (error).
    Danger,
}

#[heca_grid_ui_macros::props]
impl ToastSeverity {
    /// The default leading glyph for this severity (overridable via [`Toast::icon`](super::Toast::icon)).
    ///
    /// Public so that a list of notifications that is **not** a toast (the history) draws the same
    /// glyph for the same severity, from this one table, instead of keeping a copy that could drift.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn default_glyph(self) -> Glyph {
        match self {
            ToastSeverity::Info => Glyph::Info,
            ToastSeverity::Success => Glyph::Check,
            ToastSeverity::Warning => Glyph::Warning,
            ToastSeverity::Danger => Glyph::WarningCircle,
        }
    }

    /// **This severity's tone, by meaning** — the library's one [`Tone`](crate::Tone), so its colour
    /// is read from the theme it is drawn against ([`Tone::resolve`](crate::Tone::resolve)) and
    /// a card still on screen after a reload says what the current theme says.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub(crate) fn as_tone(self) -> crate::Tone {
        match self {
            ToastSeverity::Info => crate::Tone::Accent,
            ToastSeverity::Success => crate::Tone::Success,
            ToastSeverity::Warning => crate::Tone::Warning,
            ToastSeverity::Danger => crate::Tone::Danger,
        }
    }
}
