//! Filtering, selection and query history through SearchModel.

use super::view::Pick;
use super::*;

/// Identity in the displayed ranking, never an old position into new callbacks.
pub(super) struct Selection {
    id: Option<String>,
    label: String,
    scope: String,
}

impl CommandPalette {
    pub(super) fn selection(&self) -> Option<Selection> {
        if !self.is_open() {
            return None;
        }
        let index = self.selected_command.get_untracked()?;
        Some(Selection {
            id: self.commands.get(index)?.id.clone(),
            label: self.title_text.get(index)?.get_untracked(),
            scope: self.active().1,
        })
    }

    pub(super) fn restore_selection(&mut self, previous: Option<Selection>) {
        let Some(previous) = previous.filter(|old| old.scope == self.active().1) else {
            return;
        };
        let results = self.results();
        let mut matches = results.iter().enumerate().filter(|(_, row)| {
            let command = &self.commands[row.index];
            match &previous.id {
                Some(id) => command.id.as_ref() == Some(id),
                None => {
                    command.id.is_none()
                        && self.title_text[row.index].get_untracked() == previous.label
                }
            }
        });
        if let Some((at, _)) = matches.next()
            && matches.next().is_none()
        {
            self.selected = at;
        }
    }

    pub(super) fn restore_palette(&mut self, previous: &Self) {
        if !self.is_open() || !previous.is_open() {
            return;
        }
        self.applied_query = self.query_text();
        if self.applied_query == previous.applied_query {
            self.restore_selection(previous.selection());
        }
        self.sync_marks();
        self.sync_view();
    }

    pub(super) fn apply_query(&mut self, text: String) {
        if text == self.applied_query || !self.is_open() {
            return;
        }
        self.applied_query = text;
        if self
            .recalled
            .take()
            .is_some_and(|recalled| recalled == self.applied_query)
        {
            self.on_query_replaced();
        } else {
            self.on_query_changed();
        }
    }

    /// The current filtered + ranked results — **entirely the model's answer**.
    ///
    /// Matching, smart-case and the ranking by past use all live in
    /// [`search`](crate::search); this reads the order back. The one thing decided here is the
    /// block ordering, and only while nothing is typed: with an empty query every match scores the
    /// same and the caller's groups are the only context there is, but a typed query is better
    /// context than a group and dissolves it.
    pub(super) fn results(&self) -> Vec<Ranked> {
        let (_, scope, query) = self.active();
        // Only the active mode's commands are ranked, and the ids that come back are mapped to
        // indices into the **whole** list — the children, the marks and the measured heights are
        // all keyed by position in `commands`, so the filter must not renumber them.
        let of_mode: Vec<usize> = self
            .commands
            .iter()
            .enumerate()
            .filter(|(_, c)| self.in_mode(c, &scope))
            .map(|(i, _)| i)
            .collect();
        // Read each row's **live** text, not the label it was built with: a host may be following a
        // pane's process or a rename, and a list that shows one name while matching another is
        // worse than a stale one. The labels are short and there are a few hundred at most, so
        // materialising them per keystroke costs nothing measurable.
        // The description is matched too, but only in a mode that said so
        // ([`match_description_in`](Self::match_description_in)).
        let describes = self.describe_scopes.contains(&scope);
        let items: Vec<(Option<&str>, String, Option<&str>)> = of_mode
            .iter()
            .map(|&i| {
                (
                    self.commands[i].id.as_deref(),
                    self.commands[i]
                        .completion
                        .clone()
                        .unwrap_or_else(|| self.title_text[i].get_untracked()),
                    self.commands[i]
                        .description
                        .as_deref()
                        .filter(|_| describes),
                )
            })
            .collect();
        let mut out = self.search.with_scope(scope).rank_with_secondary(
            &items,
            &query,
            |(id, text, secondary)| (*id, text.as_str(), *secondary),
        );
        for r in &mut out {
            r.index = of_mode[r.index];
            if self.commands[r.index]
                .completion
                .as_ref()
                .is_some_and(|text| *text != self.title_text[r.index].get_untracked())
            {
                r.hits.clear();
            }
        }
        if query.is_empty() {
            // Stable, so the ranking inside each block survives.
            out.sort_by_key(|r| self.commands[r.index].group);
        }
        out.sort_by_key(|r| self.commands[r.index].fallback);
        out
    }

    /// Move the selection down (Ctrl+J / ↓), keeping it on-screen.
    pub fn select_next(&mut self) {
        let n = self.results().len();
        if n == 0 {
            return;
        }
        self.selected = (self.selected + 1).min(n - 1);
        self.sync_view();
    }

    /// Move the selection up (Ctrl+K / ↑).
    pub fn select_prev(&mut self) {
        self.selected = self.selected.saturating_sub(1);
        self.sync_view();
    }

