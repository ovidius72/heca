use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct DragDemo {}

impl heca_grid_ui::component::View for DragDemo {
    fn render(&self) -> impl Component {
        let last_drop = signal(String::from("drag a tab or an item"));
        let report = move |target: String| {
            move |ev: &mut heca_grid_ui::event::EventCx<'_>| {
                if let Some(d) = ev.event().drag() {
                    last_drop.set(format!("{} → {:?} {target}", d.item, d.side));
                }
            }
        };
        let tabs = Flex::row().gap(Spacing::S1).child(
            ["one", "two", "three"]
                .into_iter()
                .map(|name| {
                    let key = format!("tab:{name}");
                    Badge::new(name)
                        .key(key.clone())
                        .draggable_as("tab")
                        .accepts_beside(["tab"])
                        .on_drop(report(key))
                })
                .collect::<Vec<_>>(),
        );
        let items = Flex::column().gap(Spacing::S1).child(
            ["alpha", "beta", "gamma"]
                .into_iter()
                .map(|name| {
                    let key = format!("item:{name}");
                    Row::new()
                        .key(key.clone())
                        .draggable_as("item")
                        .accepts_beside(["item"])
                        .on_drop(report(key))
                        .child(Label::new(name))
                })
                .collect::<Vec<_>>(),
        );
        Card::new("DRAG ANYWHERE — not a sidebar")
            .child(tabs)
            .child(items)
            .child(Label::new(last_drop).muted(true).size(WidgetSize::Caption))
    }
}
