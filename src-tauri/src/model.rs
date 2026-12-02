use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

pub const SCHEMA: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub detail: String,
}
impl AppError {
    pub fn new(code: &str, detail: impl ToString) -> Self {
        Self {
            code: code.into(),
            detail: detail.to_string(),
        }
    }
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}
impl std::error::Error for AppError {}
pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkspaceStatus {
    #[default]
    Development,
    Maintenance,
    Archived,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub target: String,
    pub group_id: Option<String>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    #[serde(default)]
    pub notes: String,
    pub last_opened: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub status: WorkspaceStatus,
    #[serde(default)]
    pub open_count: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub color: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: String,
    pub close_to_tray: bool,
    pub autostart: bool,
    pub main_shortcut: String,
    pub code_path: String,
    pub browser_path: String,
    pub theme: String,
}
impl Default for Settings {
    fn default() -> Self {
        let locale = sys_locale::get_locale().unwrap_or_default();
        Self {
            language: if locale.to_lowercase().starts_with("zh") {
                "zh"
            } else {
                "en"
            }
            .into(),
            close_to_tray: true,
            autostart: false,
            main_shortcut: "Alt+W".into(),
            code_path: String::new(),
            browser_path: String::new(),
            theme: "system".into(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub schema_version: u32,
    #[serde(default)]
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    #[serde(default)]
    pub settings: Settings,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA,
            revision: 0,
            updated_at: None,
            workspaces: vec![],
            groups: vec![],
            tags: vec![],
            settings: Settings::default(),
        }
    }
}

pub fn target_key(target: &str) -> String {
    if target.contains("://") {
        let canonical = target
            .replacen("vscode://vscode-remote/", "vscode-remote://", 1)
            .replacen("vscode-insiders://vscode-remote/", "vscode-remote://", 1);
        if let Ok(uri) = url::Url::parse(&canonical) {
            return uri.to_string().trim_end_matches('/').to_owned();
        }
    }
    let normalized = target.trim().replace('\\', "/");
    let normalized = normalized.trim_end_matches('/');
    if cfg!(windows) && !normalized.contains("://") {
        normalized.to_lowercase()
    } else {
        normalized.to_owned()
    }
}

pub fn is_web_target(target: &str) -> bool {
    url::Url::parse(target)
        .map(|url| matches!(url.scheme(), "http" | "https"))
        .unwrap_or(false)
}

pub fn validate_target(target: &str, require_exists: bool) -> Result<()> {
    if target.trim() != target
        || target.is_empty()
        || target.len() > 8192
        || target.chars().any(|c| c.is_control())
    {
        return Err(AppError::new(
            "invalid_target",
            "Empty, oversized or control characters in target",
        ));
    }
    if is_web_target(target) {
        let uri = url::Url::parse(target).map_err(|e| AppError::new("invalid_uri", e))?;
        if uri.host_str().is_none()
            || !uri.username().is_empty()
            || uri.password().is_some()
            || target.chars().any(char::is_whitespace)
        {
            return Err(AppError::new(
                "invalid_uri",
                "Web addresses need an http(s) host without credentials or whitespace",
            ));
        }
        return Ok(());
    }
    if target.contains("://") {
        let uri = url::Url::parse(target).map_err(|e| AppError::new("invalid_uri", e))?;
        if !matches!(uri.scheme(), "vscode" | "vscode-insiders" | "vscode-remote")
            || uri.query().is_some()
            || uri.fragment().is_some()
            || !uri.username().is_empty()
            || uri.password().is_some()
        {
            return Err(AppError::new("invalid_uri", "Only VS Code folder / remote URIs without query, fragment or credentials are accepted"));
        }
        let host = uri.host_str().unwrap_or_default();
        let remote = if uri.scheme() == "vscode-remote" {
            host
        } else {
            if host != "vscode-remote" && host != "file" {
                return Err(AppError::new(
                    "invalid_uri",
                    "Expected vscode://vscode-remote/... or vscode://file/...",
                ));
            }
            uri.path()
                .trim_start_matches('/')
                .split('/')
                .next()
                .unwrap_or_default()
        };
        if host != "file"
            && !(remote.starts_with("ssh-remote+")
                || remote.starts_with("dev-container+")
                || remote.starts_with("attached-container+")
                || remote.starts_with("wsl+")
                || remote.starts_with("tunnel+"))
        {
            return Err(AppError::new("invalid_uri", "Unsupported remote authority"));
        }
        if host != "file" && remote.ends_with('+') {
            return Err(AppError::new("invalid_uri", "Missing remote host"));
        }
        if uri.path() == "/" || uri.path().is_empty() || (host != "file" && !remote.contains('+')) {
            return Err(AppError::new(
                "invalid_uri",
                "Remote target needs an authority and absolute folder path",
            ));
        }
        if uri.scheme() != "vscode-remote" && host != "file" {
            let suffix = uri
                .path()
                .trim_start_matches('/')
                .strip_prefix(remote)
                .unwrap_or_default();
            if suffix.len() < 2 || remote.ends_with('+') {
                return Err(AppError::new(
                    "invalid_uri",
                    "Missing remote host or folder",
                ));
            }
        }
        return Ok(());
    }
    let path = Path::new(target);
    if !path.is_absolute() {
        return Err(AppError::new(
            "invalid_path",
            "Use an absolute directory or .code-workspace file",
        ));
    }
    // Device namespace paths can address non-files on Windows.
    if target.starts_with("\\\\.\\") || target.starts_with("\\\\?\\GLOBALROOT") {
        return Err(AppError::new(
            "invalid_path",
            "Device paths are not supported",
        ));
    }
    if require_exists {
        let metadata = std::fs::metadata(path).map_err(|e| AppError::new("path_unavailable", e))?;
        if !(metadata.is_dir()
            || (metadata.is_file()
                && path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("code-workspace"))))
        {
            return Err(AppError::new(
                "invalid_path",
                "Select a folder or .code-workspace file",
            ));
        }
    }
    Ok(())
}

