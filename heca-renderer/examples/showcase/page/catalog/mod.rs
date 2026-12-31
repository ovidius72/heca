//! The scrollable catalog. A section receives only the data its controls use.
use super::glyph_gallery::{GlyphGallery, GlyphSet};
use super::*;
use heca_grid_ui::component::View;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct Catalog {
    theme: Rc<Theme>,
    ctl: ThemeCtl,
    sidebar_mode: Signal<RegionMode>,
    rail: DemoRail,
    attention: FlashHandle,
}

impl View for Catalog {
    fn render(&self) -> impl Component {
        Flex::column()
            .min_width(Length::FULL)
            .padding(Spacing::S6)
            .gap(Spacing::S6)
            .align("center")
            .child(DemoCaption::new("Card"))
            .child(Flex::row().gap(Spacing::S6).child([
                MetricCard::new("UPLINK", "ONLINE"),
                MetricCard::new("POWER", "98%"),
                MetricCard::new("GRID NODES", "1024"),
            ]))
            .child(DemoCaption::new("Select"))
            .child(select_demo::SelectDemo::new())
            .child(DemoCaption::new("Button"))
            .child(button_demo::ButtonDemo::new(self.theme.clone(), self.ctl))
            .child(DemoCaption::new("Button — composed content (icon, tree, size cascade)"))
            .child(composed_buttons_demo::ComposedButtonsDemo::new())
            .child(DemoCaption::new("Choice — a value + composed content (the option primitive)"))
            .child(choices_demo::ChoicesDemo::new())
            .child(DemoCaption::new("Toggle"))
            .child(toggle_demo::ToggleDemo::new(self.theme.clone()))
            .child(DemoCaption::new("Checkbox"))
            .child(checkbox_demo::CheckboxDemo::new())
            .child(DemoCaption::new("Label"))
            .child(label_demo::LabelDemo::new())
            .child(DemoCaption::new("Caption"))
            .child(caption_demo::CaptionDemo::new())
            .child(DemoCaption::new("Input"))
            .child(Flex::row().gap(Spacing::S4).align("center")
                .child(Input::new().placeholder("CALLSIGN").on_change(report_text))
                .child(Input::new().default_value("GRID-7").on_change(report_text))
                .child(Input::new().value("LOCKED").disabled(true)))
            .child(DemoCaption::new("Tabs"))
            .child(Tabs::from(["OVERVIEW", "SIGNALS", "LOGS"])
                .on_change(|value| println!("[showcase] tabs -> {value}")))
            .child(tabs_demo::TabsDemo::new())
            .child(DemoCaption::new("Grid"))
            .child(grid_demo::GridDemo::new())
            .child(grid_areas_demo::GridAreasDemo::new())
            .child(DemoCaption::new("Panel"))
            .child(panel_demo::PanelDemo::new(self.theme.clone()))
            .child(DemoCaption::new("Separator"))
            .child(Separator::horizontal().max_width("md"))
            .child(separator_demo::SeparatorDemo::new(self.theme.clone()))
            .child(DemoCaption::new("StatusDot · Badge"))
            .child(status_dot_badge_demo::StatusDotBadgeDemo::new())
            .child(DemoCaption::new("Avatar"))
            .child(avatar_demo::AvatarDemo::new())
            .child(DemoCaption::new("Tag"))
            .child(tag_demo::TagDemo::new(self.theme.clone()))
            .child(DemoCaption::new("Spinner · Alert"))
            .child(Flex::row().gap(Spacing::S4).align("center")
                .child(Spinner::new())
                .child(Alert::warning("LINK UNSTABLE").body("retrying handshake...")))
            .child(DemoCaption::new("Toast"))
            .child(toast_demo::ToastDemo::new())
            .child(DemoCaption::new("ProgressBar · Gauge"))
            .child(Flex::row().gap(Spacing::S6).align("center")
                .child(Label::new("POWER").content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs))
                .child(ProgressBar::new().value(0.72))
                .child(Gauge::new().value(0.85)))
            .child(DemoCaption::new("Select — live theme / appearance controls"))
            .child(effect_controls_demo::EffectControlsDemo::new(self.ctl.intensity, self.ctl.overlay_frame))
            .child(border_controls_demo::BorderControlsDemo::new(self.ctl.glow, self.ctl.radius, self.ctl.border))
            .child(font_controls_demo::FontControlsDemo::new(self.ctl.font))
            .child(size_controls_demo::SizeControlsDemo::new(self.ctl.size, self.ctl.zoom))
            .child(DemoCaption::new("Item · Pane"))
            .child(items_demo::ItemsDemo::new(self.theme.clone()))
            .child(DemoCaption::new("Icon"))
            .child(GlyphGallery::new(GlyphSet::Phosphor))
            .child(DemoCaption::new("NfIcon — Nerd Font keyboard set (confirm each name matches its picture)"))
            .child(GlyphGallery::new(GlyphSet::Keyboard))
            .child(DemoCaption::new("Icon — glyph halo (glow_size scales it; none removes it)"))
            .child(icon_glow_demo::IconGlowDemo::new(self.theme.clone()))
            .child(DemoCaption::new("ButtonGroup · fits the space it is given"))
            .child(button_overflow_demo::ButtonOverflowDemo::new(self.theme.clone()))
            .child(DemoCaption::new("ButtonGroup · DisplayMode::IconOnly"))
            .child(icon_buttons_demo::IconButtonsDemo::new(self.theme.clone()))
            .child(DemoCaption::new("IconButton · Tooltip"))
            .child(tooltips_demo::TooltipsDemo::new(self.theme.clone()))
            .child(tooltip_options_demo::TooltipOptionsDemo::new())
            .child(DemoCaption::new("Dialog"))
            .child(dialog_demo::DialogDemo::new())
            .child(DemoCaption::new("Pane — frame variants"))
            .child(pane_frames_demo::PaneFramesDemo::new(self.theme.clone()))
            .child(DemoCaption::new("Pane — in-pane info bar"))
            .child(pane_headers_demo::PaneHeadersDemo::new(self.theme.clone()))
            .child(DemoCaption::new("ScrollRegion"))
            .child(scroll_region_demo::ScrollRegionDemo::new())
            .child(DemoCaption::new("ScrollRegion — two-axis + scrollable surface"))
            .child(scroll_axes_demo::ScrollAxesDemo::new(self.theme.clone()))
            .child(DemoCaption::new("ScrollBar · BadgeButton"))
            .child(scrollbars_demo::ScrollbarsDemo::new())
            .child(DemoCaption::new("Chrome — ChromeRegion · DockFrame · ItemGroup · MarkerGroup · KeyHint · RailCell · Row"))
            .child(chrome_demo::ChromeDemo::new(self.theme.clone(), self.sidebar_mode, self.rail.clone(), self.attention))
            .child(DemoCaption::new("Described tree — left is data (heca-view), right is the same widgets by hand"))
            .child(described_demo::DescribedDemo::new(self.theme.clone()))
            .child(DemoCaption::new("CommandPalette — press Ctrl+K"))
    }
}

fn report_text(text: String) {
    println!("[showcase] input -> {text}");
}
