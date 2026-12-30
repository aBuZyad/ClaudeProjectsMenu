//! Discovery orchestrator: reads Claude's session store, decodes paths, filters,
//! and applies the user's choices, names and colors. [`menu_order`] arranges the
//! result for the menu.
//!
//! Sources:
//!   - Claude `.claude/projects/` (primary, auto-discovered)
//!   - Folders the user added in Settings (`ProjectRule::added`)
//!
//! Each entry's path comes from its session transcripts; entries without one fall
//! back to decoding the folder name, restricted to folders with a trusted owner.
//!
//! Filters:
//!   - Stale entries (path no longer exists on disk) → skipped
//!   - Ambiguous entries (multiple valid decodings) → skipped (too fragile to commit)
//!   - Auto-excluded paths (home, drive roots, system and temp folders) → skipped
//!   - Duplicates by full path → only first occurrence kept

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::auto_exclude;
use super::colors;
use super::config::Config;
use super::icon;
use super::path_decoder::{Decoded, Decoder};
use super::session::Sessions;
use super::trust;

#[derive(Debug, Clone, Default)]
pub struct Project {
    /// Shown in the menu and as the tab title; unique unless the user chose otherwise.
    pub name: String,
    pub path: PathBuf,
    pub color: String,
    pub last_used: Option<SystemTime>,
    /// Command to run in the new tab; empty = just the terminal.
    pub command: String,
    /// The picture the user chose, if its file is there.
    pub icon: Option<PathBuf>,
    pub pinned: bool,
    pub hidden: bool,
}

impl Project {
    pub fn folder_name(&self) -> String {
        self.path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

/// Claude's home directory and how it was found.
struct Home {
    path: PathBuf,
    /// Found by looking at drive roots, where any local user may create folders.
    guessed: bool,
}

/// Resolves Claude's home directory.
///
/// Semantics:
///   - If `configured` is `Some(path)`, we only accept that path. No fallbacks.
///     (User explicitly set it; silently using a different location would be surprising.)
///   - If `configured` is `None`, we auto-detect: `CLAUDE_CONFIG_DIR` (Claude Code's
///     own variable), `CLAUDE_HOME` (legacy, ours), `%USERPROFILE%\.claude`, then
///     `<drive>:\Claude\.claude`. Any local user can create that last one, so it
///     must pass the ownership check at every level.
pub fn find_claude_home(configured: Option<&Path>) -> Option<PathBuf> {
    find_home(configured).map(|h| h.path)
}

fn find_home(configured: Option<&Path>) -> Option<Home> {
    let known = |path: PathBuf| Home { path, guessed: false };
    if let Some(p) = configured {
        return has_projects(p).then(|| known(p.to_path_buf()));
    }

    let env_path = |var: &str| std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute());
    [
        env_path("CLAUDE_CONFIG_DIR"),
        env_path("CLAUDE_HOME"),
        env_path("USERPROFILE").map(|p| p.join(".claude")),
    ]
    .into_iter()
    .flatten()
    .find(|p| has_projects(p))
    .map(known)
    .or_else(|| {
        (b'A'..=b'Z')
            .map(|letter| PathBuf::from(format!("{}:\\", letter as char)))
            .filter(|root| !auto_exclude::is_on_network(root))
            .find_map(|root| shared_root_home(&root, trust::is_trusted_owner))
            .map(|path| Home { path, guessed: true })
    })
}

fn has_projects(p: &Path) -> bool {
    p.join("projects").is_dir()
}

/// `<root>\Claude\.claude`, only if every folder down to `projects` is trusted.
fn shared_root_home(root: &Path, is_trusted: fn(&Path) -> bool) -> Option<PathBuf> {
    let base = root.join("Claude");
    let home = base.join(".claude");
    (has_projects(&home) && [&base, &home, &home.join("projects")].into_iter().all(|p| is_trusted(p)))
        .then_some(home)
}

/// Enumerates all usable projects, hidden ones included, sorted by name. Newly
/// chosen colors are remembered in the user's data folder.
pub fn discover_all(config: &Config) -> Vec<Project> {
    let Some(dir) = &config.data_dir else { return discover_preview(config) };
    let mut remembered = colors::load(dir);
    let mut projects = discover(config, &auto_exclude::temp_roots());
    if colors::assign(&mut projects, &config.palette, &mut remembered) {
        // On failure the same colors are simply worked out again next time.
        let _ = colors::save(dir, &remembered);
    }
    projects
}

/// Same list, for settings that are not saved yet: nothing is remembered.
pub fn discover_preview(config: &Config) -> Vec<Project> {
    let mut remembered = config.data_dir.as_deref().map(colors::load).unwrap_or_default();
    let mut projects = discover(config, &auto_exclude::temp_roots());
    colors::assign(&mut projects, &config.palette, &mut remembered);
    projects
}

/// The visible projects in menu order, and how many of them form the first group:
/// pinned ones, then the most recently used.
pub fn menu_order(projects: Vec<Project>, recent_count: usize) -> (Vec<Project>, usize) {
    let (mut first, mut rest): (Vec<_>, Vec<_>) =
        projects.into_iter().filter(|p| !p.hidden).partition(|p| p.pinned);
    let mut times: Vec<SystemTime> = rest.iter().filter_map(|p| p.last_used).collect();
    times.sort_by(|a, b| b.cmp(a));
    times.truncate(recent_count);
    if let Some(oldest) = times.last() {
        let (mut recent, others): (Vec<_>, Vec<_>) =
            rest.into_iter().partition(|p| p.last_used.is_some_and(|t| t >= *oldest));
        recent.sort_by(|a, b| b.last_used.cmp(&a.last_used));
        first.append(&mut recent);
        rest = others;
    }
    let count = first.len();
    first.append(&mut rest);
    (first, count)
}

/// Finds the projects and applies the user's choices. `color` stays empty unless
/// the user chose one.
fn discover(config: &Config, temp_roots: &[PathBuf]) -> Vec<Project> {
    let mut out: Vec<Project> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let excluded = auto_exclude::excluded_paths();
    // One decoder per pass: it carries the listing cache and the work budget.
    let mut decoder = Decoder::default();

    if let Some(home) = find_home(config.claude_home.as_deref()) {
        for entry in fs::read_dir(home.path.join("projects")).into_iter().flatten().flatten() {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) { continue; }
            // In a shared location someone else may have planted this entry.
            if home.guessed && !trust::is_trusted_owner(&entry.path()) { continue; }
            let encoded = entry.file_name().to_string_lossy().to_string();

            let sessions = Sessions::scan(&entry.path());
            let real_path = match sessions.project_path(&encoded) {
                Some(p) if is_available(&p) => p,
                // Recorded but gone: stale. Guessing here could only find an
                // unrelated (or planted) folder.
                Some(_) => continue,
                None => match decoder.decode(&encoded, config.max_ambiguous_candidates as usize) {
                    Decoded::Resolved(p) => p,
                    _ => continue, // stale, ambiguous, or invalid: skip
                },
            };

            if auto_exclude::is_excluded(&real_path, &excluded)
                || auto_exclude::is_under(&real_path, temp_roots)
                || (home.guessed && !trust::is_trusted_owner(&real_path))
                || !seen.insert(colors::key(&real_path))
            {
                continue;
            }
            out.push(Project { path: real_path, last_used: sessions.last_used, ..Default::default() });
        }
    }

