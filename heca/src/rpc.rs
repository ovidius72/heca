//! **The RPC: an action by its catalog name.**
//!
//! One map. Every action — built-in, a component's, a plugin's — is registered once in the
//! [`ActionCatalog`](crate::actions::ActionCatalog), and that is the only place the RPC looks a
//! name up. A line is the action's name and its arguments:
//!
//! ```text
//! split_horizontal
//! focus_pane 42                      positional, in the order the action declares its args
//! place_pane 5 0 1 pane_idx=0        or by name, in any order
//! docker.stop_selected --dock docker.right
//! ```
//!
//! The line becomes an [`Intent`](crate::chrome::Intent) — exactly what a plugin, a key binding or
//! a menu entry hands the dispatcher — so the RPC reaches every action the moment it is
//! registered, and nothing here has to be written for a new one. It used to keep its own list of
//! 94 hand-written commands, each with its own spelling and argument parsing, beside the catalog.
//!
//! A value with a space, a quote or a Windows path is written in quotes —
//! `rename_session_to session=demo name="my work"`. How a line is cut into words, and how a
//! script's arguments are written as a line, is [`line`](mod@line)'s and nobody else's; its module doc is
//! the syntax: quotes, escapes, which `name=` is a name, and what is refused.

pub mod line;

/// Errors from reading or running an RPC line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RpcError {
    UnknownCommand(String),
    MissingArgument {
        cmd: String,
        arg: String,
    },
    /// More positional values than the action declares arguments.
    UnexpectedArgument {
        cmd: String,
        value: String,
    },
    /// The app is not yet initialized (no state available).
    NotInitialized,
    /// The action exists but its [`ActionPolicy`](crate::app::interaction::ActionPolicy) does not
    /// permit it in the current domain — a `TiledOnly` call while a float owns the screen, a
    /// component's cursor verb while its dock is not being driven.
    Blocked(String),
    /// Declared, but nothing here can run it: its component is not mounted, or it belongs to a
    /// plugin across a boundary that does not exist yet. **Not** silent success.
    NotRunnable(String),
    /// Called without the arguments it declares as required — `describe-action <name>` lists them.
    MissingArgs(String),
    /// Called with arguments that do not fit what the action declares — one it does not take, a
    /// required one left out, a value of the wrong kind. Each problem is named, in a stable order.
    WrongArgs {
        name: String,
        problems: Vec<String>,
    },
    /// The action ran, but its owner rejected the requested operation.
    Failed(String),
    /// The line itself could not be read (an open quote, a stray line break). Nothing ran.
    BadLine(line::LineError),
    /// A service's action policy said this requester may not run it, and why. Nothing ran.
    Denied(String),
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RpcError::UnknownCommand(cmd) => write!(f, "unknown command: {cmd}"),
            RpcError::MissingArgument { cmd, arg } => {
                write!(f, "command '{cmd}' missing argument: {arg}")
            }
            RpcError::UnexpectedArgument { cmd, value } => write!(
                f,
                "command '{cmd}' takes no more arguments, got: {value} — see 'describe-action {cmd}'"
            ),
            RpcError::Blocked(name) => {
                write!(f, "action '{name}' is not allowed right now")
            }
            RpcError::NotRunnable(name) => {
                write!(
                    f,
                    "action '{name}' has no runnable owner (component not mounted?)"
                )
            }
            RpcError::MissingArgs(name) => write!(
                f,
                "action '{name}' needs arguments it was not given — see 'describe-action {name}'"
            ),
            RpcError::WrongArgs { name, problems } => write!(
                f,
                "action '{name}': {} — see 'describe-action {name}'",
                problems.join("; ")
            ),
            RpcError::NotInitialized => write!(f, "app not initialized"),
            RpcError::Failed(message) => write!(f, "{message}"),
            RpcError::BadLine(error) => write!(f, "cannot read the line: {error}"),
            RpcError::Denied(reason) => write!(f, "not permitted: {reason}"),
        }
    }
}

impl std::error::Error for RpcError {}

impl From<line::LineError> for RpcError {
    fn from(error: line::LineError) -> Self {
        RpcError::BadLine(error)
    }
}

