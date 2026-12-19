//! The **command palette** — every registered action, searchable, from one key.
//!
//! The palette is not a second action system: it is a *view* of the one
//! [`ActionCatalog`](crate::actions::ActionCatalog), rendered by the library's
//! [`CommandPalette`] widget and dispatched through the one door
//! ([`dispatch_intent`]). Everything an entry shows — icon, label, description, shortcut — is read
//! from the action's metadata, so a rebind, a new plugin action or a relabelled built-in reaches the
//! palette without a line being written here.
//!
//! **What it lists: everything registered.** Registration follows mounting, so an action belonging
//! to a component that is not mounted does not exist to be listed — no filter, it falls out. A
//! mounted-but-unfocused component's actions are shown, scoped by their component's title
//! (`"Workspaces › Delete Row"`), and choosing one **focuses that component and then performs**,
//! which is exactly what [`ActionPolicy::ContainerFocused`](crate::app::interaction::ActionPolicy)
//! requires — the precedent being `FocusPaneThenAction`, which pane-header buttons have used for the
//! same problem all along.
//!
//! It uses the same layer lifecycle as the app's other list overlays:
//! a widget pushed as an `Overlay`-band layer whose chosen entry comes back as a `SubmitOverlay`
//! resolved by the overlay host, so the entry's intent is policy-routed and confirm-gated like any
//! other dispatch.

use heca_grid_ui::builders::PresenceExt;
use heca_grid_ui::widgets::{Command, CommandPalette, Glyph};
use heca_reactive::SignalGet;

use crate::app::interaction::{InteractionIntent, InteractionSource, dispatch_intent};
use crate::app_state::AppState;
use crate::chrome::{ChromeIntentEmitter, LayerKind, ModalResult, OverlayId};
use crate::chrome::{Intent, PropValue};
use crate::input::WmAction;

mod actions;
mod arguments;
mod lists;
mod model;
mod modes;
mod notifications;
mod servers;
mod sessions;
mod targets;
mod windows;
pub(crate) use arguments::{ask_action_arguments, palette_arguments_given};
pub use lists::{IntoPaletteItems, PaletteItem, PaletteList, PaletteRow};
pub(crate) use modes::MODE_NOTIFICATION;
pub(crate) use sessions::open_session_folder;

use crate::chrome::{ActionShortcuts, home_relative_path, pane_info_view};
use actions::{entries, group_of};
pub(crate) use model::OpenPalette;
use model::{OwnerInfo, PaletteEntry};
use targets::{column_entries, pane_entries, workspace_entries};

/// Which component owns each declared action right now, and where it would land.
///
/// The owner *kind* is on the action's metadata (stamped at registration); the **placement** is
/// decided here, per open, by `owning_mount` — the same rule a click inside the component and an
/// RPC line without `--dock` use. An action whose component has since unmounted resolves to nothing
/// and is simply not offered.
pub(crate) fn owners(state: &AppState) -> std::collections::HashMap<String, OwnerInfo> {
    let focused = crate::app::tree_focus::focused_dock(state);
    state
        .action_catalog
        .all()
        .filter(|meta| meta.owner.is_some())
        .filter_map(|meta| {
            let mount = crate::providers::owning_mount(state, &meta.name)?;
            let title = state.chrome_host.provider(&mount)?.title().to_string();
            Some((
                meta.name.clone(),
                OwnerInfo {
                    focused: focused.as_deref() == Some(mount.as_str()),
                    mount,
                    title,
                },
            ))
        })
        .collect()
}

/// **A palette prepared by its caller** (an action's arguments, a folder), built on the query.
pub(crate) type PreparedPalette = Box<dyn FnOnce(heca_reactive::Signal<String>) -> CommandPalette>;

