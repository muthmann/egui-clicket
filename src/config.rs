//! Everything a host app can configure, in code or in a TOML file.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Settings for [`crate::Feedback::install`].
///
/// Every field has a default, so a TOML file only needs the lines that differ.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Shown in tickets, so one inbox can serve several apps.
    pub app: String,
    /// Version or commit of the running app.
    pub app_version: String,
    /// Source files below this directory count as "your code"; everything else
    /// is left out of the reported call chain. Relative paths in tickets start here.
    pub project_root: PathBuf,
    /// Where tickets are written. Relative paths start at `project_root`.
    pub output_dir: PathBuf,
    /// Files with shared widget helpers (matched as path suffix, e.g. `theme.rs`).
    ///
    /// They stay visible in the call chain, but a ticket's main location is the
    /// first caller *outside* them. Otherwise every icon button in the app would
    /// point at the same helper line.
    pub helper_files: Vec<String>,
    /// Starts and stops picking, e.g. `Cmd+Shift+F` (`Cmd` is Ctrl off macOS).
    pub shortcut: String,
    /// Ticket categories offered in the dialog.
    pub kinds: Vec<String>,
    /// Show the floating button. The shortcut works either way.
    pub show_button: bool,
    /// Offer "GitHub" on each ticket.
    pub github: Option<GithubConfig>,
    /// Offer "GitLab" on each ticket, on gitlab.com or your own server.
    pub gitlab: Option<GitlabConfig>,
    /// Offer "Send to server" on each ticket (needs the `webhook` feature).
    pub webhook: Option<WebhookConfig>,
}

/// Where GitHub issues go.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GithubConfig {
    /// `owner/name`.
    pub repo: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub method: GithubMethod,
}

/// How an issue is created.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GithubMethod {
    /// Open a pre-filled "new issue" page. Needs no token, and you still
    /// review the text before anything becomes public.
    #[default]
    Browser,
    /// Create the issue directly with the installed, signed-in `gh` tool.
    Gh,
}

/// Where GitLab issues go.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GitlabConfig {
    /// Full path with all groups, e.g. `group/subgroup/name`.
    pub project: String,
    /// Address of the server, for a GitLab of your own.
    #[serde(default = "gitlab_com")]
    pub url: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub method: GitlabMethod,
    /// Also upload the picture of the element (not of the whole window). Only
    /// [`GitlabMethod::Glab`] can do that; a pre-filled page cannot hold a file.
    #[serde(default)]
    pub include_screenshot: bool,
}

fn gitlab_com() -> String {
    "https://gitlab.com".into()
}

/// How an issue is created.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitlabMethod {
    /// Open a pre-filled "new issue" page. Needs no token, and you still
    /// review the text before anyone else sees it.
    #[default]
    Browser,
    /// Create the issue directly with the installed, signed-in `glab` tool.
    Glab,
}

/// A server that accepts tickets as a JSON `POST`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebhookConfig {
    /// Must be `https://`, except on localhost.
    pub url: String,
    /// Name of the environment variable that holds a bearer token. The token
    /// itself never belongs in the config file.
    #[serde(default)]
    pub token_env: Option<String>,
    /// The bearer token itself, for an app that runs on other people's machines. They
    /// can find it in there, so it must allow nothing but sending tickets.
    #[serde(skip)]
    pub token: Option<String>,
    /// Also send the picture of the element (not of the whole window).
    #[serde(default)]
    pub include_screenshot: bool,
    /// Send every ticket as soon as it is saved, and show the answers of the server
    /// in the app. See [`Config::for_testers`].
    #[serde(default)]
    pub automatic: bool,
}

impl WebhookConfig {
    /// Stands for the server and the key, so that a ticket written for one project never
    /// goes to another. It is stored with tickets, so it must stay the same over versions.
    pub(crate) fn recipient(&self) -> String {
        // The name of a variable, not its value, which may be missing today.
        let key = self.token.as_ref().or(self.token_env.as_ref());
        let key = key.map_or("", String::as_str);
        // 64-bit FNV-1a. The standard library does not promise a stable hash.
        let hash = self
            .url
            .bytes()
            .chain([0])
            .chain(key.bytes())
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        format!("{hash:016x}")
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            app: "app".into(),
            app_version: String::new(),
            project_root: PathBuf::from("."),
            output_dir: PathBuf::from("feedback"),
            helper_files: Vec::new(),
            shortcut: "Cmd+Shift+F".into(),
            kinds: ["Bug", "Wording", "Layout", "Idea"]
                .map(String::from)
                .to_vec(),
            show_button: true,
            github: None,
            gitlab: None,
            webhook: None,
        }
    }
}

impl Config {
    pub fn new(app: impl Into<String>, project_root: impl Into<PathBuf>) -> Self {
        Self {
            app: app.into(),
            project_root: project_root.into(),
            ..Default::default()
        }
    }

