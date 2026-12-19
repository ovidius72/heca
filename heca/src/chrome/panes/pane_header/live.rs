//! A header follows its own pane's facts. Only a change to the set of chips/buttons
//! changes the tree; each label follows its named chip's words independently.

use super::*;
use heca_grid_ui::builders::{BoundChildren, LiveValue};
use heca_reactive::{ReadSignal, SignalGet, SignalWith, create_memo};
use std::rc::Rc;

impl HeaderEnv {
    fn segments(&self, input: &PaneHeaderInput) -> Rc<[HeaderSegment]> {
        let facts = crate::chrome::panes::pane_items::PaneFacts::of(
            input.pane_id,
            &self.programs,
            &input.name,
            input.custom_name.as_deref(),
            input.runtime.as_ref(),
        );
        segment_items(&self.chips, &self.chips.shown(&self.segment_names), &facts).into()
    }

    fn with_content<R>(
        &self,
        input: &PaneHeaderInput,
        segments: Rc<[HeaderSegment]>,
        f: impl FnOnce(&PaneHeaderContent) -> R,
    ) -> R {
        f(&PaneHeaderContent {
            segments,
            actions: &self.buttons.shown(&self.action_names),
            ws_idx: input.ws_idx,
            col_idx: input.col_idx,
            zoomed: input.zoomed,
            floating: input.floating,
            shortcuts: &self.shortcuts,
            catalog: &self.catalog,
        })
    }

    pub(crate) fn live(
        self: &Rc<Self>,
        meta: ReadSignal<PaneHeaderInput>,
        runtime: impl Fn() -> crate::chrome::PanePresentation + 'static,
    ) -> Flex {
        let env = self.clone();
        let projection = create_memo(move |_| {
            meta.try_get().map(|mut input| {
                input.runtime = Some(runtime());
                let segments = env.segments(&input);
                (input, segments)
            })
        });
        let segments = create_memo(move |_| {
            projection.with(|p| {
                p.as_ref()
                    .map(|(_, chips)| chips.clone())
                    .unwrap_or_default()
            })
        });
        let env = self.clone();
        let shape = create_memo(move |_| {
            projection.with(|p| {
                p.as_ref()
                    .map(|(i, chips)| env.with_content(i, chips.clone(), pane_header_key))
            })
        });
        let env = self.clone();
        Flex::column().child(BoundChildren::new(
            move || shape.get().into_iter().collect(),
            move |_| {
                let (input, chips) = projection
                    .get_untracked()
                    .expect("a shown header has pane facts");
                let ctx = PaneHeaderCtx {
                    pane_id: input.pane_id,
                    ws_idx: input.ws_idx,
                    col_idx: input.col_idx,
                };
                Flex::column().child(env.with_content(&input, chips, |c| {
                    header_with_words(c, ctx, |item| {
                        let name = item.name.clone();
                        LiveValue::live(move || {
                            segments.with(|chips| {
                                chips
                                    .iter()
                                    .find(|c| c.name == name)
                                    .map(|c| c.chip.text.clone())
                                    .unwrap_or_default()
                            })
                        })
                    })
                }))
            },
        ))
    }
}