/// Open the command palette, optionally in a mode and/or with a query already typed.
///
/// The two **compose into one prefilled query** — `mode=pane, query="nvim"` is `"@nvim"` — because
/// the sigil is the mode selector. The widget resolves the name from its own mode table.
/// A prepared palette supplies different content through the same presentation and dismissal path;
/// it is built on the palette's query, so its rows can follow what is typed.
pub(crate) fn open_command_palette(
    state: &mut AppState,
    mode: Option<&str>,
    query: Option<&str>,
    custom: Option<PreparedPalette>,
) -> OverlayId {
    let id = OverlayId(state.layers.reserve_id());
    // **The query, the host's** — the palette types into it, the placeholder reads it, and a later
    // answer that replaces the palette carries what was typed.
    let typed = heca_reactive::signal(String::new());
    let source = InteractionSource::Keyboard;

    let emit = ChromeIntentEmitter::new(&state.event_proxy, source);

    // **The notifications list is the server's, and is asked for every time its mode is entered.**
    // An answer is held by the client until the palette it was asked for is built, and read here
    // once: a palette built from it already has what it asked for, any other palette's notifications
    // mode starts empty and fills when the request it makes on entering comes back.
    let answered = custom
        .is_none()
        .then(|| state.client.notification_history.take())
        .flatten();
    // A palette already up, entered the mode itself (typed `!`) and asked: the answer **replaces**
    // it, with whatever was typed meanwhile.
    let replaced = answered.as_ref().and_then(|_| {
        state
            .open_palette
            .take()
            .filter(|up| up.open.get_untracked())
    });
    // What was typed is carried over only if it was typed in the notifications mode; a palette that
    // was in some other mode when the answer came (the key was pressed over it) opens in the mode.
    let sigil = lists::find(modes::MODE_NOTIFICATION).and_then(|list| list.sigil);
    let carried = replaced
        .as_ref()
        .map(|up| up.query.get_untracked())
        .filter(|typed| typed.chars().next() == sigil);
    if let Some(up) = &replaced {
        up.id.closer(&emit)();
    }

    let (palette, rows) = if let Some(prepare) = custom {
        (prepare(typed).query(typed), Vec::new())
    } else {
        standard_palette(state, id, &emit, answered, typed)
    };
    let palette = match carried {
        Some(typed) => palette.query(typed),
        None => palette.query_in(mode, query.unwrap_or_default()),
    };
    // Up from the start; the widget writes this `false` when it closes itself.
    let open = heca_reactive::signal(true);
    let palette = palette.default_open(true).open(open).panel_size(
        match state.settings.command_palette_size {
            heca_config::settings::PaletteSize::Small => heca_grid_ui::WidgetSize::Small,
            heca_config::settings::PaletteSize::Normal => heca_grid_ui::WidgetSize::Normal,
            heca_config::settings::PaletteSize::Large => heca_grid_ui::WidgetSize::Large,
        },
    );

    // The widget closes **itself** — on Esc, on a click outside, and after running a command — by
    // flipping its own open signal. That flip is the one dismissal there is, so the layer is popped
    // when the palette says it closed (`on_close`) rather than from three separate callbacks.
    // `resolve` is double-resolve safe, so
    // the close that follows a chosen command is a no-op after the `SubmitOverlay` already popped it.
    state.open_palette = Some(OpenPalette {
        id,
        query: typed,
        open,
    });
    let palette = palette.on_close(id.closer(&emit));

    // Modal + covering: an open palette captures the keyboard for the whole viewport (that is how
    // typing reaches its query line through the widget-keymap path) and nothing behind it should be
    // acted on — `Domain::Overlay` says so for policy, `lock` is the fact it reads.
    let parent = state.layers.current();
    state.layers.insert(
        id.0,
        parent,
        LayerKind::OnDemand,
        heca_grid_ui::WidgetModel::new(palette),
        state.window_root.tree_mut(),
    );

    state
        .overlays
        .on_resolve(id, move |state, registry, result| {
            if let ModalResult::Action { id: chosen, .. } = result
                && let Some(entry) = rows.iter().find(|e| e.id == chosen)
                && let Some(intent) = &entry.intent
            {
                let _ = dispatch_intent(state, registry, source, intent.clone());
            }
            // Dynamic and fixed rows persist through the same search-store revision check.
            crate::search_state::persist_if_changed(state);
        });
    state.needs_redraw = true;
    id
}

