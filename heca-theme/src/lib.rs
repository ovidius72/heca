//! # heca-theme
//!
//! Unified theme types and bundled palettes for heca.
//!
//! This crate provides the single source of truth for all theming:
//! - [`Theme`] struct with palette colors, typography, effect tokens, and terminal config
//! - [`Color`] type with hex parsing and serde support
//! - [`Intensity`] and [`GlowLevel`] effect enums
//! - Bundled themes: `grid_tron` (dark, default), `mocha` (dark), `latte` (light)
//! - [`loader::load_theme`] for user-config → bundled → fallback resolution

pub mod color;
pub mod font;
pub mod loader;
pub mod merge;
pub mod padding;
pub mod theme;
pub mod unread;

pub use color::Color;
pub use loader::{
    CONFIG_DIR_ENV, available_themes, config_dir, folder_from_env, load_theme, load_theme_checked,
    moved_config_dir, user_dirs,
};
pub use merge::deep_merge;
pub use padding::Padding;
pub use theme::MeasureName;
pub use theme::{
    BorderScale, BorderToken, BorderWidth, BySize, Calc, Container, ContainerScale, ContainerToken,
    DEFAULT_UI_FONT, DialogStyle, FlashStyle, FrameStyle, GlowLevel, InputStyle, Intensity, Radius,
    RadiusScale, RadiusToken, Scale, Shadow, Size, SizeToken, Space, SpaceParseError, Spacing,
    SpacingScale, Term, TextScale, TextSize, TextToken, Theme, Token, TokenParseError,
    WidgetMetrics,
};
pub use theme::{Motion, MotionParseError, MotionScale, PointerStyle, Speed, Timing};
