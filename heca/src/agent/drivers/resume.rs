//! **Continuing a harness's own conversation from the command it was started with.**
//!
//! A saved session records what each harness was launched with. To continue its conversation the
//! launch is rebuilt: the executable and the user's own options (model, permissions, folders, ...)
//! stay; anything that would start a *new* task goes — an initial prompt, a conversation-choosing
//! option from an earlier launch; and the program's own "resume this session" is added with the
//! native session id. What each program calls those, and which of its options take a value, is a
//! [`Grammar`] — plain data — and this is the one place that turns a launch and a grammar into the
//! resumed launch. A program with no grammar has no resume (`AgentDriver::resume` stays `None`).
//! The same reading tells whether a launch opens a conversation of its own
//! (`AgentDriver::opens_conversation`): when a resume would drop something from it, could not
//! continue it at all, or keeps a word that may be a prompt — the value of an option the grammar
//! does not list.

use std::ffi::{OsStr, OsString};

use heca_core::backend::ProcessLaunch;

/// How many words after an option belong to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Arity {
    /// None.
    Flag,
    /// Exactly the next word.
    One,
    /// Every following word up to the next option.
    Many,
    /// The next word, unless it is an option.
    Optional,
}

/// What one program's command line is made of, as far as resuming needs.
pub(super) struct Grammar {
    /// The options the program documents, with how many words each takes. An option not listed is
    /// kept as written, and a word after it that is not an option is kept as its value — a guess,
    /// that word may be a prompt, so the launch counts as opening a conversation.
    pub options: &'static [(&'static str, Arity)],
    /// Words that, as the first non-option word, choose a different command (not a prompt).
    pub subcommands: &'static [&'static str],
    /// A subcommand that is part of resuming: removed, and put back as [`resume`](Self::resume).
    pub resumes_with: Option<&'static str>,
    /// Options that choose or start a conversation of their own: removed with their values.
    pub replaced: &'static [&'static str],
    /// Options that make the launch something that is not a conversation to continue (a
    /// non-interactive run, a listing): no resume.
    pub refused: &'static [&'static str],
    /// What the program is told, before the session id, to continue that session: an option
    /// (`--resume`) or a subcommand (`resume`).
    pub resume: &'static str,
    /// Whether the first plain word is a place and not a prompt, so it stays.
    pub keeps_first_word: bool,
    /// Where a conversation is open already, asked of the program itself before resuming it
    /// ([`AgentDriver::open_elsewhere`](heca_core::agent::AgentDriver::open_elsewhere)).
    pub open_elsewhere: Option<fn(&ProcessLaunch, &str) -> Option<String>>,
}

/// One word, or one option with the words that belong to it, as they were written.
enum Part {
    Option {
        name: String,
        words: Vec<OsString>,
        /// A word was taken as its value though the grammar does not list the option.
        guessed: bool,
    },
    Word(OsString),
}

fn is_option(word: &OsStr) -> bool {
    let word = word.to_string_lossy();
    word.len() > 1 && word.starts_with('-')
}

impl Grammar {
    fn arity(&self, name: &str) -> Option<Arity> {
        self.options
            .iter()
            .find(|(option, _)| *option == name)
            .map(|(_, arity)| *arity)
    }

    /// The launch split the way the program itself would split it.
    fn parts(&self, arguments: &[OsString]) -> Vec<Part> {
        let mut parts = Vec::new();
        let mut rest = arguments.iter().peekable();
        while let Some(word) = rest.next() {
            if word == "--" {
                parts.extend(rest.by_ref().cloned().map(Part::Word));
                break;
            }
            if !is_option(word) {
                parts.push(Part::Word(word.clone()));
                continue;
            }
            let text = word.to_string_lossy().into_owned();
            let (name, attached) = text
                .split_once('=')
                .map_or((text.as_str(), false), |(name, _)| (name, true));
            let mut words = vec![word.clone()];
            let arity = if attached {
                Some(Arity::Flag)
            } else {
                self.arity(name)
            };
            match arity {
                Some(Arity::Flag) => {}
                Some(Arity::One) => words.extend(rest.next().cloned()),
                Some(Arity::Many) => {
                    while let Some(value) = rest.next_if(|value| !is_option(value)) {
                        words.push(value.clone());
                    }
                }
                Some(Arity::Optional) | None => {
                    words.extend(rest.next_if(|value| !is_option(value)).cloned())
                }
            }
            parts.push(Part::Option {
                name: name.to_owned(),
                guessed: arity.is_none() && words.len() > 1,
                words,
            });
        }
        parts
    }