    for rule in config.projects.iter().filter(|r| r.added) {
        if is_available(&rule.path) && seen.insert(colors::key(&rule.path)) {
            out.push(Project { path: rule.path.clone(), ..Default::default() });
        }
    }

    for p in &mut out {
        let folder = p.folder_name();
        let rule = config.rule(&p.path);
        p.color = rule.and_then(|r| r.color.clone())
            .or_else(|| config.overrides.get(&folder).and_then(|o| o.color.clone()))
            .unwrap_or_default();
        p.command = rule.and_then(|r| r.command.clone()).unwrap_or_else(|| config.open_command.clone());
        p.icon = config.data_dir.as_deref().zip(rule.and_then(|r| r.icon.as_deref()))
            .and_then(|(dir, name)| icon::chosen_icon(dir, name));
        p.pinned = rule.is_some_and(|r| r.pinned);
        p.hidden = rule.is_some_and(|r| r.hidden);
        p.name = rule.and_then(|r| r.name.clone()).unwrap_or_default();
    }
    name_projects(&mut out);
    out.sort_by_key(|p| (p.name.to_lowercase(), colors::key(&p.path)));
    out
}

/// Names each unnamed project after its folder, adding the parent folder where two
/// would look the same.
fn name_projects(projects: &mut [Project]) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for p in projects.iter() {
        let shown = if p.name.is_empty() { p.folder_name() } else { p.name.clone() };
        *counts.entry(shown.to_lowercase()).or_default() += 1;
    }
    let mut taken: HashSet<String> =
        projects.iter().filter(|p| !p.name.is_empty()).map(|p| p.name.to_lowercase()).collect();
    for p in projects.iter_mut().filter(|p| p.name.is_empty()) {
        let folder = p.folder_name();
        let mut name = folder.clone();
        if counts[&folder.to_lowercase()] > 1 {
            let parent = p.path.parent();
            name = match parent.and_then(Path::file_name) {
                Some(dir) => format!("{folder} ({})", dir.to_string_lossy()),
                None => format!("{folder} ({})", parent.unwrap_or(&p.path).display()),
            };
            if taken.contains(&name.to_lowercase()) {
                name = format!("{folder} ({})", parent.unwrap_or(&p.path).display());
            }
        }
        taken.insert(name.to_lowercase());
        p.name = name;
    }
}

