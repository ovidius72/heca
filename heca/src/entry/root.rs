//! Native program entry. Rendering a window and running a command use the same bootstrap.

use super::Extension;
use heca_grid_ui::component::{Mounted, View};
use heca_grid_ui::{LayoutExt, Length, Parent, WidgetModel, widgets::Flex};
use std::rc::Rc;

/// Program metadata and extension-owned defaults; user and trusted project files retain precedence.
#[derive(Default)]
pub struct RootConfig {
    icon: Option<&'static [u8]>,
    defaults: Vec<(Extension, String, String)>,
}

impl RootConfig {
    /// No program icon or additional defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// The program's embedded PNG. A user-supplied `icon.png` still wins.
    pub fn icon(mut self, png: &'static [u8]) -> Self {
        self.icon = Some(png);
        self
    }

    /// This extension's embedded settings and keys, not filenames. Uses [`Extension::defaults`]
    /// when the configuration is applied, before any CLI command or server starts.
    pub fn extension_defaults(mut self, owner: &Extension, config: &str, keys: &str) -> Self {
        self.defaults
            .push((owner.clone(), config.to_owned(), keys.to_owned()));
        self
    }
}

/// The application shown in each native window. [`WorkspaceApp::new`] is heca's normal tiled
/// workspace, including the program's registered extensions. A custom [`View`] can be passed
/// directly to [`Root::render`] instead.
#[derive(Default)]
pub struct WorkspaceApp {
    page: Option<Box<dyn Fn() -> WidgetModel>>,
}

impl WorkspaceApp {
    /// The standard workspace. Each native window has its own view onto its session.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn is_workspace(&self) -> bool {
        self.page.is_none()
    }

    pub(crate) fn window_tree(&self) -> Flex {
        match &self.page {
            Some(make) => Flex::column()
                .width(Length::FULL)
                .height(Length::FULL)
                .child(make().flex(1.0)),
            None => crate::chrome::new_window_root(),
        }
    }
}

impl<V: View> From<V> for WorkspaceApp {
    fn from(app: V) -> Self {
        let props = Rc::new(app);
        Self {
            page: Some(Box::new(move || Mounted::from_shared(props.clone()).into())),
        }
    }
}

/// The native application root. Construct it once, register the program's contributions, and
/// [`render`](Self::render) its application. No windowing, GPU or frame calls are needed.
///
/// ```no_run
/// use heca::{Root, RootConfig, WorkspaceApp};
/// let pro = heca::extension("demo");
/// let root = Root::new("My Workspace").config(
///     RootConfig::new().extension_defaults(&pro, "[extensions.demo]\nenabled = true", "")
/// );
/// root.render(WorkspaceApp::new());
/// ```
pub struct Root {
    title: String,
    config: RootConfig,
}

impl Root {
    /// Name the program. This does not open a window or start a server.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            config: RootConfig::new(),
        }
    }

    /// Set the program configuration. Its defaults are installed at bootstrap.
    pub fn config(mut self, config: RootConfig) -> Self {
        self.config = config;
        self
    }

    /// Run the application. GUI invocations mount the view once per window; CLI and server
    /// invocations use the same settings but do not mount it or initialize the GPU.
    pub fn render(self, app: impl Into<WorkspaceApp>) {
        for (extension, config, keys) in self.config.defaults {
            extension.defaults(&config, &keys);
        }
        if let Some(icon) = self.config.icon {
            super::app_icon::set(icon);
        }
        super::launch(self.title, app.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_grid_ui::{
        Component, DrawCommand, Label, Size, Theme,
        runtime::{WindowFrame, WindowTree},
    };
    use std::cell::Cell;

    #[heca_grid_ui::view(root)]
    #[derive(PartialEq)]
    struct CountMounts {
        count: Rc<Cell<usize>>,
        #[optional]
        prefix: String,
    }

    impl View for CountMounts {
        fn render(&self) -> impl Component + 'static {
            self.count.set(self.count.get() + 1);
            Label::new(format!("{} {}", self.prefix, self.count.get()))
        }
    }

    #[test]
    fn each_window_mounts_its_own_tree_only_when_it_is_rendered() {
        let count = Rc::new(Cell::new(0));
        let app = WorkspaceApp::from(CountMounts::new(count.clone()).prefix("window".to_owned()));
        let mut first = WindowTree::new(app.window_tree(), Theme::default());
        let mut second = WindowTree::new(app.window_tree(), Theme::default());
        assert_eq!(count.get(), 0);
        let shows = |window: &mut WindowTree<Flex>, text: &str| {
            let scene = window.frame(Size::new(320.0, 100.0), 0.0);
            assert!(
                scene
                    .iter()
                    .any(|c| matches!(c, DrawCommand::Text(t) if t.text == text))
            );
        };
        shows(&mut first, "window 1");
        shows(&mut second, "window 2");
        shows(&mut first, "window 1");
        assert_eq!(count.get(), 2);
    }
}