fn standard_palette(
    state: &AppState,
    id: OverlayId,
    emit: &ChromeIntentEmitter,
    answered: Option<Vec<crate::notification::NotificationRecord>>,
    query: heca_reactive::Signal<String>,
) -> (CommandPalette, Vec<PaletteEntry>) {
    let owners = owners(state);
    let palette = CommandPalette::new()
        .query(query)
        .placeholder(DEFAULT_PLACEHOLDER)
        .search(search_model(
            state,
            modes::MODE_COMMAND,
            state.settings.search_case,
        ));
    // **Whose sessions these are**: the session list says which server it lists — the one this
    // window is on — while nothing is typed. Said each time the palette opens, so the words follow
    // a configuration reload.
    lists::PaletteList::new(modes::MODE_SESSION).placeholder(
        state
            .settings
            .session_text
            .sessions_of_server
            .replace("{server}", &crate::server::socket::registry::own_name()),
    );
    let session_rows = sessions::entries(
        &state.client.sessions,
        &state.client.session,
        &state.settings.session_text,
        &state.action_catalog,
    );
    let server_rows = servers::entries(&state.client.servers, &state.action_catalog);
    let follow_rows = windows::entries(
        &state.windows,
        state.client.client_id,
        state.client.following(),
        &state.settings.session_text.stop_following,
    );
    let notification_rows =
        notifications::entries(answered.as_deref().unwrap_or_default(), unix_now());
    // **What `render_item` makes of a row** — heca's lists and an extension's alike.
    let realize = {
        let theme = crate::chrome::chrome_gui_theme(state);
        let sink = emit.intent_sink();
        std::rc::Rc::new(move |node: &heca_view::ViewNode| {
            crate::chrome::realize(node, &theme, &sink, &mut Default::default()).ok()
        }) as lists::Realize
    };
    // A session row says which session it stands for, for an extension adding to it.
    let sessions: std::collections::HashMap<String, crate::entry::service::SessionEntry> = state
        .client
        .sessions
        .iter()
        .filter_map(|info| {
            Some((
                format!("session:{}", info.id.0),
                crate::entry::service::SessionEntry::of(info)?,
            ))
        })
        .collect();
    let sources = modes::RowSources {
        sessions: &session_rows,
        servers: &server_rows,
        follow: &follow_rows,
        notifications: &notification_rows,
        catalog: &state.action_catalog,
        owners: &owners,
        shortcuts: &state.action_shortcuts,
        layout: state.layout(),
        programs: &state.client.programs,
        panes: &state.chrome_state.panes,
        add_process_name: state.settings.pane_renamed_add_process_name,
        last_focused: state.last_focused,
        last_visited: state
            .last_visited_ws
            .and_then(|ws| state.session.index_of(ws)),
    };
    let enter = entering(emit, answered.is_some());
    let label_of = live_label(
        &state.chrome_state.panes,
        &state.client.programs,
        state.settings.pane_renamed_add_process_name,
    );
    let command = |row: &PaletteEntry, list: &str| {
        let command = with_row_actions(
            row_command(
                row,
                label_of(row),
                group_of(row, &owners),
                id.submitter(row.id.clone(), emit),
            ),
            row,
            emit,
            id.closer(emit),
        );
        let item = lists::PaletteItem::of_entry(row.clone(), sessions.get(&row.id).cloned());
        let rendered = lists::rendered(list, item, realize.clone());
        let command = match rendered.trailing {
            Some(make) => command.trailing(move || make()),
            None => command,
        };
        match rendered.custom {
            Some(make) => command.content(move || make()),
            None => command,
        }
    };
    let (palette, rows) = modes::populate(palette, &sources, &command, enter);
    (with_placeholders(palette, query), rows)
}

/// **The empty field says what the list shown is for** — a list's `placeholder` while its sigil
/// leads the query, the palette's own otherwise.
fn with_placeholders(
    palette: CommandPalette,
    query: heca_reactive::Signal<String>,
) -> CommandPalette {
    let own: Vec<(char, String)> = lists::declared()
        .into_iter()
        .filter_map(|list| Some((list.sigil?, list.placeholder?)))
        .collect();
    if own.is_empty() {
        return palette;
    }
    palette.placeholder(move || {
        let first = query.get().chars().next();
        own.iter()
            .find(|(sigil, _)| Some(*sigil) == first)
            .map_or_else(|| DEFAULT_PLACEHOLDER.to_string(), |(_, text)| text.clone())
    })
}

/// What the empty field says outside any list that names its own.
const DEFAULT_PLACEHOLDER: &str = "Type a command…";

/// **The title a row shows — and a pane row's follows its pane.** The chrome store mirrors each
/// pane's `program` and `custom_name` as signals, so a pane row's title is worked out from them:
/// rename a pane or start `nvim` in it and the row renames itself in place, is found by its new
/// name, and nothing is rebuilt. Every other row shows its label as it is.
pub(super) fn live_label(
    panes: &crate::chrome::PaneRuntimeStore,
    programs: &std::rc::Rc<heca_config::programs::ProgramsConfig>,
    add_process_name: bool,
) -> impl Fn(&PaletteEntry) -> heca_grid_ui::builders::LiveValue<String> + use<> {
    use heca_grid_ui::builders::IntoLive;
    let panes = panes.clone();
    let programs = programs.clone();
    move |row: &PaletteEntry| {
        let signals = row
            .pane
            .and_then(|pane| panes.with(pane, |signals| signals.copied()));
        let Some(signals) = signals else {
            return row.label.clone().into_live();
        };
        let programs = programs.clone();
        (move || {
            let runtime = signals.presentation();
            pane_info_view(
                &programs,
                "",
                signals.custom_name.get().as_deref(),
                Some(&runtime),
                add_process_name,
            )
            .label()
        })
        .into_live()
    }
}

