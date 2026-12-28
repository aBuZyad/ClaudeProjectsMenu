//! Config loader. Reads `config.json` from the install root and validates it.
//!
//! The install root is resolved heuristically: start from the DLL/exe directory,
//! walk upward until we find `config.json`, fall back to `%USERPROFILE%\.claude-terminal`
//! for compatibility with early-adopter installs.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::files;
use super::json::{self, quote as json_str, Value};

pub const MAX_RECENT: u32 = 10;

#[derive(Debug, Clone)]
pub struct Config {
    pub version: String,
    pub menu_labels: MenuLabels,
    pub claude_home: Option<PathBuf>,
    pub max_ambiguous_candidates: u32,
    pub palette: Vec<String>,
    pub icon_size: u32,
    /// Command to run in every newly opened tab; empty = just open the terminal.
    pub open_command: String,
    /// How many recently used projects are listed first.
    pub recent_count: u32,
    /// Ask GitHub once a day whether there is a newer version.
    pub check_for_updates: bool,
    /// The user's choices for single projects, by folder.
    pub projects: Vec<ProjectRule>,
    /// Colors by folder name, from versions before 1.3. Read and kept, not extended.
    pub overrides: HashMap<String, OverrideSpec>,
    pub force_window_id: Option<String>,
    pub install_root: PathBuf,
    pub theme: Theme,
    /// Folder of the user's config file; `None` = nothing is stored.
    pub data_dir: Option<PathBuf>,
}

/// What the user chose for one project. `None` = the general setting or automatic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectRule {
    pub path: PathBuf,
    pub name: Option<String>,
    pub color: Option<String>,
    /// `Some("")` = open only the terminal, whatever the general command is.
    pub command: Option<String>,
    pub pinned: bool,
    pub hidden: bool,
    /// The user added this folder; it is listed even if Claude never ran there.
    pub added: bool,
}

impl ProjectRule {
    pub fn new(path: &Path) -> Self {
        Self { path: path.to_path_buf(), ..Default::default() }
    }
    /// `true` if removing the rule would change nothing.
    pub fn is_default(&self) -> bool {
        *self == Self::new(&self.path)
    }
}

/// Windows paths are compared without case.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

#[derive(Debug, Clone)]
pub struct MenuLabels {
    pub projects_submenu: String,
    pub settings_item: String,
}

#[derive(Debug, Clone, Default)]
pub struct OverrideSpec {
    pub color: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme { Dark, Light, System }

impl Default for Config {
    fn default() -> Self {
        Config {
            version: "unknown".to_string(),
            menu_labels: MenuLabels {
                projects_submenu: "Claude Projects".to_string(),
                settings_item:    "Settings".to_string(),
            },
            claude_home: None,
            max_ambiguous_candidates: 5,
            palette: default_palette(),
            icon_size: 32,
            open_command: String::new(),
            recent_count: 5,
            check_for_updates: true,
            projects: Vec::new(),
            overrides: HashMap::new(),
            force_window_id: None,
            install_root: PathBuf::new(),
            theme: Theme::Dark,
            data_dir: None,
        }
    }
}

impl Config {
    pub fn rule(&self, path: &Path) -> Option<&ProjectRule> {
        self.projects.iter().find(|r| same_path(&r.path, path))
    }

    /// The rule for `path`, created if missing.
    pub fn rule_mut(&mut self, path: &Path) -> &mut ProjectRule {
        let i = self.projects.iter().position(|r| same_path(&r.path, path)).unwrap_or_else(|| {
            self.projects.push(ProjectRule::new(path));
            self.projects.len() - 1
        });
        &mut self.projects[i]
    }
}

pub fn default_palette() -> Vec<String> {
    vec![
        "#E74C3C","#27AE60","#00BFFF","#7CFC00","#FF8C00","#9B59B6",
        "#F1C40F","#1ABC9C","#E67E22","#3498DB","#E91E63","#795548",
        "#00CED1","#FF6347","#4169E1","#32CD32",
    ].into_iter().map(String::from).collect()
}

/// Finds the install root by walking up from `start`, looking for `config.json`.
/// Checks up to 6 ancestors. Returns None if no config is found.
pub fn find_install_root(start: &Path) -> Option<PathBuf> {
    let mut cur = Some(start.to_path_buf());
    for _ in 0..6 {
        let d = cur.as_ref()?;
        if d.join("config.json").is_file() {
            return Some(d.clone());
        }
        cur = d.parent().map(Path::to_path_buf);
    }
    None
}

/// The user-writable data folder, `Buzyacode\ClaudeProjectsMenu` under
/// `%LOCALAPPDATA%`, or under the package's real folder when we run packaged.
/// It is the same folder Windows redirects packaged writes to, named explicitly so
/// that Explorer and the launcher can open it too.
#[cfg(not(test))]
pub fn user_data_dir() -> Option<PathBuf> {
    let local = super::package::local_cache().map(|d| d.join("Local"))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))?;
    Some(local.join("Buzyacode").join("ClaudeProjectsMenu"))
}