/// **Action introspection** (action-task-C): answer a metadata *query* against the runtime
/// [`ActionCatalog`](crate::actions::ActionCatalog), returning JSON. `None` if `input` is not an
/// introspection command (the caller then runs it as an action, [`parse_rpc`]).
///
/// This is a separate path from [`parse_rpc`] because a query returns **data**, not an action to
/// run. Two commands:
///   list-actions            → JSON array of every action's metadata (built-in AND plugin)
///   `describe-action <name>`  → JSON of one action, or an error if the name is unknown
pub fn introspect(
    catalog: &crate::actions::ActionCatalog,
    input: &str,
) -> Option<Result<String, RpcError>> {
    let (query, mut words) = query_of(input)?;
    Some(match query {
        LIST_ACTIONS => to_json(&catalog.describe_all(), query),
        _ => match words.next().map(|word| word.arg.text()) {
            Some(name) => match catalog.describe(&name) {
                Some(info) => to_json(&info, query),
                None => Err(RpcError::UnknownCommand(format!(
                    "describe-action: unknown action '{name}'"
                ))),
            },
            None => Err(RpcError::MissingArgument {
                cmd: "describe-action".to_string(),
                arg: "name".to_string(),
            }),
        },
    })
}

const LIST_ACTIONS: &str = "list-actions";
const DESCRIBE_ACTION: &str = "describe-action";

/// Whether `input` is a query ([`introspect`]) and not an action — read the same way `introspect`
/// reads it, so the two can never disagree about what is one.
pub(crate) fn is_query(input: &str) -> bool {
    query_of(input).is_some()
}

/// Which query `input` is, and the words after its name. A line that cannot be read is no query:
/// it goes on to [`parse_rpc`], which says why.
fn query_of(input: &str) -> Option<(&'static str, std::vec::IntoIter<line::Word>)> {
    let mut words = line::tokenize(input).ok()?.into_iter();
    let name = words.next()?.arg.text().to_lowercase();
    let query = [LIST_ACTIONS, DESCRIBE_ACTION]
        .into_iter()
        .find(|query| *query == name)?;
    Some((query, words))
}

fn to_json<T: serde::Serialize>(value: &T, cmd: &str) -> Result<String, RpcError> {
    serde_json::to_string(value).map_err(|e| RpcError::UnknownCommand(format!("{cmd}: {e}")))
}

/// One RPC line, read but not yet matched to an action: `name [--dock <id>] [value …] [key=value …]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcCall {
    /// The action's catalog name.
    pub action: String,
    /// Values given without a name, in order — named by [`into_intent`](Self::into_intent) from
    /// the action's declared arguments.
    pub positional: Vec<String>,
    /// `key=value` arguments, in the order written.
    pub named: Vec<(String, String)>,
    /// `--dock <id>`: **which placement** the call is aimed at. Not an argument —
    /// it never reaches the action. Without it the host resolves the owner itself (`owning_mount`).
    pub dock: Option<String>,
}

/// Read one RPC line. Knows nothing about any action: which names exist and what they take is the
/// catalog's, asked by [`RpcCall::into_intent`]. How the line is cut into words is [`line`](mod@line)'s.
pub fn parse_rpc(input: &str) -> Result<RpcCall, RpcError> {
    let mut words = line::tokenize(input)?.into_iter();
    let action = words
        .next()
        .ok_or_else(|| RpcError::UnknownCommand("<empty>".to_string()))?
        .arg
        .text();
    let mut call = RpcCall {
        action,
        positional: Vec::new(),
        named: Vec::new(),
        dock: None,
    };
    while let Some(word) = words.next() {
        if word.is_dock_flag() {
            let id = words.next().ok_or_else(|| RpcError::MissingArgument {
                cmd: call.action.clone(),
                arg: "--dock <id>".to_string(),
            })?;
            call.dock = Some(id.arg.text());
        } else {
            match word.arg {
                line::Arg::Named { name, value } => call.named.push((name, value)),
                line::Arg::Positional(value) => call.positional.push(value),
            }
        }
    }
    Ok(call)
}

pub(crate) fn validate_native_call(
    catalog: &crate::actions::ActionCatalog,
    intent: &crate::chrome::Intent,
) -> Result<(), RpcError> {
    catalog
        .prepare_call(intent)
        .map(|_| ())
        .map_err(|reason| RpcError::WrongArgs {
            name: intent.action.clone(),
            problems: vec![reason],
        })
}

