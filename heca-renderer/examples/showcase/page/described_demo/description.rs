use super::*;
use heca_view::build::{Parent as _, Style as _};

impl DescribedDemo {
    pub(super) fn description() -> build::Panel {
        // Written through the typed builders rather than as a bag of properties. The
        // difference is what does not compile: `Label::new(..).title(..)` is an error because a label
        // has no title, and `Separator::new().orientation(..)` will not take a misspelt word.
        //
        // They are namespaced because they deliberately share their names with the widgets they
        // describe — `build::Row` is the description, `Row` is the thing on screen.
        build::Panel::new()
            .title("DESCRIBED")
            .child(
                build::Row::new()
                    // Padding, like every other Row on this page. A row whose content reaches its own
                    // edges leaves the badge's glow halo (which paints outside its box, by design)
                    // crossing the hover pill's edge, and it reads as the badge overflowing.
                    .padding("2")
                    .on_press(
                        Intent::new("showcase.select").arg("id", PropValue::Text("nginx".into())),
                    )
                    // **A tooltip is a declaration, not a box around the row**. It is
                    // universal like `.key(..)`, so a described node says it exactly as its native twin
                    // below does — hover either and the same bubble appears, on the same side, after
                    // the same rest. There is no `WidgetId::Tooltip` to construct and anchor.
                    .tooltip("Running · 3 days")
                    .tooltip_side(heca_view::ViewTooltipSide::Bottom)
                    // **Where the letter goes is a declaration too**. A wide list row
                    // wants its cap on the right, where it does not sit on the row's own label — and
                    // until now saying so meant wrapping the row in a `KeyHint`, which a description
                    // cannot do. Press `prefix+/` and compare it with the native twin.
                    .hint_placement(heca_view::ViewHintPlacement::CenterRight)
                    .child(build::Label::new("nginx"))
                    .child(build::Badge::new("UP")),
            )
            .child(build::Separator::new())
            .child(build::Label::new("colour by token name").color("danger"))
            // **The two ways of not showing something**. Neither needs a wrapper on
            // either authoring path any more. The first keeps its box — the gap below the rule is it —
            // and the second is gone from the layout, so nothing marks where it was.
            .child(build::Label::new("ink hidden, box kept").visible(false))
            .child(build::Label::new("gone from the layout").hidden(true))
            // **Three kinds a described tree could not name before.** The spinner takes no properties
            // at all; the bar's fill eases toward whatever value it is given, so re-describing the tree
            // animates it; and the key glyph comes from the keyboard font, its own vocabulary, because
            // the pictogram set has no keys whatsoever.
            .child(
                build::HStack::new()
                    .gap("2")
                    .align(heca_view::ViewAlign::Center)
                    .child(build::Spinner::new())
                    .child(build::Progress::new().value(0.4))
                    .child(
                        build::NfIcon::new()
                            .glyph(heca_view::ViewNfGlyph::Command)
                            .size(14.0),
                    )
                    .child(build::Label::new("K")),
            )
            // **The pane header's own action row, described**. It shows icons, says
            // its words on hover, and collapses whatever does not fit into a ⋮ that runs the same
            // actions — none of which is written here. A plugin could only hand-build this before, and
            // would have got the collapse and the overflow menu approximately right.
            .child(
                build::ButtonGroup::new()
                    .display(heca_view::ViewDisplay::IconOnly)
                    .child(
                        build::Button::new()
                            .text("Close")
                            .icon(ViewGlyph::Close)
                            .on_press(Intent::new("showcase.close")),
                    )
                    .child(
                        build::Button::new()
                            .text("Split")
                            .icon(ViewGlyph::SquareSplitHorizontal)
                            .on_press(Intent::new("showcase.split")),
                    ),
            )
    }
}