/// Unit tests must not touch the user's real settings.
#[cfg(test)]
pub fn user_data_dir() -> Option<PathBuf> { None }

/// Loads config. Precedence:
///   1. `config.json` in the user's data folder.
///   2. Default shipped with the MSIX at `<install_root>\config.json`.
///   3. Built-in defaults (`Config::default()`).
///
/// `install_root` is always set to `install_root_hint` if provided (so icons/ etc.
/// are located relative to the DLL), regardless of which config source was used.
pub fn load(install_root_hint: Option<&Path>) -> Result<Config, ConfigError> {
    load_from(user_data_dir().as_deref(), install_root_hint)
}

/// Same as [`load`], with the user's data folder given explicitly.
pub fn load_from(data_dir: Option<&Path>, install_root_hint: Option<&Path>) -> Result<Config, ConfigError> {
    let mut cfg = Config::default();
    cfg.data_dir = data_dir.map(Path::to_path_buf);
    if let Some(root) = install_root_hint {
        cfg.install_root = root.to_path_buf();
    }
    // The user's file, else the shipped default next to the DLL.
    let candidates = [data_dir, install_root_hint];
    if let Some(file) = candidates.into_iter().flatten().map(|d| d.join("config.json")).find(|f| f.is_file()) {
        let text = fs::read_to_string(&file).map_err(|e| ConfigError::Io(file.clone(), e))?;
        apply_json(&json::parse(&text).map_err(ConfigError::Json)?, &mut cfg);
    }
    Ok(cfg)
}

/// Copies an unreadable `config.json` aside, so saving again cannot destroy it.
/// Returns the copy, or `None` if there was no file.
pub fn keep_damaged_copy(data_dir: &Path) -> std::io::Result<Option<PathBuf>> {
    let file = data_dir.join("config.json");
    if !file.is_file() { return Ok(None); }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let copy = data_dir.join(format!("config.damaged-{secs}.json"));
    fs::copy(&file, &copy)?;
    Ok(Some(copy))
}

/// Writes `cfg` to the user's `config.json`, all or nothing. Returns its path.
pub fn save_user(cfg: &Config) -> Result<PathBuf, ConfigError> {
    let path = cfg.data_dir.as_ref().ok_or(ConfigError::NoUserDir)?.join("config.json");
    files::write_atomic(&path, serialize(cfg).as_bytes()).map_err(|e| ConfigError::Io(path.clone(), e))?;
    Ok(path)
}