impl RpcCall {
    /// The [`Intent`](crate::chrome::Intent) this call means, named against the `catalog` — the
    /// same map every other caller of an action uses. Positional values take the action's declared
    /// argument names in order; whether the arguments are right is then judged on dispatch, as for
    /// any caller.
    pub fn into_intent(
        self,
        catalog: &crate::actions::ActionCatalog,
    ) -> Result<(crate::chrome::Intent, Option<String>), RpcError> {
        let meta = catalog
            .find(&self.action)
            .ok_or_else(|| RpcError::UnknownCommand(self.action.clone()))?;
        if self.dock.is_some() && !catalog.accepts_dock(&self.action) {
            return Err(RpcError::NotRunnable(self.action));
        }
        if let Some(extra) = self.positional.get(meta.args.len()) {
            return Err(RpcError::UnexpectedArgument {
                cmd: self.action,
                value: extra.clone(),
            });
        }
        let names = meta.args.iter().map(|a| a.name.clone());
        let mut intent = crate::chrome::Intent::new(&self.action).args(
            names
                .zip(self.positional)
                .chain(self.named)
                .map(|(key, value)| (key, crate::chrome::PropValue::Text(value))),
        );
        // A script writes every value as text; the action reads it as the type it declared.
        intent.args = meta.typed_args(intent.args);
        validate_native_call(catalog, &intent)?;
        Ok((intent, self.dock))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::ActionCatalog;
    use crate::chrome::PropValue;

    /// A script writes numbers as text; the action gets the number it declared.
    #[test]
    fn a_scripts_number_arrives_as_a_number() {
        let (intent, _) = intent_of("scroll_to_offset 5").unwrap();
        assert_eq!(intent.args.get("rows"), Some(&PropValue::Int(5)));
        let (intent, _) = intent_of("toggle_workspace_collapsed ws_idx=2").unwrap();
        assert_eq!(intent.args.get("ws_idx"), Some(&PropValue::Int(2)));
    }

    fn intent_of(line: &str) -> Result<(crate::chrome::Intent, Option<String>), RpcError> {
        parse_rpc(line)?.into_intent(&ActionCatalog::with_builtins())
    }

    #[test]
    fn search_calls_distinguish_omission_empty_text_and_errors() {
        let catalog = ActionCatalog::with_builtins();
        for name in ["clear_search_history", "clear_search_ranking"] {
            let meta = catalog.find(name).unwrap();
            assert_eq!(meta.policy, crate::app::interaction::ActionPolicy::Global);
            assert_eq!(
                crate::actions::builtin_side(name),
                Some(crate::actions::Side::Client)
            );
            assert_eq!(crate::actions::builtin_args(name).unwrap(), meta.args);
            assert_eq!(meta.category, crate::actions::ActionCategory::Chrome);
            assert!(meta.confirm.is_none() && catalog.is_builtin(name));
            assert!(crate::input::resolve_action(name, &Default::default()).is_none());
            for (suffix, scope) in [
                ("", None),
                (" scope=\"\"", Some("")),
                (" commands", Some("commands")),
            ] {
                let (call, _) = intent_of(&format!("{name}{suffix}")).unwrap();
                let checked = crate::args::CheckedArgs::new(&meta.args, &call.args).unwrap();
                assert_eq!(checked.optional_text("scope").unwrap(), scope);
            }
            // A misspelt name costs only itself, as on every other action.
            let (call, _) = intent_of(&format!("{name} scpoe=commands")).unwrap();
            assert!(catalog.prepare_call(&call).unwrap().is_native());
            let checked = crate::args::CheckedArgs::new(&meta.args, &call.args).unwrap();
            assert_eq!(checked.optional_text("scope").unwrap(), None);
            for bad in [
                PropValue::Int(1),
                PropValue::Bool(false),
                PropValue::Map(Default::default()),
            ] {
                let call = crate::chrome::Intent::new(name).arg("scope", bad);
                assert!(catalog.prepare_call(&call).unwrap_err().contains("scope"));
            }
        }
    }

    /// The value given for `key`, written out — a number arrives as one (`typed_args`), a word as
    /// text.
    fn arg(intent: &crate::chrome::Intent, key: &str) -> Option<String> {
        intent.args.get(key).map(|value| match value {
            PropValue::Int(n) => n.to_string(),
            PropValue::Float(n) => n.to_string(),
            PropValue::Bool(b) => b.to_string(),
            PropValue::Text(text) => text.clone(),
            other => format!("{other:?}"),
        })
    }

    /// **Every built-in action is reachable from a script**, by its name, with its arguments —
    /// the same action a key, the palette and a plugin reach, and something that runs it.
    ///
    /// Walks the whole catalog, so an action added tomorrow is held to it with nothing to remember:
    /// a script line with a sample for each required argument must build the action, and either
    /// the window or the server must have a handler for it.
    #[test]
    fn every_builtin_action_is_reachable_from_a_script() {
        use crate::args::ArgKind;
        let catalog = ActionCatalog::with_builtins();
        let registry = crate::app::registry::build_registry();
        let mut checked = 0;
        for meta in catalog.all().filter(|m| catalog.is_builtin(&m.name)) {
            let sample = |arg: &crate::args::ArgSpec| match arg.kind {
                ArgKind::Int => "1".to_string(),
                ArgKind::Float => "1.0".to_string(),
                ArgKind::Bool => "true".to_string(),
                ArgKind::Text => "x".to_string(),
                ArgKind::Enum => arg.values.first().cloned().unwrap_or_default(),
                ArgKind::Dock => "workspaces".to_string(),
                ArgKind::Workspace | ArgKind::Column => "0".to_string(),
                ArgKind::Pane => "1".to_string(),
            };
            let line = std::iter::once(meta.name.clone())
                .chain(
                    meta.args
                        .iter()
                        .filter(|a| a.required)
                        .map(|a| format!("{}={}", a.name, sample(a))),
                )
                .collect::<Vec<_>>()
                .join(" ");
            let (intent, _) = parse_rpc(&line)
                .and_then(|call| call.into_intent(&catalog))
                .unwrap_or_else(|e| panic!("`{line}` is not a script line heca takes: {e:?}"));
            if crate::actions::is_declared(&meta.name) {
                assert!(registry.has_dynamic_handler(&meta.name), "{line}");
                checked += 1;
                continue;
            }
            let args = crate::app::interaction::intent_args_as_strings(&intent);
            let action = crate::input::resolve_action(&meta.name, &args)
                .unwrap_or_else(|| panic!("`{line}` does not build its action"));
            // Run by the window's registry, by the server, or — submitting and closing an
            // overlay — where every dispatch passes, before the registry (`dispatch_intent`).
            let runs = registry.has_handler(&action)
                || crate::server::ServerState::runs(action.kind())
                || action.is_overlay_control();
            assert!(runs, "`{line}` builds {action:?}, which nothing runs");
            checked += 1;
        }
        assert!(checked > 100, "the catalog was walked: {checked}");
    }

    #[test]
    fn introspect_lists_and_describes_actions() {
        let catalog = crate::actions::ActionCatalog::with_builtins();

        // Not an introspection command → None (falls through to execute).
        assert!(introspect(&catalog, "focus-left").is_none());

        // list-actions → JSON array covering every catalogued action.
        let json = introspect(&catalog, "list-actions").unwrap().unwrap();
        let list: Vec<crate::actions::ActionInfo> = serde_json::from_str(&json).unwrap();
        assert_eq!(list.len(), catalog.all().count());
        assert!(list.iter().any(|a| a.name == "close"));
        assert!(list.iter().any(|a| a.name == "open_pane"));

        // describe-action <name> → one action, with its confirm toggle key surfaced.
        let json = introspect(&catalog, "describe-action close")
            .unwrap()
            .unwrap();
        let info: crate::actions::ActionInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(info.name, "close");
        assert_eq!(info.confirm.as_deref(), Some("close"));
        let json = introspect(&catalog, "describe-action focus_left")
            .unwrap()
            .unwrap();
        assert!(
            json.contains("\"policy\":\"tiled_only\""),
            "a policy crosses the wire by its snake_case name: {json}"
        );
        let info: crate::actions::ActionInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(
            info.policy,
            crate::app::interaction::ActionPolicy::TiledOnly
        );
        assert!(info.confirm.is_none());

        // Errors: unknown action, missing argument.
        assert!(
            introspect(&catalog, "describe-action nope")
                .unwrap()
                .is_err()
        );
        assert!(introspect(&catalog, "describe-action").unwrap().is_err());
    }

    /// Positional values are named by the action's own declaration, in order.
    #[test]
    fn positional_values_take_the_declared_names() {
        let (intent, dock) = intent_of("place_pane 5 0 1 pane_idx=0").unwrap();
        assert_eq!(intent.action, "place_pane");
        assert_eq!(arg(&intent, "pane_id").as_deref(), Some("5"));
        assert_eq!(arg(&intent, "ws_idx").as_deref(), Some("0"));
        assert_eq!(arg(&intent, "col_idx").as_deref(), Some("1"));
        assert_eq!(arg(&intent, "pane_idx").as_deref(), Some("0"));
        assert_eq!(dock, None);
    }

    /// **Every catalogued action is reachable by its name, and nothing else is.** The RPC has no
    /// list of its own to fall behind.
    #[test]
    fn every_catalogued_action_is_reachable_by_its_name() {
        for d in crate::actions::builtins() {
            let (intent, _) = intent_of(d.name).unwrap_or_else(|e| panic!("{}: {e}", d.name));
            assert_eq!(intent.action, d.name);
        }
        assert!(matches!(
            intent_of("split-h"),
            Err(RpcError::UnknownCommand(_))
        ));
    }

    #[test]
    fn too_many_values_are_reported_not_dropped() {
        assert_eq!(
            intent_of("focus_pane 1 2").map(|_| ()),
            Err(RpcError::UnexpectedArgument {
                cmd: "focus_pane".to_string(),
                value: "2".to_string(),
            }),
        );
    }

    /// `--dock` names the seating and never reaches the action as an argument.
    #[test]
    fn the_dock_flag_targets_a_placement_and_never_reaches_the_action() {
        let call = parse_rpc("focus_left --dock docker.right").unwrap();
        assert_eq!(call.dock.as_deref(), Some("docker.right"));
        assert!(call.positional.is_empty() && call.named.is_empty());
        assert!(matches!(
            parse_rpc("focus_left --dock"),
            Err(RpcError::MissingArgument { .. })
        ));
    }

    /// Quoted values reach the call whole.
    #[test]
    fn quoted_values_reach_the_call_whole() {
        let call = parse_rpc(r#"note "ciao mondo" text="a b" path="C:\my dir\\" empty="" "" n=1"#)
            .unwrap();
        assert_eq!(call.action, "note");
        assert_eq!(call.positional, ["ciao mondo", ""]);
        assert_eq!(
            call.named,
            [
                ("text".to_string(), "a b".to_string()),
                ("path".to_string(), r"C:\my dir\".to_string()),
                ("empty".to_string(), String::new()),
                ("n".to_string(), "1".to_string()),
            ]
        );
        assert_eq!(call.dock, None);
    }

    /// A quoted `--dock` is a value, not the flag.
    #[test]
    fn the_dock_flag_works_around_quoted_values() {
        let call = parse_rpc(r#"note "a b" --dock "docker right" text='x y'"#).unwrap();
        assert_eq!(call.dock.as_deref(), Some("docker right"));
        assert_eq!(call.positional, ["a b"]);
        assert_eq!(call.named, [("text".to_string(), "x y".to_string())]);
        let call = parse_rpc(r#"note "--dock" '--dock'"#).unwrap();
        assert_eq!(call.positional, ["--dock", "--dock"]);
        assert_eq!(call.dock, None);
        assert!(matches!(
            parse_rpc(r#"note "a b" --dock"#),
            Err(RpcError::MissingArgument { .. })
        ));
    }

    #[test]
    fn a_windows_path_is_a_positional_value() {
        let call = parse_rpc(r"open C:\dir\file=x D:\dir\ k=v").unwrap();
        assert_eq!(call.positional, [r"C:\dir\file=x", r"D:\dir\"]);
        assert_eq!(call.named, [("k".to_string(), "v".to_string())]);
    }

    #[test]
    fn a_line_that_cannot_be_read_is_an_error_before_anything_runs() {
        for line in [
            r#"note "open"#,
            "note 'open",
            r#"note "ends\"#,
            "note a\nb",
            "note a\rb",
            "note a\0b",
        ] {
            assert!(
                matches!(parse_rpc(line), Err(RpcError::BadLine(_))),
                "{line:?}"
            );
        }
        assert_eq!(
            parse_rpc(r#"note "open"#).unwrap_err().to_string(),
            "cannot read the line: a \" quote was opened at column 6 and never closed"
        );
    }

    #[test]
    fn queries_read_quoted_names_and_leave_unreadable_lines_to_the_parser() {
        let catalog = crate::actions::ActionCatalog::with_builtins();
        assert!(is_query("  list-actions "));
        assert!(is_query(r#"describe-action "close""#));
        assert!(!is_query("list-actions\n"));
        let json = introspect(&catalog, r#"describe-action "close""#)
            .unwrap()
            .unwrap();
        assert!(json.contains("\"name\":\"close\""), "{json}");
        // An open quote is no query: `parse_rpc` is the one that says so.
        assert!(introspect(&catalog, r#"describe-action "close"#).is_none());
    }

    #[test]
    fn an_empty_line_is_an_error() {
        assert!(matches!(parse_rpc("   "), Err(RpcError::UnknownCommand(_))));
    }
}