    /// Run the selected command (fires its callback) and close.
    pub fn run_selected(&mut self) {
        let results = self.results();
        if let Some(m) = results.get(self.selected) {
            let cmd = &self.commands[m.index];
            // The query as typed and the command's identity — remembered only on a **run**. An
            // abandoned search is not a search anyone wants back, so `close()` records nothing.
            // **Without the sigil, into the active mode's scope**: the sigil selected which memory
            // this is, so storing it inside that memory would put it back in every recalled query.
            let (_, scope, query) = self.active();
            let id = cmd.id.clone();
            (cmd.on_run)();
            self.search
                .with_scope(scope)
                .record_run(&query, id.as_deref());
        }
        self.close();
    }

    /// **Put the view in step with the results and the selection** — the rows shown, in rank
    /// order, and which command is selected. The rows follow both by themselves: a row comes and
    /// goes with its command, restyles when the selection reaches or leaves it, and reflows its
    /// description while it is the selected one.
    pub(super) fn sync_view(&mut self) {
        let results = self.results();
        let generation = self.generation;
        let shown: Vec<(u64, usize)> = results.iter().map(|r| (generation, r.index)).collect();
        if self.shown.get_untracked() != shown {
            self.shown.set(shown);
        }
        let selected = results.get(self.selected).map(|r| r.index);
        if self.selected_command.get_untracked() != selected {
            self.selected_command.set(selected);
        }
        // The list's selection is the same row, by position: it draws it and brings it into view.
        let position = (!results.is_empty()).then_some(self.selected);
        if self.list_selected.get_untracked() != position {
            self.list_selected.set(position);
        }
    }

    /// Put the selection on the row that asked for it — **only while nothing is typed**.
    ///
    /// A query is better context than any default, so the first keystroke hands the lead back to
    /// the best match (`on_query_changed` resets to 0 and never calls this). Which makes it an
    /// open-time rule, the same shape as [`Command::group`]'s ordering.
    ///
    /// It runs after the results are known rather than over `commands`, because the row's
    /// *position* is what a selection is, and that position comes from the ranking.
    pub(super) fn sync_initial_selection(&mut self) {
        let (_, _, query) = self.active();
        if !query.is_empty() {
            return;
        }
        let results = self.results();
        let Some(at) = results
            .iter()
            .position(|m| self.commands[m.index].preselect)
        else {
            return;
        };
        // The preselected row can rank anywhere; the list brings it into view when it opens on it.
        self.selected = at;
    }

    /// Move the match marks onto the title labels that matched.
    pub(super) fn sync_marks(&mut self) {
        for signal in self
            .title_marks
            .iter()
            .chain(self.desc_marks.iter().flatten())
        {
            signal.set(Vec::new());
        }
        for m in self.results() {
            self.title_marks[m.index].set(m.hits.clone());
            if let Some(signal) = self.desc_marks[m.index] {
                signal.set(m.secondary_hits.clone());
            }
        }
    }

    /// Close it. The reset that closing means runs here and on the closing edge (`tick`), whichever
    /// way it closed.
    pub(super) fn close(&mut self) {
        self.open.set(false);
        self.reset();
    }

    /// **What closing means**: forget the query, the selection and which mode was announced.
    pub(super) fn reset(&mut self) {
        *self.entered.borrow_mut() = None;
        self.mode_enter
            .iter()
            .for_each(|enter| enter.announced.set(false));
        self.named_prefill = None;
        self.query.signal().set(String::new());
        self.applied_query.clear();
        self.selected = 0;
    }

    /// The user typed: reset the filter/selection, move the marks with it, and **leave the history
    /// walk** — the field is theirs again.
    ///
    /// It ends the walk in **every** mode, not just the active one: there is a single field, and
    /// typing a sigil switches mode with a keystroke — leaving the mode just left parked mid-walk
    /// would make its next `Ctrl+p` resume from the middle of its history.
    pub(super) fn on_query_changed(&mut self) {
        for scope in self.scopes() {
            self.search.with_scope(scope).query_changed();
        }
        self.on_query_replaced();
    }

    /// The query changed without the user typing it — a history recall. Everything
    /// [`on_query_changed`](Self::on_query_changed) does **except** ending the walk: resetting the
    /// cursor here would make a second step back start again from the newest entry, so walking the
    /// history would be impossible past its first step.
    pub(super) fn on_query_replaced(&mut self) {
        self.named_prefill = None;
        self.selected = 0;
        self.sync_marks();
        self.sync_view();
        self.announce_mode();
    }

    /// **A row the pointer moved onto is the selected one** — the list selected it by position.
    pub(super) fn follow_pointed(&mut self) {
        if let Some(at) = self.list_selected.get_untracked()
            && at != self.selected
        {
            self.selected = at;
            self.sync_view();
        }
    }

    /// **Run the row the pointer chose** since the last look. `true` when there was something to act on.
    pub(super) fn take_pick(&mut self) -> bool {
        let Some(pick) = self.picks.get_untracked() else {
            return false;
        };
        self.picks.set(None);
        let Pick::Choose(index) = pick;
        if let Some(at) = self.results().iter().position(|r| r.index == index) {
            self.selected = at;
            self.sync_view();
            self.run_selected();
        }
        true
    }
}