    /// **The conversation `arguments` resume**, read the way [`resumed`](Self::resumed) writes it:
    /// the value of the resume option (`--resume <id>`, `--resume=<id>`), or the word after the
    /// resume subcommand (`resume <id>`). `None` when the launch resumes nothing.
    pub(super) fn session(&self, arguments: &[OsString]) -> Option<String> {
        let id = |word: &OsStr| {
            let text = word.to_string_lossy();
            (!text.is_empty() && !text.starts_with('-')).then(|| text.into_owned())
        };
        let parts = self.parts(arguments);
        if self.resume.starts_with('-') {
            parts.iter().find_map(|part| match part {
                Part::Option { name, words, .. } if name == self.resume => {
                    let first = words.first()?.to_string_lossy().into_owned();
                    match first.split_once('=') {
                        Some((_, value)) => id(OsStr::new(value)),
                        None => words.get(1).and_then(|value| id(value)),
                    }
                }
                _ => None,
            })
        } else {
            let mut words = parts.iter().filter_map(|part| match part {
                Part::Word(word) => Some(word),
                Part::Option { .. } => None,
            });
            (words.next()?.to_string_lossy() == self.resume)
                .then(|| words.next().and_then(|word| id(word)))
                .flatten()
        }
    }

    /// **`original`, continuing the program's conversation `session_id`** — or `None` when it is not
    /// a conversation that can be continued: a non-interactive run, another command, or an id that
    /// could be read as an option.
    pub(super) fn resumed(
        &self,
        original: &ProcessLaunch,
        session_id: &str,
    ) -> Option<ProcessLaunch> {
        if session_id.is_empty() || session_id.starts_with('-') {
            return None;
        }
        let mut arguments = vec![OsString::from(self.resume), OsString::from(session_id)];
        arguments.extend(self.read(&original.arguments)?.kept);
        Some(ProcessLaunch {
            executable: original.executable.clone(),
            arguments,
            cwd: original.cwd.clone(),
        })
    }

    /// **Whether `arguments` on their own put the program in a conversation, or may**. Everything a
    /// resume drops opens one: a prompt, a conversation chosen or continued. A word taken as the
    /// value of an option the grammar does not list may be a prompt. A launch that is not a
    /// conversation to continue is one heca cannot read further.
    pub(super) fn opens_conversation(&self, arguments: &[OsString]) -> bool {
        self.read(arguments)
            .is_none_or(|reading| reading.opens_conversation)
    }

    /// The launch read as [`Reading`], or `None` when it is not a conversation to continue: a
    /// non-interactive run, a listing, another command.
    fn read(&self, arguments: &[OsString]) -> Option<Reading> {
        let mut reading = Reading {
            kept: Vec::new(),
            opens_conversation: false,
        };
        let mut first_word = true;
        for part in self.parts(arguments) {
            match part {
                Part::Option { name, .. } if self.refused.contains(&name.as_str()) => return None,
                Part::Option { name, .. } if self.replaced.contains(&name.as_str()) => {
                    reading.opens_conversation = true;
                }
                Part::Option { words, guessed, .. } => {
                    reading.opens_conversation |= guessed;
                    reading.kept.extend(words);
                }
                Part::Word(word) => {
                    let text = word.to_string_lossy();
                    let first = std::mem::replace(&mut first_word, false);
                    if first && self.resumes_with == Some(&*text) {
                        reading.opens_conversation = true;
                    } else if first && self.subcommands.contains(&&*text) {
                        return None;
                    } else if first && self.keeps_first_word {
                        reading.kept.push(word);
                    } else {
                        // A prompt, a file for one, or the id an earlier resume held.
                        reading.opens_conversation = true;
                    }
                }
            }
        }
        Some(reading)
    }
}

/// **A launch, read as far as continuing it goes**: the words a resume keeps — the user's own
/// options, a place — and whether the launch opens a conversation of its own: by what a resume
/// drops, or by a kept word that may be a prompt.
struct Reading {
    kept: Vec<OsString>,
    opens_conversation: bool,
}
