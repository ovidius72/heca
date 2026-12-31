use super::*;
mod indicator_swatch;
use indicator_swatch::IndicatorSwatch;
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct MarkerDemo {
    rail: DemoRail,
    nav: Signal<Option<NavExample>>,
}

impl heca_grid_ui::component::View for MarkerDemo {
    fn render(&self) -> impl Component {
        let nav = self.nav;
        let [a, b, c, ..] = self.rail.hints;
        Flex::column()
            .gap(Spacing::S2)
            .child(
                Label::new("MARKER GROUP")
                    .content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
            .child(
                // Wide rows wrapped in KeyHint with `Right`: the pick keycap
                // pins to the right edge (vs the rail's `Center`) so the row label
                // stays readable, and the wrapper, with no box of its own, lets each row
                // fill the column width. Driven by the same `p` pick as the rail.
                MarkerGroup::new()
                    .current(true)
                    .gap(Spacing::S1)
                    .key("col:900")
                    .draggable()
                    .drop_target()
                    .child(
                        KeyHint::new()
                            .child(Row::new().padding(Spacing::S2).child(Label::new("pane A")))
                            .hint(a)
                            .hint_position(HintPosition::Right),
                    )
                    .child(
                        KeyHint::new()
                            .child(
                                Row::new()
                                    .padding(Spacing::S2)
                                    .nav_selected(move || nav.get() == Some(NavExample::Pane))
                                    .on_click(move |_| nav.set(Some(NavExample::Pane)))
                                    .child(Label::new("pane B")),
                            )
                            .hint(b)
                            .hint_position(HintPosition::Right),
                    ),
            )
            .child(
                MarkerGroup::new()
                    .nav_selected(move || nav.get() == Some(NavExample::Column))
                    .on_click(move |_| nav.set(Some(NavExample::Column)))
                    .gap(Spacing::S1)
                    .key("col:901")
                    .draggable()
                    .drop_target()
                    .child(
                        // `.hint_tone(Tone::Warning)` tints the keycap differently — the
                        // app uses this so a "move → workspace" pick reads distinctly
                        // from a pane pick.
                        KeyHint::new()
                            .child(Row::new().padding(Spacing::S2).child(Label::new("pane C")))
                            .hint(c)
                            .hint_tone(Tone::Warning)
                            .hint_position(HintPosition::Right),
                    ),
            )
            // The two drop visuals the framework draws: a MOVE inserts (line on an edge);
            // a SWAP exchanges the whole item (double frame, no before/after).
            .child(
                Label::new("DROP INDICATORS")
                    .content_tone(Tone::Muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
            .child(
                Flex::row()
                    .gap(Spacing::S3)
                    .child(
                        Flex::column()
                            .gap(Spacing::S1)
                            .child(
                                IndicatorSwatch::new(false)
                                    .padding_x(Spacing::S6)
                                    .padding_y(Spacing::S3),
                            )
                            .child(
                                Label::new("move")
                                    .content_tone(Tone::Muted)
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            ),
                    )
                    .child(
                        Flex::column()
                            .gap(Spacing::S1)
                            .child(
                                IndicatorSwatch::new(true)
                                    .padding_x(Spacing::S6)
                                    .padding_y(Spacing::S3),
                            )
                            .child(
                                Label::new("swap (Shift)")
                                    .content_tone(Tone::Muted)
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            ),
                    ),
            )
    }
}
