//! **Keys a file sets that heca does not read** — said once at load, never ignored in silence. The
//! one check for configuration and themes alike.
//!
//! **How a key is known to have been read.** What the file was read into is written back out as
//! TOML: a key that is in the file but not in that written-out form found no field to land in. There
//! is no list of fields to keep in step — the schema is the one that reads the file.
//!
//! **Retired names are a table** each file kind keeps (old dotted path → what replaced it). A renamed
//! key stops reading its old name and adds a line to its table, so its user is told what to write
//! instead of silently losing the setting. A line never makes the old name work.

/// **A table of retired names** — old dotted path (`*` stands for any one name) → what replaced it:
/// a key to write, or words when the setting moved somewhere a key cannot say.
pub type Retired = [(&'static str, &'static str)];

/// One key a file set that heca did not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// Its dotted path, as written (`settings.confirm_close_pane`).
    pub key: String,
    /// What replaced it, when it is a name heca used to read.
    pub now: Option<&'static str>,
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.now {
            // A renamed key is a name to write; a setting that moved elsewhere is said in words.
            Some(now) if now.contains(' ') => {
                write!(f, "`{}` is no longer read — use {now} instead", self.key)
            }
            Some(now) => write!(
                f,
                "`{}` is no longer read — write `{now}` instead",
                self.key
            ),
            None => write!(
                f,
                "`{}` is not a setting heca knows — it is ignored",
                self.key
            ),
        }
    }
}

/// **The keys `file` sets that did not land in `read`** (what the file was read into, written back
/// out), retired ones with their replacement from `retired`. `skip(path, key)` names the tables the
/// file kind checks some other way, which are not walked.
pub fn unread_keys(
    file: &toml::Value,
    read: &toml::Value,
    retired: &Retired,
    skip: &dyn Fn(&str, &str) -> bool,
) -> Vec<Unread> {
    let mut found = Vec::new();
    walk(file, read, "", retired, skip, &mut found);
    found
        .into_iter()
        .map(|key| {
            let now = replacement(retired, &key);
            Unread { key, now }
        })
        .collect()
}

/// Whether `pattern` (a retired path, `*` standing for any one name) matches `key`.
fn matches(pattern: &str, key: &str) -> bool {
    let (mut p, mut k) = (pattern.split('.'), key.split('.'));
    loop {
        match (p.next(), k.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) if a == "*" || a == b => {}
            _ => return false,
        }
    }
}

/// What replaced `key`, if `retired` holds it.
fn replacement(retired: &Retired, key: &str) -> Option<&'static str> {
    retired
        .iter()
        .find(|(old, _)| matches(old, key))
        .map(|(_, now)| *now)
}

/// Every path in `file` with no counterpart in `read`, into `out`.
fn walk(
    file: &toml::Value,
    read: &toml::Value,
    at: &str,
    retired: &Retired,
    skip: &dyn Fn(&str, &str) -> bool,
    out: &mut Vec<String>,
) {
    match (file, read) {
        (toml::Value::Table(file), toml::Value::Table(read)) => {
            for (key, value) in file {
                let path = if at.is_empty() {
                    key.clone()
                } else {
                    format!("{at}.{key}")
                };
                if skip(&path, key) {
                    continue;
                }
                // A retired name is said even where a free-form table took it in.
                match read.get(key) {
                    Some(_) if replacement(retired, &path).is_some() => out.push(path),
                    Some(read) => walk(value, read, &path, retired, skip, out),
                    None => out.push(path),
                }
            }
        }
        // An array of tables (`[[keys.mode]]`): a key is read when some element read has it. The
        // file's elements are not matched one to one, because the final list may be merged.
        (toml::Value::Array(file), toml::Value::Array(read)) => {
            let read_tables: Vec<&toml::Table> =
                read.iter().filter_map(toml::Value::as_table).collect();
            if read_tables.is_empty() {
                return;
            }
            let mut union = toml::Table::new();
            for table in read_tables {
                for (key, value) in table {
                    union.entry(key.clone()).or_insert_with(|| value.clone());
                }
            }
            let union = toml::Value::Table(union);
            for element in file.iter().filter(|e| e.is_table()) {
                walk(element, &union, at, retired, skip, out);
            }
        }
        _ => {}
    }
}
