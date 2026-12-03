use serde::{Deserialize, Serialize};

/// Semantic light pulses, shared by every widget that binds a flash handle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlashStyle {
    /// Disable visual flashes without changing the events that produce them.
    pub enabled: bool,
    /// One fade: a step of `[motion]` or a time with its unit. No time at all disables the effect.
    #[serde(deserialize_with = "super::tokens::theme_value")]
    pub duration: super::Motion,
    /// Dark interval between pulses, the same way.
    #[serde(deserialize_with = "super::tokens::theme_value")]
    pub pause: super::Motion,
    /// Number of pulses in a finite burst. Zero is treated as one.
    pub pulses: u32,
    /// Maximum redraw frequency during a lit fade. Dark pauses sleep until the next pulse.
    pub frames_per_second: u16,
    /// Border width as a share of the target's resolved font size.
    pub border_width_em: f32,
    /// Peak opacity of the semantic border colour.
    pub border_alpha: u8,
    /// Peak opacity of the soft light inside the target.
    pub fill_alpha: u8,
    /// Glow radius as a share of the target's resolved font size.
    pub glow_radius_em: f32,
    /// Glow intensity, also scaled by the theme's glow settings.
    pub glow_strength: f32,
}

impl Default for FlashStyle {
    fn default() -> Self {
        Self {
            enabled: true,
            duration: super::Motion::Time(std::time::Duration::from_millis(2000)),
            pause: super::Motion::Time(std::time::Duration::from_millis(1000)),
            pulses: 3,
            // A pulse reads smoothly at 15 steps a second; every step is a frame of the whole
            // window, and a row asking for attention can pulse for as long as nobody looks.
            frames_per_second: 15,
            border_width_em: 0.12,
            border_alpha: 235,
            fill_alpha: 18,
            glow_radius_em: 0.65,
            glow_strength: 0.45,
        }
    }
}