/// What the palette shows for one row, whichever mode it is in — the one place a [`PaletteEntry`]
/// becomes a [`Command`]. `on_run` is what choosing it does.
fn row_command(
    row: &PaletteEntry,
    label: heca_grid_ui::builders::LiveValue<String>,
    group: u16,
    on_run: impl Fn() + 'static,
) -> Command {
    let mut command = Command::new(label, on_run)
        .group(group)
        .current(row.current)
        .preselect(row.preselect)
        .description(row.description.clone());
    if row.description_path {
        command = command.path(row.description.clone());
    }
    if let Some(detail) = &row.detail {
        command = command.detail(detail.clone());
    }
    // Rank against the stable choice identity, not the row's presentation id.
    if let Some(rank_id) = &row.rank_id {
        command = command.id(rank_id.clone());
    }
    if let Some(glyph) = row.icon {
        command = command.icon(glyph);
    }
    for chord in &row.shortcuts {
        command = command.keys(crate::shortcut::chord_caps(chord));
    }
    command
}

/// **A row's own actions, as its menu** — the ⋯, the right-click and `prefix+F10` on the row (the
/// palette draws and opens it; see `Command::context_menu`). Choosing an entry closes the palette,
/// as choosing the row does — what it opens (a rename dialog, a confirmation) comes up over the
/// window, not over a list that no longer says the truth — then fires its intent through the
/// window's one dispatch door, so a Delete here is confirmed like `delete_session` from a key or
/// RPC. A row with none is left as it is.
fn with_row_actions(
    command: Command,
    row: &PaletteEntry,
    emit: &ChromeIntentEmitter,
    close: impl Fn() + Clone + 'static,
) -> Command {
    use heca_grid_ui::widgets::{ContextMenu, Menu, MenuItem};
    if row.actions.is_empty() {
        return command;
    }
    let mut menu = Menu::new(row.label.clone(), String::new());
    for action in &row.actions {
        let (emit, intent, close) = (emit.clone(), action.intent.clone(), close.clone());
        menu = menu.child(
            MenuItem::new()
                .label(action.label.clone())
                .danger(action.danger)
                .on_click(move || {
                    close();
                    emit.fire(intent.clone());
                }),
        );
    }
    command.context_menu(ContextMenu::new(row.id.clone()).child(menu))
}

/// What a palette runs when a mode with an `on_enter` action is entered: fire that action.
///
/// `answered` is true for a palette built from the answer to that very question: entering its mode
/// the first time must not ask again, or the answer would replace itself for ever. Every later
/// entry — leaving the mode and typing its sigil again — asks.
fn entering(emit: &ChromeIntentEmitter, answered: bool) -> impl Fn(WmAction) -> Box<dyn Fn()> {
    let emit = emit.clone();
    let asked = std::rc::Rc::new(std::cell::Cell::new(answered));
    move |action| {
        let (emit, asked) = (emit.clone(), asked.clone());
        Box::new(move || {
            if !asked.replace(false) {
                emit.fire(InteractionIntent::ActivateAction(action.clone()));
            }
        })
    }
}

/// The wall clock in whole seconds since the Unix epoch — what a notification's raised time is
/// measured against.
fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn search_model(
    state: &AppState,
    scope: &str,
    case: heca_config::settings::SearchCase,
) -> heca_grid_ui::search::SearchModel {
    use heca_grid_ui::search::MatchCase;
    heca_grid_ui::search::SearchModel::new(scope, state.search_store.clone()).case(match case {
        heca_config::settings::SearchCase::Smart => MatchCase::Smart,
        heca_config::settings::SearchCase::Sensitive => MatchCase::Sensitive,
        heca_config::settings::SearchCase::Insensitive => MatchCase::Insensitive,
    })
}

#[cfg(test)]
mod search_tests;
#[cfg(test)]
mod tests;