pub fn serialize(cfg: &Config) -> String {
    // Hand-rolled JSON writer — keeps us dependency-free and gives us control
    // over formatting (so diffing config.json between versions is readable).
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!("    \"version\": {},\n",        json_str(&cfg.version)));
    s.push_str("    \"menuLabels\": {\n");
    s.push_str(&format!("        \"projectsSubmenu\": {},\n", json_str(&cfg.menu_labels.projects_submenu)));
    s.push_str(&format!("        \"settingsItem\":    {}\n",  json_str(&cfg.menu_labels.settings_item)));
    s.push_str("    },\n");

    s.push_str("    \"discovery\": {\n");
    s.push_str("        \"strategies\": [\n");
    s.push_str("            {\n");
    s.push_str("                \"name\":                   \"claude\",\n");
    s.push_str("                \"enabled\":                true,\n");
    let home = match &cfg.claude_home {
        Some(p) => json_str(&p.display().to_string()),
        None    => "null".into(),
    };
    s.push_str(&format!("                \"claudeHome\":             {},\n", home));
    s.push_str(&format!("                \"maxAmbiguousCandidates\": {}\n",  cfg.max_ambiguous_candidates));
    s.push_str("            }\n");
    s.push_str("        ]\n");
    s.push_str("    },\n");

    s.push_str("    \"coloring\": {\n");
    s.push_str("        \"palette\": [\n");
    for (i, c) in cfg.palette.iter().enumerate() {
        let sep = if i + 1 < cfg.palette.len() { "," } else { "" };
        s.push_str(&format!("            {}{}\n", json_str(c), sep));
    }
    s.push_str("        ],\n");
    s.push_str(&format!("        \"iconSize\": {}\n", cfg.icon_size));
    s.push_str("    },\n");

    s.push_str("    \"menu\": {\n");
    s.push_str(&format!("        \"recentCount\": {}\n", cfg.recent_count));
    s.push_str("    },\n");

    s.push_str("    \"updates\": {\n");
    s.push_str(&format!("        \"check\": {}\n", cfg.check_for_updates));
    s.push_str("    },\n");

    let rules: Vec<String> = cfg.projects.iter().filter(|r| !r.is_default()).map(rule_json).collect();
    if rules.is_empty() {
        s.push_str("    \"projects\": [],\n");
    } else {
        s.push_str(&format!("    \"projects\": [\n        {}\n    ],\n", rules.join(",\n        ")));
    }

    s.push_str("    \"overrides\": {");
    if cfg.overrides.is_empty() {
        s.push_str("},\n");
    } else {
        s.push('\n');
        let mut keys: Vec<&String> = cfg.overrides.keys().collect();
        keys.sort(); // same settings, same text
        for (i, k) in keys.iter().enumerate() {
            let ov = &cfg.overrides[*k];
            let mut fields: Vec<String> = Vec::new();
            if let Some(c) = &ov.color { fields.push(format!("\"color\": {}", json_str(c))); }
            let sep = if i + 1 < keys.len() { "," } else { "" };
            s.push_str(&format!("        {}: {{ {} }}{}\n", json_str(k), fields.join(", "), sep));
        }
        s.push_str("    },\n");
    }

    s.push_str("    \"terminal\": {\n");
    s.push_str(&format!("        \"openCommand\":   {},\n", json_str(&cfg.open_command)));
    let fwid = match &cfg.force_window_id {
        Some(v) => json_str(v),
        None    => "null".into(),
    };
    s.push_str(&format!("        \"forceWindowId\": {}\n", fwid));
    s.push_str("    },\n");

    s.push_str("    \"gui\": {\n");
    let theme = match cfg.theme {
        Theme::Dark   => "\"dark\"",
        Theme::Light  => "\"light\"",
        Theme::System => "\"system\"",
    };
    s.push_str(&format!("        \"theme\": {}\n", theme));
    s.push_str("    }\n");
    s.push_str("}\n");
    s
}

fn rule_json(r: &ProjectRule) -> String {
    let mut fields = vec![format!("\"path\": {}", json_str(&r.path.to_string_lossy()))];
    for (key, value) in [("name", &r.name), ("color", &r.color), ("command", &r.command)] {
        if let Some(v) = value { fields.push(format!("\"{key}\": {}", json_str(v))); }
    }
    for (key, on) in [("pinned", r.pinned), ("hidden", r.hidden), ("added", r.added)] {
        if on { fields.push(format!("\"{key}\": true")); }
    }
    format!("{{ {} }}", fields.join(", "))
}

fn rule_from(v: &Value) -> Option<ProjectRule> {
    let text = |key: &str| v.get(key).and_then(Value::as_str).map(String::from);
    let on = |key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
    Some(ProjectRule {
        path: text("path").filter(|p| !p.is_empty())?.into(),
        name: text("name").filter(|n| !n.trim().is_empty()),
        color: text("color"),
        command: text("command"),
        pinned: on("pinned"),
        hidden: on("hidden"),
        added: on("added"),
    })
}

