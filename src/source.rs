//! Finding the line of your code that created a widget.

use std::path::{Component, Path, PathBuf};

use crate::ticket::Source;

const MAX_FRAMES: usize = 8;

/// Decides which stack frames are the host project's own code.
#[derive(Clone, Debug)]
pub(crate) struct SourceFilter {
    root: PathBuf,
    helpers: Vec<String>,
}

impl SourceFilter {
    pub fn new(root: &Path, helpers: &[String]) -> Self {
        Self {
            root: canonical(root),
            helpers: helpers.iter().map(|h| h.replace('\\', "/")).collect(),
        }
    }

    /// Path relative to the project root, or `None` for foreign code.
    fn relative(&self, file: &Path) -> Option<String> {
        let file = &normalize(file);
        let relative = if file.is_absolute() {
            file.strip_prefix(&self.root).ok()?
        } else {
            self.root.join(file).exists().then_some(file)?
        };
        if relative.starts_with("target") {
            return None; // generated code
        }
        Some(relative.to_string_lossy().replace('\\', "/"))
    }

    fn is_helper(&self, file: &str) -> bool {
        self.helpers
            .iter()
            .any(|h| file == h || file.ends_with(&format!("/{h}")))
    }

    fn push(&self, chain: &mut Vec<Source>, file: &Path, line: u32, symbol: &str) {
        // By path, because optimised builds report inlined functions without
        // their crate name.
        if file.starts_with(concat!(env!("CARGO_MANIFEST_DIR"), "/src")) {
            return;
        }
        let Some(file) = self.relative(file) else {
            return;
        };
        let function = clean_function(symbol);
        // Optimised builds report an inlined closure without its function. The
        // next frame in the same file supplies the name.
        if let Some(last) = chain.last_mut()
            && last.function.is_empty()
            && last.file == file
        {
            last.function = function;
            return;
        }
        // Nested closures all belong to one function. The innermost line is the
        // precise one, the others only repeat where the layout blocks start.
        if chain
            .last()
            .is_some_and(|s| s.function == function && s.file == file)
        {
            return;
        }
        chain.push(Source {
            shared_helper: self.is_helper(&file),
            file,
            line,
            function,
            code: String::new(),
        });
    }

    /// The current call chain, innermost first. Costs a fraction of a
    /// millisecond, so callers cache it per widget.
    #[cfg_attr(not(debug_assertions), expect(dead_code))]
    pub fn capture(&self) -> Vec<Source> {
        let mut chain = Vec::new();
        let mut reached_startup = false;
        backtrace::trace(|frame| {
            backtrace::resolve_frame(frame, |symbol| {
                if let (Some(file), Some(line)) = (symbol.filename(), symbol.lineno()) {
                    let name = symbol.name().map(|n| format!("{n:#}")).unwrap_or_default();
                    // Everything outside this call only starts the app.
                    reached_startup |= file.ends_with("src/context.rs") && name.contains("run_ui");
                    if !reached_startup {
                        self.push(&mut chain, file, line, &name);
                    }
                }
            });
            !reached_startup && chain.len() < MAX_FRAMES
        });
        for source in &mut chain {
            if source.function.is_empty() {
                source.function = "closure".into();
            }
        }
        chain
    }

    /// Attach the text of each line, unless the file changed after the build:
    /// then the text could belong to a different line, which is worse than none.
    pub fn add_code(&self, chain: &mut [Source]) {
        let modified = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
        let Some(built) = std::env::current_exe().ok().and_then(|p| modified(&p)) else {
            return;
        };
        for source in chain {
            let path = self.root.join(&source.file);
            if modified(&path).is_none_or(|m| m > built) {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Some(line) = text.lines().nth(source.line.saturating_sub(1) as usize)
            {
                source.code = line.trim().to_owned();
            }
        }
    }
}

fn canonical(path: &Path) -> PathBuf {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    // Windows adds this prefix, but the compiler's file names do not have it.
    match path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        Some(plain) => plain.into(),
        None => path,
    }
}

/// Resolve `a/../b`, which `#[path = "../b.rs"]` leaves in file names.
fn normalize(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir if clean.file_name().is_some() => {
                clean.pop();
            }
            part => clean.push(part),
        }
    }
    clean
}

/// `app::Foo::ui::{{closure}}::{{closure}}` → `app::Foo::ui`, and a bare
/// `{closure#0}` → nothing.
fn clean_function(symbol: &str) -> String {
    symbol
        .split("::")
        .filter(|part| !part.starts_with("{closure") && !part.starts_with("{{closure"))
        .collect::<Vec<_>>()
        .join("::")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An absolute path on every platform.
    fn project(file: &str) -> String {
        let drive = if cfg!(windows) { "C:" } else { "" };
        format!("{drive}/project{file}")
    }

    fn filter() -> SourceFilter {
        SourceFilter::new(Path::new(&project("")), &["theme.rs".into()])
    }

    #[test]
    fn keeps_own_code_and_marks_helpers() {
        let filter = filter();
        let mut chain = Vec::new();
        for (file, line, symbol) in [
            ("/src/theme.rs", 5, "app::theme::button"),
            ("/src/ui.rs", 20, "app::ui::{{closure}}::{{closure}}"),
            ("/tool/../src/ui.rs", 10, "app::ui::{{closure}}"),
            ("/target/debug/gen.rs", 1, "app::gen"),
            ("/../elsewhere/egui/src/ui.rs", 1, "egui::Ui::add"),
        ] {
            filter.push(&mut chain, Path::new(&project(file)), line, symbol);
        }
        assert_eq!(chain.len(), 2);
        assert!(chain[0].shared_helper);
        assert_eq!((chain[1].line, &*chain[1].function), (20, "app::ui"));
        assert!(!filter.is_helper("src/mytheme.rs"));
    }

    /// This crate may be checked out inside the host project.
    #[test]
    fn never_reports_this_crate() {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let filter = SourceFilter::new(crate_dir, &[]);
        let mut chain = Vec::new();
        filter.push(&mut chain, &crate_dir.join("src/picker.rs"), 1, "capture");
        assert!(chain.is_empty());
        filter.push(&mut chain, &crate_dir.join("examples/demo.rs"), 1, "ui");
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn inlined_closure_gets_the_name_of_its_function() {
        let filter = filter();
        let mut chain = Vec::new();
        let file = project("/src/ui.rs");
        let file = Path::new(&file);
        filter.push(&mut chain, file, 692, "{closure#0}");
        filter.push(&mut chain, file, 594, "draw_toolbar");
        assert_eq!(chain.len(), 1);
        assert_eq!((chain[0].line, &*chain[0].function), (692, "draw_toolbar"));
    }
}
