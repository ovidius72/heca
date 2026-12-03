//! **A name** — of a State, of an event, of an event's kind — and the one rule it follows: dotted,
//! lowercase words.

use std::borrow::Borrow;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// **A State's, an event's or a kind's name** — `layout`, `chat.unread`, `pane.cwd.changed`.
///
/// Written in the code (`Name::of("layout")`, free to make in a `const`) or read at runtime — a
/// plugin's description names its States and events in JSON — and the same either way: two names
/// with the same words are equal. The registry checks every name against the one rule
/// ([`Name::is_valid`]) when it is registered, so a misspelt one is refused out loud there.
#[derive(Clone)]
pub struct Name(Inner);

#[derive(Clone)]
enum Inner {
    Written(&'static str),
    Read(Arc<str>),
}

impl Name {
    /// A name written in the code.
    pub const fn of(name: &'static str) -> Self {
        Self(Inner::Written(name))
    }

    /// The name's words.
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Inner::Written(name) => name,
            Inner::Read(name) => name,
        }
    }

    /// Whether the name follows the rule: one or more words joined by `.`, each a lowercase letter
    /// followed by lowercase letters, digits, `_` or `-`. A name is how scripts, extensions and
    /// plugins find a State or listen for an event, so it is spelled one way everywhere.
    pub fn is_valid(&self) -> bool {
        is_valid(self.as_str())
    }
}

impl From<&'static str> for Name {
    fn from(name: &'static str) -> Self {
        Self::of(name)
    }
}

impl From<String> for Name {
    fn from(name: String) -> Self {
        Self(Inner::Read(name.into()))
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Name {}

impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl Borrow<str> for Name {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The rule [`Name::is_valid`] states, on the words.
fn is_valid(name: &str) -> bool {
    !name.is_empty() && name.split('.').all(is_word)
}

fn is_word(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::{Name, is_valid};

    #[test]
    fn dotted_lowercase_words_are_names() {
        for name in [
            "layout",
            "chat.unread",
            "pane.cwd.changed",
            "heca-pro.rooms_2",
        ] {
            assert!(is_valid(name), "{name}");
        }
    }

    #[test]
    fn anything_else_is_not_a_name() {
        for name in [
            "",
            "Layout",
            "chat..unread",
            ".layout",
            "layout.",
            "2fa",
            "chat unread",
        ] {
            assert!(!is_valid(name), "{name:?}");
        }
    }

    #[test]
    fn a_name_written_and_one_read_with_the_same_words_are_one_name() {
        use std::collections::HashSet;
        let written = Name::of("chat.unread");
        let read = Name::from(String::from("chat.unread"));
        assert_eq!(written, read);
        let names: HashSet<Name> = [written, read].into_iter().collect();
        assert_eq!(names.len(), 1);
    }
}
