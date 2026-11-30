use super::schema::declare_settings;
use serde::{Deserialize, Serialize};

declare_settings! {
    defaults: ["session_text"];
    /// Text shared by the session picker and lifecycle dialogs.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SessionText {
        pub unavailable: String,
        pub terminated: String,
        pub detached: String,
        pub deleted: String,
        pub server_unavailable: String,
        pub restart: String,
        pub exit: String,
        pub cancel: String,
        pub accept: String,
        pub terminate: String,
        pub delete: String,
        /// Termination warning; `{name}` is the session captured before the prompt opens.
        pub confirm_terminate: String,
        /// Deletion warning; `{name}` is the session captured before the prompt opens.
        pub confirm_delete: String,
        /// Textual y/N confirmation prompt; Enter defaults to cancellation.
        pub confirm_prompt: String,
        pub folder_placeholder: String,
        pub create_folder: String,
        pub counts: String,
        /// Window title for the first window on a session; `{app}` is the program's fixed name
        /// (heca, Heca Pro), `{session}` the session's name, `{folder}` the session folder shown
        /// home-relative, or the session name when it has none, and `{server}` the server the
        /// window is on: `default`, or a server of its own's data folder's last part.
        pub window_title: String,
        /// Window title for each later window on the same session; `{app}`, `{session}`,
        /// `{folder}` and `{server}` as above, and `{number}` is the window's ordinal.
        pub window_title_numbered: String,
        /// What the session list's empty search field says: which server's sessions they are;
        /// `{server}` is `default`, or the server's data folder.
        pub sessions_of_server: String,
        /// The follow picker's row that stops mirroring another window.
        pub stop_following: String,
        /// Said in a window its session was terminated under, when the window moved on to the most
        /// recent session still running; `{name}` the terminated one, `{to}` where it went.
        pub moved_terminated: String,
        /// The same, for a deleted session.
        pub moved_deleted: String,
    }
}