/// Whether the folder exists. Network folders are assumed to: checking could stall
/// the menu, and opening one reports the problem.
fn is_available(p: &Path) -> bool {
    auto_exclude::is_on_network(p) || p.is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::path_decoder;
    use crate::logic::test_dir::TestDir;

    #[test]
    fn no_claude_home_yields_empty_list() {
        let mut cfg = Config::default();
        cfg.claude_home = Some(PathBuf::from(r"Z:\definitely-not-a-real-path-12345"));
        let projects = discover_all(&cfg);
        assert!(projects.is_empty());
    }

    #[test]
    fn added_folders_follow_their_rule() {
        let t = TestDir::new("added");
        let dir = t.mkdir("SelfTest");
        let mut cfg = Config { claude_home: Some(r"Z:\does-not-exist".into()), ..Config::default() };
        cfg.open_command = "general".into();
        cfg.rule_mut(&dir).added = true;
        cfg.rule_mut(&t.path().join("gone")).added = true;
        cfg.rule_mut(Path::new(r"\\no-such-host\share\net")).added = true;

        let started = std::time::Instant::now();
        let found = discover_preview(&cfg);
        assert!(started.elapsed().as_millis() < 1000, "network folders must not be probed");
        let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["net", "SelfTest"]);
        assert_eq!(found[1].command, "general");

        let rule = cfg.rule_mut(&dir);
        (rule.name, rule.color) = (Some("Mine".into()), Some("#ABCDEF".into()));
        (rule.command, rule.hidden) = (Some(String::new()), true);
        let found = discover_preview(&cfg);
        assert_eq!((found[0].name.as_str(), found[0].color.as_str()), ("Mine", "#ABCDEF"));
        assert!(found[0].command.is_empty() && found[0].hidden);
    }

    #[test]
    fn folders_with_the_same_name_get_distinct_names() {
        let mut ps: Vec<Project> = [r"C:\work\app", r"C:\old\App", r"D:\old\app", r"C:\work\site", r"E:\app"]
            .map(|p| Project { path: p.into(), ..Default::default() }).into();
        name_projects(&mut ps);
        let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["app (work)", "App (old)", r"app (D:\old)", "site", r"app (E:\)"]);
    }

    #[test]
    fn menu_shows_pinned_then_recent_then_the_rest() {
        let p = |name: &str, used: u64, pinned: bool, hidden: bool| Project {
            name: name.into(), pinned, hidden,
            last_used: (used > 0).then(|| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(used)),
            ..Default::default()
        };
        let all = vec![
            p("a", 10, false, false), p("b", 40, false, false), p("c", 0, false, false),
            p("d", 30, false, false), p("e", 5, true, false), p("f", 99, false, true),
        ];
        let order = |n| {
            let (list, first) = menu_order(all.clone(), n);
            (list.iter().map(|p| p.name.as_str()).collect::<String>(), first)
        };
        assert_eq!(order(2), ("ebdac".to_string(), 3));
        assert_eq!(order(0), ("eabcd".to_string(), 1));
        assert_eq!(order(9), ("ebdac".to_string(), 4));
    }

    /// Security regression: a planted `<drive>:\Claude\.claude` is not adopted.
    #[test]
    fn shared_root_home_requires_trusted_owner_at_every_level() {
        let t = TestDir::new("shared_home");
        t.mkdir(r"Claude\.claude\projects");
        assert!(shared_root_home(t.path(), |_| true).is_some());
        assert!(shared_root_home(t.path(), |_| false).is_none());
        assert!(shared_root_home(t.path(), |p| !p.ends_with("projects")).is_none());
    }

    /// Security regression: a moved project must not resolve to a look-alike.
    #[test]
    fn stale_recorded_path_is_skipped_and_live_one_is_used() {
        let t = TestDir::new("recorded_path");
        let live = t.mkdir("my_app.v2");
        let gone = t.path().join("gone app");
        t.mkdir("gone-app"); // same encoding as the missing project
        for p in [&live, &gone] {
            let dir = t.mkdir(&format!(r"home\projects\{}", path_decoder::normalize(&p.to_string_lossy())));
            let line = format!(r#"{{"cwd":"{}"}}"#, p.to_string_lossy().replace('\\', r"\\"));
            fs::write(dir.join("s.jsonl"), line).unwrap();
        }
        let cfg = Config { claude_home: Some(t.path().join("home")), ..Config::default() };
        let found: Vec<PathBuf> = discover(&cfg, &[]).into_iter().map(|p| p.path).collect();
        assert_eq!(found, [live]);
        // The same project counts as temporary once its parent is a temp folder.
        assert!(discover(&cfg, &[t.path().to_path_buf()]).is_empty());
    }
}