fn apply_json(v: &Value, cfg: &mut Config) {
    if let Some(s) = v.get("version").and_then(Value::as_str) {
        cfg.version = s.to_string();
    }
    if let Some(ml) = v.get("menuLabels") {
        if let Some(s) = ml.get("projectsSubmenu").and_then(Value::as_str) { cfg.menu_labels.projects_submenu = s.to_string(); }
        if let Some(s) = ml.get("settingsItem").and_then(Value::as_str)    { cfg.menu_labels.settings_item    = s.to_string(); }
    }

    // discovery.strategies[] — find the "claude" strategy
    if let Some(strategies) = v.get("discovery").and_then(|d| d.get("strategies")).and_then(Value::as_array) {
        for strat in strategies {
            if strat.get("name").and_then(Value::as_str) == Some("claude") {
                if let Some(home) = strat.get("claudeHome").and_then(Value::as_str) {
                    if !home.is_empty() { cfg.claude_home = Some(PathBuf::from(home)); }
                }
                if let Some(n) = strat.get("maxAmbiguousCandidates").and_then(Value::as_i64) {
                    cfg.max_ambiguous_candidates = n.max(1).min(100) as u32;
                }
            }
        }
    }

    if let Some(coloring) = v.get("coloring") {
        if let Some(arr) = coloring.get("palette").and_then(Value::as_array) {
            let pal: Vec<String> = arr.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect();
            if !pal.is_empty() { cfg.palette = pal; }
        }
        if let Some(n) = coloring.get("iconSize").and_then(Value::as_i64) {
            cfg.icon_size = n.max(8).min(256) as u32;
        }
    }

    if let Some(n) = v.get("menu").and_then(|m| m.get("recentCount")).and_then(Value::as_i64) {
        cfg.recent_count = n.clamp(0, MAX_RECENT as i64) as u32;
    }
    if let Some(on) = v.get("updates").and_then(|u| u.get("check")).and_then(Value::as_bool) {
        cfg.check_for_updates = on;
    }
    if let Some(rules) = v.get("projects").and_then(Value::as_array) {
        cfg.projects = rules.iter().filter_map(rule_from).collect();
    }

    if let Some(overrides) = v.get("overrides").and_then(Value::as_object) {
        for (k, ov) in overrides {
            let color = ov.get("color").and_then(Value::as_str).map(String::from);
            match ov.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()) {
                // Before 1.3 a folder was added by name + path; now it is a rule.
                Some(path) => {
                    let rule = cfg.rule_mut(Path::new(path));
                    rule.added = true;
                    rule.name.get_or_insert_with(|| k.clone());
                    if rule.color.is_none() { rule.color = color; }
                }
                None => { cfg.overrides.insert(k.clone(), OverrideSpec { color }); }
            }
        }
    }

    if let Some(term) = v.get("terminal") {
        cfg.force_window_id = term.get("forceWindowId").and_then(Value::as_str).map(String::from);
        if let Some(c) = term.get("openCommand").and_then(Value::as_str) { cfg.open_command = c.to_string(); }
    }

    if let Some(gui) = v.get("gui") {
        if let Some(t) = gui.get("theme").and_then(Value::as_str) {
            cfg.theme = match t {
                "light"  => Theme::Light,
                "system" => Theme::System,
                _        => Theme::Dark,
            };
        }
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Io(PathBuf, std::io::Error),
    Json(json::JsonError),
    NoUserDir,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(p, e)  => write!(f, "read {}: {}", p.display(), e),
            Self::Json(e)   => write!(f, "{}", e),
            Self::NoUserDir => write!(f, "cannot resolve %LOCALAPPDATA%"),
        }
    }
}