    /// For an app you hand to testers: every ticket goes to your server right away, or
    /// later if there is no connection, and your answers show up in their app.
    ///
    /// `key` is part of your app, so it must allow nothing but sending tickets. Tickets
    /// are kept in the user's data directory instead of next to your code, in a directory
    /// of their own for each address and key. Needs the `webhook` feature.
    pub fn for_testers(mut self, url: impl Into<String>, key: impl Into<String>) -> Self {
        let webhook = WebhookConfig {
            url: url.into(),
            token: Some(key.into()),
            include_screenshot: true,
            automatic: true,
            ..Default::default()
        };
        if let Some(dir) = user_data_dir() {
            let app = self.app.replace(|c: char| !c.is_alphanumeric(), "-");
            // Apps of different people can have the same name.
            let name = format!("{app}-{}", webhook.recipient());
            self.output_dir = dir.join("clicket").join(name);
        }
        self.webhook = Some(webhook);
        self
    }

    /// Read a TOML file. A relative `project_root` starts at the file's directory.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut config: Self =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if config.project_root.is_relative() {
            let base = path.parent().unwrap_or(Path::new("."));
            config.project_root = base.join(&config.project_root);
        }
        Ok(config)
    }

    /// Absolute directory that holds the tickets.
    pub fn ticket_dir(&self) -> PathBuf {
        self.project_root.join(&self.output_dir)
    }

    pub(crate) fn parse_shortcut(&self) -> Result<egui::KeyboardShortcut, String> {
        let mut modifiers = egui::Modifiers::NONE;
        let mut key = None;
        for part in self.shortcut.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "cmd" | "command" => modifiers |= egui::Modifiers::COMMAND,
                "ctrl" | "control" => modifiers |= egui::Modifiers::CTRL,
                "shift" => modifiers |= egui::Modifiers::SHIFT,
                "alt" | "option" => modifiers |= egui::Modifiers::ALT,
                _ => key = egui::Key::from_name(part),
            }
        }
        key.map(|key| egui::KeyboardShortcut::new(modifiers, key))
            .ok_or_else(|| format!("unknown shortcut {:?}", self.shortcut))
    }
}

/// Where programs keep their data for one user.
fn user_data_dir() -> Option<PathBuf> {
    // An empty or relative value counts as not set.
    let variable = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if cfg!(windows) {
        variable("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        Some(std::env::home_dir()?.join("Library/Application Support"))
    } else {
        variable("XDG_DATA_HOME").or_else(|| Some(std::env::home_dir()?.join(".local/share")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_keeps_defaults_and_rejects_typos() {
        let config: Config = toml::from_str(
            "app = \"x\"\n[github]\nrepo = \"me/x\"\n[webhook]\nurl = \"https://x.test\"\n",
        )
        .unwrap();
        assert_eq!(config.kinds.len(), 4);
        assert_eq!(config.github.unwrap().method, GithubMethod::Browser);
        assert!(!config.webhook.unwrap().include_screenshot);
        assert!(toml::from_str::<Config>("ouput_dir = \"x\"").is_err());
    }

    #[test]
    fn gitlab_defaults_to_gitlab_com() {
        let read = |text: &str| toml::from_str::<Config>(text).unwrap().gitlab.unwrap();
        let gitlab = read("[gitlab]\nproject = \"me/x\"\n");
        assert_eq!(gitlab.url, "https://gitlab.com");
        assert_eq!(gitlab.method, GitlabMethod::Browser);
        assert!(!gitlab.include_screenshot);
        let gitlab = read(
            "[gitlab]\nproject = \"a/b/c\"\nurl = \"https://git.x.test\"\nmethod = \"glab\"\n",
        );
        assert_eq!(gitlab.url, "https://git.x.test");
        assert_eq!(gitlab.method, GitlabMethod::Glab);
    }

    #[test]
    fn testers_keep_tickets_in_their_own_directory() {
        let config = Config::new("My app/2", "/code").for_testers("https://x.test", "pk");
        let dir = config.ticket_dir();
        assert!(dir.is_absolute() && !dir.starts_with("/code"), "{dir:?}");
        assert!(
            dir.ends_with("clicket/My-app-2-630932a4384df071"),
            "{dir:?}"
        );
        // Another project or server never gets to see them.
        for (url, key) in [("https://x.test", "pk2"), ("https://y.test", "pk")] {
            let other = Config::new("My app/2", "/code").for_testers(url, key);
            assert_ne!(other.ticket_dir(), dir);
        }
        let webhook = config.webhook.unwrap();
        assert!(webhook.automatic && webhook.include_screenshot);
        // The key is only ever set in code.
        let text = "[webhook]\nurl = \"https://x.test\"\ntoken = \"pk\"\n";
        assert!(toml::from_str::<Config>(text).is_err());
    }

    #[test]
    fn shortcut_is_parsed() {
        let mut config = Config::default();
        let shortcut = config.parse_shortcut().unwrap();
        assert_eq!(shortcut.logical_key, egui::Key::F);
        assert!(shortcut.modifiers.command && shortcut.modifiers.shift);
        config.shortcut = "Cmd+Nope".into();
        assert!(config.parse_shortcut().is_err());
    }
}
