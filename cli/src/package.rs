//! The app in the current directory, as far as it matters here.

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde::Deserialize;

use crate::Result;

/// Which egui-clicket belongs to which egui. Only versions that can send by themselves.
const VERSIONS: [(&str, &str); 1] = [("0.38", "0.2")];
pub const MODULE: &str = "clicket.rs";

pub struct Package {
    pub name: String,
    pub manifest: PathBuf,
    /// Whether the code can say `egui`. Otherwise it is `eframe::egui`.
    pub names_egui: bool,
    source_dir: PathBuf,
    target_dir: PathBuf,
    workspace: PathBuf,
    egui: Vec<String>,
    /// Features of egui-clicket, if the app has it.
    clicket: Option<Vec<String>>,
}

/// A key somewhere in the code.
pub struct Key {
    pub file: PathBuf,
    pub key: String,
    pub url: Option<String>,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Raw>,
    workspace_members: Vec<String>,
    workspace_root: PathBuf,
    target_directory: PathBuf,
    resolve: Option<Resolve>,
}

#[derive(Deserialize)]
struct Resolve {
    root: Option<String>,
}

#[derive(Deserialize)]
struct Raw {
    id: String,
    name: String,
    version: String,
    manifest_path: PathBuf,
    dependencies: Vec<Dependency>,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    rename: Option<String>,
    features: Vec<String>,
}

#[derive(Deserialize)]
struct Target {
    kind: Vec<String>,
    src_path: PathBuf,
}

fn cargo() -> Command {
    // Set if somebody runs this through cargo.
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

fn run(command: &mut Command) -> Result<Vec<u8>> {
    let output = command
        .output()
        .map_err(|e| format!("cargo does not start: {e}"))?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cargo failed:\n{}", text.trim()));
    }
    Ok(output.stdout)
}

impl Package {
    pub fn find(name: Option<&str>) -> Result<Self> {
        let json = run(cargo().args(["metadata", "--format-version", "1"]))?;
        let all: Metadata =
            serde_json::from_slice(&json).map_err(|e| format!("cargo metadata: {e}"))?;
        let with_egui = |p: &Raw| p.dependencies.iter().any(|d| is_egui(&d.name));
        let apps: Vec<&Raw> = all
            .packages
            .iter()
            .filter(|p| all.workspace_members.contains(&p.id) && with_egui(p))
            .collect();
        let here = all.resolve.as_ref().and_then(|r| r.root.as_ref());
        let names = || {
            let names: Vec<_> = apps.iter().map(|p| &*p.name).collect();
            names.join(", ")
        };
        let app = match name {
            Some(name) => *apps.iter().find(|p| p.name == name).ok_or_else(|| {
                format!("no package {name:?} with egui here. There are: {}", names())
            })?,
            None => match (apps.iter().find(|p| Some(&p.id) == here), &apps[..]) {
                (Some(app), _) => app,
                (None, [app]) => app,
                (None, []) => {
                    return Err("no package here depends on egui or eframe. Clicket is for apps that are built with egui".into());
                }
                (None, _) => {
                    return Err(format!(
                        "several packages use egui, choose the app with --package: {}",
                        names()
                    ));
                }
            },
        };
        let mut egui: Vec<_> = all
            .packages
            .iter()
            .filter(|p| p.name == "egui")
            .map(|p| p.version.clone())
            .collect();
        egui.sort();
        let clicket = app.dependencies.iter().find(|d| d.name == "egui-clicket");
        Ok(Self {
            name: app.name.clone(),
            names_egui: app
                .dependencies
                .iter()
                .any(|d| d.name == "egui" && d.rename.is_none()),
            source_dir: source_dir(app)?,
            manifest: app.manifest_path.clone(),
            clicket: clicket.map(|d| d.features.clone()),
            egui,
            target_dir: all.target_directory,
            workspace: all.workspace_root,
        })
    }

