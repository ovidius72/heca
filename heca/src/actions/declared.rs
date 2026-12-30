//! Native window commands. Config, catalog and registry read the same declarations.
use std::rc::Rc;

use super::{ActionCategory, ActionMeta, ActionResult, Side};
use crate::app::interaction::ActionPolicy;
use crate::app_state::AppState;
use crate::args::{ArgKind, ArgSpec, CheckedArgs};

pub(super) type Handler = Rc<dyn Fn(&mut AppState, &CheckedArgs<'_>) -> ActionResult>;

pub(super) struct Declaration {
    pub meta: ActionMeta,
    pub handler: Handler,
}

impl Declaration {
    pub fn side(&self) -> Side {
        Side::Client
    }
}

pub(crate) struct WindowActions(Vec<Declaration>);

thread_local! {
    // A native handler may capture window-thread data. No closure crosses the wire.
    static WINDOW: WindowActions = {
        let mut app = WindowActions(Vec::new());
        crate::handlers::declare_search(&mut app);
        app
    };
}

pub(super) fn each(mut visit: impl FnMut(&Declaration)) {
    WINDOW.with(|app| app.0.iter().for_each(&mut visit));
}

pub(super) fn lookup<T>(name: &str, read: impl FnOnce(&Declaration) -> T) -> Option<T> {
    WINDOW.with(|app| app.0.iter().find(|d| d.meta.name == name).map(read))
}

pub(crate) fn is_declared(name: &str) -> bool {
    lookup(name, |_| ()).is_some()
}

impl WindowActions {
    pub(crate) fn action(&mut self, name: &str) -> Action<'_> {
        Action {
            app: self,
            meta: ActionMeta::new(name),
        }
    }
}

#[must_use = "finish the declaration with .run(handler)"]
pub(crate) struct Action<'a> {
    app: &'a mut WindowActions,
    meta: ActionMeta,
}

impl Action<'_> {
    pub(crate) fn label(mut self, label: &str) -> Self {
        self.meta = self.meta.label(label);
        self
    }

    pub(crate) fn description(mut self, description: &str) -> Self {
        self.meta = self.meta.description(description);
        self
    }

    pub(crate) fn category(mut self, category: ActionCategory) -> Self {
        self.meta = self.meta.category(category);
        self
    }

    pub(crate) fn arg(
        mut self,
        name: &str,
        kind: ArgKind,
        required: bool,
        description: &str,
    ) -> Self {
        self.meta = self.meta.arg(ArgSpec {
            name: name.into(),
            kind,
            required,
            description: description.into(),
            values: Vec::new(),
        });
        self
    }

    pub(crate) fn policy(mut self, policy: ActionPolicy) -> Self {
        self.meta = self.meta.policy(policy);
        self
    }

    pub(crate) fn run(
        self,
        handler: impl Fn(&mut AppState, &CheckedArgs<'_>) -> ActionResult + 'static,
    ) {
        assert!(
            !self.app.0.iter().any(|d| d.meta.name == self.meta.name),
            "two native declarations are named '{}'",
            self.meta.name
        );
        self.app.0.push(Declaration {
            meta: self.meta,
            handler: Rc::new(handler),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::WindowActions;

    #[test]
    #[should_panic(expected = "two native declarations are named 'demo.twice'")]
    fn a_native_name_is_declared_once() {
        let mut app = WindowActions(Vec::new());
        app.action("demo.twice").run(|_, _| Ok(()));
        app.action("demo.twice").run(|_, _| Ok(()));
    }
}