impl std::error::Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::test_dir::TestDir;

    #[test]
    fn default_is_populated() {
        let c = Config::default();
        assert_eq!(c.icon_size, 32);
        assert!(!c.palette.is_empty());
        assert!(c.overrides.is_empty());
    }

    #[test]
    fn applies_sample_json() {
        let src = r##"{
            "version": "1.0.0",
            "menuLabels": {
                "openHere": "Open here",
                "projectsSubmenu": "My Projects"
            },
            "discovery": {
                "strategies": [
                    { "name": "claude", "enabled": true, "claudeHome": "G:\\Claude\\.claude",
                      "markStaleProjects": false, "maxAmbiguousCandidates": 3 }
                ]
            },
            "coloring": {
                "palette": ["#111111", "#222222"],
                "iconSize": 48
            },
            "overrides": {
                "0day": { "color": "#E74C3C" },
                "custom": { "path": "D:\\custom" }
            },
            "terminal": { "forceWindowId": "new" },
            "gui": { "theme": "light" }
        }"##;
        let v = json::parse(src).unwrap();
        let mut cfg = Config::default();
        apply_json(&v, &mut cfg);

        assert_eq!(cfg.version, "1.0.0");
        assert_eq!(cfg.menu_labels.projects_submenu, "My Projects");
        assert_eq!(cfg.claude_home, Some(PathBuf::from(r"G:\Claude\.claude")));
        assert_eq!(cfg.max_ambiguous_candidates, 3);
        assert_eq!(cfg.palette, vec!["#111111".to_string(), "#222222".to_string()]);
        assert_eq!(cfg.icon_size, 48);
        assert_eq!(cfg.overrides["0day"].color.as_deref(), Some("#E74C3C"));
        // An old name + path override becomes a rule for that folder.
        assert!(!cfg.overrides.contains_key("custom"));
        let custom = cfg.rule(Path::new(r"d:\CUSTOM")).unwrap();
        assert!(custom.added);
        assert_eq!(custom.name.as_deref(), Some("custom"));
        assert_eq!(cfg.force_window_id.as_deref(), Some("new"));
        assert_eq!(cfg.theme, Theme::Light);
    }

    #[test]
    fn empty_json_keeps_defaults() {
        let v = json::parse("{}").unwrap();
        let mut cfg = Config::default();
        apply_json(&v, &mut cfg);
        assert_eq!(cfg.icon_size, 32);
        assert_eq!(cfg.theme, Theme::Dark);
    }

    #[test]
    fn icon_size_is_clamped() {
        let v = json::parse(r##"{"coloring":{"iconSize": 9999}}"##).unwrap();
        let mut cfg = Config::default();
        apply_json(&v, &mut cfg);
        assert_eq!(cfg.icon_size, 256);
    }

    #[test]
    fn saved_settings_load_back_unchanged() {
        let t = TestDir::new("config_round_trip");
        let mut cfg = Config { data_dir: Some(t.path().into()), ..Config::default() };
        cfg.open_command = r#"claude --model "opus" 'x'"#.into();
        cfg.recent_count = 3;
        cfg.check_for_updates = false;
        cfg.overrides.insert("old".into(), OverrideSpec { color: Some("#010203".into()) });
        *cfg.rule_mut(Path::new(r"C:\work\مشروع")) = ProjectRule {
            path: r"C:\work\مشروع".into(),
            name: Some("My \"app\"".into()),
            color: Some("#112233".into()),
            command: Some(String::new()),
            pinned: true, hidden: false, added: true,
        };
        cfg.rule_mut(Path::new(r"C:\untouched")); // default rules are not written
        save_user(&cfg).unwrap();

        let back = load_from(Some(t.path()), None).unwrap();
        assert_eq!(back.projects, cfg.projects[..1]);
        assert!(!back.check_for_updates);
        assert_eq!(serialize(&back), serialize(&cfg));
    }

    #[test]
    fn damaged_settings_are_reported_and_can_be_kept() {
        let t = TestDir::new("config_damaged");
        assert_eq!(keep_damaged_copy(t.path()).unwrap(), None);
        fs::write(t.path().join("config.json"), "{ \"gui\": ").unwrap();
        assert!(matches!(load_from(Some(t.path()), None), Err(ConfigError::Json(_))));
        let copy = keep_damaged_copy(t.path()).unwrap().unwrap();
        save_user(&Config { data_dir: Some(t.path().into()), ..Config::default() }).unwrap();
        assert_eq!(fs::read_to_string(copy).unwrap(), "{ \"gui\": ");
        assert!(load_from(Some(t.path()), None).is_ok());
    }
}