    /// The version of egui-clicket for the egui of this app.
    pub fn fitting_clicket(&self) -> Result<&'static str> {
        let fitting = |egui: &String| {
            VERSIONS
                .iter()
                .find(|(version, _)| egui.starts_with(&format!("{version}.")))
        };
        match &self.egui[..] {
            [egui] => fitting(egui).map(|(_, clicket)| *clicket).ok_or_else(|| {
                let known: Vec<_> = VERSIONS.iter().map(|(egui, _)| *egui).collect();
                format!(
                    "this app uses egui {egui}, and Clicket can send tickets by itself with egui {}. \
                     Changing the version of egui is up to you",
                    known.join(" or ")
                )
            }),
            several => Err(format!(
                "this workspace has several versions of egui ({}), and Clicket cannot tell which one the app uses",
                several.join(", ")
            )),
        }
    }

    pub fn can_send(&self) -> bool {
        let features = self.clicket.as_ref();
        features.is_some_and(|f| f.iter().any(|f| f == "webhook"))
    }

    /// Returns whether something was missing.
    pub fn add_clicket(&self, version: &str) -> Result<bool> {
        if self.can_send() {
            return Ok(false);
        }
        // Without a version, a dependency that is there already stays what it is.
        let clicket = match self.clicket {
            Some(_) => "egui-clicket".to_owned(),
            None => format!("egui-clicket@{version}"),
        };
        run(cargo()
            .args(["add", &clicket, "--features", "webhook", "--manifest-path"])
            .arg(&self.manifest))?;
        Ok(true)
    }

    /// Where a new module can go.
    pub fn free_file(&self) -> Result<PathBuf> {
        let file = self.source_dir.join(MODULE);
        if file.exists() {
            return Err(format!(
                "{} exists, but has no key in it. Rename it, then run this again",
                self.show(&file)
            ));
        }
        Ok(file)
    }

    /// Not part of the code, and every project already keeps this directory out of git.
    pub fn request_file(&self) -> PathBuf {
        self.target_dir
            .join("clicket")
            .join(format!("{}.json", self.name))
    }

    /// The key in the code of this app, whoever put it there.
    pub fn key(&self) -> Result<Option<Key>> {
        let dir = self.manifest.parent().expect("a file in a directory");
        let mut dirs = vec![dir.to_owned()];
        while let Some(dir) = dirs.pop() {
            let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let mut entries: Vec<_> = entries.flatten().collect();
            entries.sort_by_key(fs::DirEntry::file_name);
            for entry in entries {
                let path = entry.path();
                let hidden = entry.file_name().to_string_lossy().starts_with('.');
                // Does not follow links, which could lead in circles.
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_dir() {
                    // Other packages have keys of their own.
                    let skip =
                        hidden || path == self.target_dir || path.join("Cargo.toml").exists();
                    if !skip && entry.file_name() != "target" {
                        dirs.push(path);
                    }
                } else if path.extension() == Some(OsStr::new("rs"))
                    && let Ok(text) = fs::read_to_string(&path)
                    && let Some(key) = find_key(&text)
                {
                    return Ok(Some(Key {
                        key: key.to_owned(),
                        url: find_url(&text).map(str::to_owned),
                        file: path,
                    }));
                }
            }
        }
        Ok(None)
    }

    pub fn show(&self, path: &Path) -> String {
        let path = path.strip_prefix(&self.workspace).unwrap_or(path);
        path.display().to_string()
    }
}

fn is_egui(name: &str) -> bool {
    matches!(name, "egui" | "eframe")
}

/// Where the modules of the app are.
fn source_dir(app: &Raw) -> Result<PathBuf> {
    let target = |wanted: &str| {
        let is_wanted = |t: &&Target| t.kind.iter().any(|k| k == wanted);
        app.targets.iter().find(is_wanted)
    };
    let dir = target("lib")
        .or_else(|| target("bin"))
        .and_then(|t| t.src_path.parent())
        .ok_or_else(|| format!("{} has no program in it", app.name))?;
    // Every file in src/bin is a program of its own.
    Ok(match dir.parent() {
        Some(above) if dir.ends_with("src/bin") => above.to_owned(),
        _ => dir.to_owned(),
    })
}

/// The first key of a project in this text.
pub fn find_key(text: &str) -> Option<&str> {
    let is_random = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    text.match_indices("ck_").find_map(|(start, _)| {
        let random = text[start + 3..].bytes().take_while(|b| is_random(*b));
        (random.count() == 43).then(|| &text[start..start + 46])
    })
}

fn find_url(text: &str) -> Option<&str> {
    text.split('"')
        .find(|t| t.starts_with("http") && t.ends_with("/v1/tickets"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_found_in_code() {
        let key = format!("ck_{}", "aB-_".repeat(11).split_at(43).0);
        let text = format!("x(\"ck_short\", \"https://x.test/v1/tickets\",\n\"{key}\")");
        assert_eq!(find_key(&text), Some(&*key));
        assert_eq!(find_url(&text), Some("https://x.test/v1/tickets"));
        assert_eq!(find_key(&format!("{key}x")), None);
        assert_eq!(find_key("ck_"), None);
    }
}
