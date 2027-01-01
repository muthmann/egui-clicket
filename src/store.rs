//! Reading and writing the ticket directory.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::ticket::{TICKET_FILE, Ticket};

const README: &str = "\
# UI feedback

Written by egui-clicket. Each numbered directory is one ticket:

- `ticket.toml`: the comment, the clicked elements and the source lines that created them,
  and under `context` what the app knew at that moment, such as the end of its log
- `element.png`, `window.png`: screenshots, if one could be taken

## Working through tickets

1. Take the tickets with `status = \"open\"`.
2. Start at the first `source` entry without `shared_helper = true`. A shared helper is used in
   many places: change it only if the feedback is meant for all of them.
3. Line numbers are from the build that was running. If the line moved, search for `code`.
4. When finished, set `status = \"done\"` (or `\"wont_do\"`) and explain the change in `note`.
   The app shows both next to the ticket.
";

/// What [`Store::load`] found.
#[derive(Clone, Debug, Default)]
pub struct Loaded {
    /// Sorted by id.
    pub tickets: Vec<(PathBuf, Ticket)>,
    /// Ticket files that could not be read, so a broken edit is not just missing.
    pub errors: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn load(&self) -> Loaded {
        let mut loaded = Loaded::default();
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return loaded,
            Err(e) => {
                loaded.errors.push(format!("{}: {e}", self.dir.display()));
                return loaded;
            }
        };
        for dir in entries.flatten().map(|e| e.path()) {
            if ticket_number(&dir).is_none() {
                continue;
            }
            match read(&dir) {
                Ok(ticket) => loaded.tickets.push((dir, ticket)),
                Err(e) => loaded.errors.push(e),
            }
        }
        loaded.tickets.sort_by_key(|(_, t)| t.id);
        loaded.errors.sort();
        loaded
    }

    /// Give the ticket the next free number and write it.
    pub fn create(&self, ticket: &mut Ticket) -> Result<PathBuf, String> {
        let err = |e: io::Error| format!("{}: {e}", self.dir.display());
        fs::create_dir_all(&self.dir).map_err(err)?;
        write_if_missing(&self.dir.join("README.md"), README).map_err(err)?;
        // Tickets hold screenshots of whatever was on screen, so they stay out of
        // git unless someone deletes this file on purpose.
        write_if_missing(&self.dir.join(".gitignore"), "*\n").map_err(err)?;

        let mut id = fs::read_dir(&self.dir)
            .map_err(err)?
            .flatten()
            .filter_map(|e| ticket_number(&e.path()))
            .max()
            .unwrap_or(0);
        loop {
            id += 1;
            let dir = self.dir.join(format!("{id:04}"));
            // `create_dir` fails if another running instance was faster.
            match fs::create_dir(&dir) {
                Ok(()) => {
                    ticket.id = id;
                    write(&dir, ticket)?;
                    return Ok(dir);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(err(e)),
            }
        }
    }
}

/// Re-read, change and write one ticket, so edits made meanwhile survive.
pub fn update(dir: &Path, change: impl FnOnce(&mut Ticket)) -> Result<(), String> {
    let mut ticket = read(dir)?;
    change(&mut ticket);
    write(dir, &ticket)
}

fn read(dir: &Path) -> Result<Ticket, String> {
    let path = dir.join(TICKET_FILE);
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(dir: &Path, ticket: &Ticket) -> Result<(), String> {
    let text = toml::to_string_pretty(ticket).map_err(|e| e.to_string())?;
    replace(dir, TICKET_FILE, &text)
}

/// Write through a temporary file: a reader never sees half a ticket.
pub(crate) fn replace(dir: &Path, name: &str, text: &str) -> Result<(), String> {
    let path = dir.join(name);
    let temp = dir.join(format!(".{name}.tmp"));
    fs::write(&temp, text)
        .and_then(|()| fs::rename(&temp, &path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn write_if_missing(path: &Path, text: &str) -> io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    fs::write(path, text)
}

fn ticket_number(dir: &Path) -> Option<u32> {
    dir.file_name()?.to_str()?.parse().ok()
}
