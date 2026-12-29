//! **What a pane's header is built from, and how a pane is handed the facts it shows.**
//!
//! A header follows its own pane's facts. Only a change to the set of chips/buttons
//! changes the tree; each label follows its named chip's words independently.

use super::*;
use heca_grid_ui::builders::{BoundChildren, LiveValue};
use heca_reactive::{ReadSignal, SignalGet, SignalWith, create_memo};
use std::rc::Rc;

/// **Everything a pane's header is built from that does not change from frame to frame**, taken
/// when the pane is built.
///
/// It lives as long as the pane does, and a config reload rebuilds every pane (and with it this), so
/// nothing in it is refreshed per frame — **do not add a per-frame field**. What is true of the pane
/// right now travels beside it, as the [`PaneHeaderInput`] the pane is handed.
pub(crate) struct HeaderEnv {
    pub(crate) segment_names: Vec<String>,
    pub(crate) action_names: Vec<String>,
    pub(crate) chips: crate::chrome::panes::pane_items::PaneChips,
    pub(crate) buttons: crate::chrome::panes::pane_items::PaneButtons,
    pub(crate) programs: Rc<ProgramsConfig>,
    pub(crate) shortcuts: ActionShortcuts,
    pub(crate) catalog: crate::actions::ActionCatalog,
}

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
                    // The ordered segment names are part of pane_header_key.
                    // Until the shape changes, each label has a stable slot.
                    header_with_words(c, ctx, |index, item| {
                        let name = item.name.clone();
                        LiveValue::live(move || {
                            segments.with(|chips| {
                                chips
                                    .get(index)
                                    .filter(|c| c.name == name)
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

#[cfg(test)]
impl HeaderEnv {
    pub(crate) fn for_test() -> std::rc::Rc<Self> {
        std::rc::Rc::new(Self {
            segment_names: vec!["pane_name".into(), "location".into()],
            action_names: vec![],
            chips: Default::default(),
            buttons: Default::default(),
            programs: Default::default(),
            shortcuts: Default::default(),
            catalog: crate::actions::ActionCatalog::with_builtins(),
        })
    }
}