fn text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}
pub fn validate(config: &Config) -> Result<()> {
    if config.schema_version != SCHEMA {
        return Err(AppError::new(
            "schema_version",
            "This configuration needs a compatible version of Workspace Harbor",
        ));
    }
    if config
        .updated_at
        .as_ref()
        .is_some_and(|time| chrono::DateTime::parse_from_rfc3339(time).is_err())
    {
        return Err(AppError::new(
            "invalid_config",
            "Invalid configuration timestamp",
        ));
    }
    if config.workspaces.len() > 10000 || config.groups.len() > 1000 || config.tags.len() > 1000 {
        return Err(AppError::new("limit", "Configuration exceeds item limits"));
    }
    let mut ids = HashSet::new();
    for id in config
        .workspaces
        .iter()
        .map(|x| &x.id)
        .chain(config.groups.iter().map(|x| &x.id))
        .chain(config.tags.iter().map(|x| &x.id))
    {
        if uuid::Uuid::parse_str(id).is_err() || !ids.insert(id) {
            return Err(AppError::new(
                "invalid_config",
                "Invalid or duplicate identifier",
            ));
        }
    }
    let groups: HashSet<_> = config.groups.iter().map(|g| &g.id).collect();
    let tags: HashSet<_> = config.tags.iter().map(|g| &g.id).collect();
    for g in &config.groups {
        if !text(&g.name, 160) {
            return Err(AppError::new(
                "invalid_name",
                "Group name must be 1–160 bytes",
            ));
        }
        let mut seen = HashSet::from([&g.id]);
        let mut parent = &g.parent_id;
        while let Some(id) = parent {
            if !groups.contains(id) || !seen.insert(id) {
                return Err(AppError::new(
                    "group_cycle",
                    "Missing parent or circular group tree",
                ));
            }
            parent = &config
                .groups
                .iter()
                .find(|g| &g.id == id)
                .unwrap()
                .parent_id;
        }
    }
    for tag in &config.tags {
        if !text(&tag.name, 80)
            || tag.color.len() != 7
            || !tag.color.starts_with('#')
            || !tag.color[1..].chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(AppError::new("invalid_tag", "Invalid tag name or color"));
        }
    }
    let mut targets = HashSet::new();
    for w in &config.workspaces {
        if !text(&w.name, 240) || w.notes.len() > 10000 {
            return Err(AppError::new(
                "invalid_name",
                "Workspace name or notes exceed limits",
            ));
        }
        validate_target(&w.target, false)?;
        if !targets.insert(target_key(&w.target)) {
            return Err(AppError::new("duplicate_target", &w.target));
        }
        if w.group_id.as_ref().is_some_and(|id| !groups.contains(id))
            || w.tag_ids.iter().any(|id| !tags.contains(id))
            || w.tag_ids.iter().collect::<HashSet<_>>().len() != w.tag_ids.len()
        {
            return Err(AppError::new(
                "invalid_config",
                "Missing group/tag or duplicate tag reference",
            ));
        }
        if w.last_opened
            .as_ref()
            .is_some_and(|d| chrono::DateTime::parse_from_rfc3339(d).is_err())
        {
            return Err(AppError::new(
                "invalid_config",
                "Invalid last-opened timestamp",
            ));
        }
    }
    let s = &config.settings;
    if !["en", "zh"].contains(&s.language.as_str())
        || !["light", "dark", "system"].contains(&s.theme.as_str())
        || s.main_shortcut.len() > 100
        || s.code_path.len() > 8192
        || s.browser_path.len() > 8192
    {
        return Err(AppError::new(
            "invalid_settings",
            "Unsupported language/theme or oversized setting",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_shell_and_extension_uris() {
        assert_eq!(
            target_key("vscode://vscode-remote/ssh-remote+host/a"),
            target_key("vscode-remote://ssh-remote+host/a/")
        );
        for x in [
            "relative/path",
            "vscode://evil/run",
            "vscode://vscode-remote/ssh-remote+host/a?command=foo",
            "vscode://vscode-remote/ssh-remote+/a",
            "ftp://example.com/file",
            "vscode://vscode-remote/ssh-remote+host",
            "vscode-remote://ssh-remote+/home/me",
        ] {
            assert!(validate_target(x, false).is_err(), "{x}");
        }
        for x in [
            "vscode://vscode-remote/ssh-remote+host/home/me",
            "vscode-remote://dev-container+abc/workspaces/app",
            "vscode://file/C:/app",
            "https://example.com/app?tab=1#readme",
            "http://localhost:3000",
        ] {
            assert!(validate_target(x, false).is_ok(), "{x}");
        }
    }
    #[test]
    fn rejects_web_urls_with_spaces() {
        for x in ["https://exa mple.com", "https://example .com"] {
            assert!(validate_target(x, false).is_err(), "{x}");
        }
    }
    #[test]
    fn rejects_cycles_and_duplicate_paths() {
        let id = uuid::Uuid::new_v4().to_string();
        let mut c = Config::default();
        c.groups.push(Group {
            id: id.clone(),
            name: "a".into(),
            parent_id: Some(id),
        });
        assert_eq!(validate(&c).unwrap_err().code, "group_cycle");
        c.groups.clear();
        let w = Workspace {
            id: uuid::Uuid::new_v4().to_string(),
            name: "a".into(),
            target: "vscode-remote://ssh-remote+host/a".into(),
            group_id: None,
            tag_ids: vec![],
            notes: "".into(),
            last_opened: None,
            favorite: false,
            status: WorkspaceStatus::Development,
            open_count: 0,
        };
        c.workspaces.push(w.clone());
        c.workspaces.push(Workspace {
            id: uuid::Uuid::new_v4().to_string(),
            ..w
        });
        assert_eq!(validate(&c).unwrap_err().code, "duplicate_target");
    }
}
