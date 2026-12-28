//! `IEnumExplorerCommand` that yields Settings + every discovered project.
//!
//! On first cascade open the enumerator runs a full discovery (config read +
//! BFS path decoding for every Claude session folder). That is comparatively
//! expensive — ~100-500ms on a machine with ~30 tracked projects — so Windows
//! shows its "Loading..." placeholder while we build the list.
//!
//! To keep subsequent opens snappy, we cache the built `Project` list in a
//! process-wide static with a short TTL. The cascade header itself is re-created
//! on every menu open (each gets a new `RootCommand`), but the discovery result
//! persists across them for the TTL window, so the second/third open finishes in
//! single-digit milliseconds.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::{implement, Result};
use windows::Win32::Foundation::{E_FAIL, S_FALSE, S_OK};
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IEnumExplorerCommand_Impl, IExplorerCommand,
};

use crate::commands::heading::HeadingCommand;
use crate::commands::project::ProjectCommand;
use crate::commands::settings::SettingsCommand;
use crate::commands::update::UpdateCommand;
use crate::dll_exports::ModuleRef;
use crate::logic::config::{self, Config};
use crate::logic::discovery::{self, Project};
use crate::logic::{icon, update};

/// Discovery cache: (built_at, config_hash_snapshot, projects).
/// We invalidate on TTL expiry OR when the config's critical fields change.
static DISCOVERY_CACHE: Mutex<Option<(Instant, u64, Vec<Project>)>> =
    Mutex::new(None);

const DISCOVERY_TTL: Duration = Duration::from_secs(10);

fn discovery_cache_key(cfg: &Config) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    config::serialize(cfg).hash(&mut h);
    h.finish()
}

fn discover_cached(cfg: &Config) -> Vec<Project> {
    let key = discovery_cache_key(cfg);
    {
        let guard = DISCOVERY_CACHE.lock().unwrap();
        if let Some((ts, cached_key, projects)) = guard.as_ref() {
            if *cached_key == key && ts.elapsed() < DISCOVERY_TTL {
                return projects.clone();
            }
        }
    }
    // Cache miss — compute and store.
    let projects = discovery::discover_all(cfg);
    let mut guard = DISCOVERY_CACHE.lock().unwrap();
    *guard = Some((Instant::now(), key, projects.clone()));
    projects
}

/// Plain data for one menu entry. COM may use the enumerator from any thread, so it
/// holds these and creates the COM object only when the entry is handed out.
#[derive(Clone)]
enum Item {
    Settings(SettingsCommand),
    Update(UpdateCommand),
    Project(ProjectCommand),
    Heading(&'static str),
}

impl Item {
    fn to_command(&self) -> IExplorerCommand {
        match self {
            Item::Settings(c) => c.clone().into(),
            Item::Update(c)   => c.clone().into(),
            Item::Project(c)  => c.clone().into(),
            Item::Heading(t)  => HeadingCommand { title: t, module: ModuleRef::new() }.into(),
        }
    }
}

#[implement(IEnumExplorerCommand)]
pub struct SubmenuEnumerator {
    items: Vec<Item>,
    index: AtomicUsize,
    _module: ModuleRef,
}

impl SubmenuEnumerator {
    pub fn new(config: &Config) -> Self {
        let items = build_items(config);
        Self { items, index: AtomicUsize::new(0), _module: ModuleRef::new() }
    }
}

fn build_items(config: &Config) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();

    // Settings first.
    let settings_icon = config.install_root.join("icons").join("settings.ico");
    let settings_icon_str = if settings_icon.is_file() {
        Some(settings_icon.display().to_string())
    } else {
        None
    };
    let settings_cmd = SettingsCommand {
        label:        config.menu_labels.settings_item.clone(),
        icon_path:    settings_icon_str,
        install_root: config.install_root.clone(),
        module:       ModuleRef::new(),
    };
    out.push(Item::Settings(settings_cmd));

    // Next to Settings, because the end of a long list would hide it.
    if let Some(version) = config.data_dir.as_deref().filter(|_| config.check_for_updates).and_then(update::available) {
        let icon = config.install_root.join("icons").join("update.ico");
        out.push(Item::Update(UpdateCommand {
            version,
            icon_path: icon.is_file().then(|| icon.display().to_string()),
            module:    ModuleRef::new(),
        }));
    }

    // All discovered projects — uses process-wide cache with 10s TTL so the
    // second+ cascade open is ~instant instead of running BFS on every project.
    //
    // Stale fragments stay `hidden: true` and are harmless; Settings removes them.
    let (projects, first_group) = discovery::menu_order(discover_cached(config), config.recent_count as usize);

    let headings = headings(&projects, first_group);
    for (i, p) in projects.into_iter().enumerate() {
        if let Some((top, rest)) = headings {
            if i == 0 { out.push(Item::Heading(top)); }
            if i == first_group { out.push(Item::Heading(rest)); }
        }
        let icon_path_str = icon::circle_icon(&config.install_root, &p.color, config.icon_size)
            .map(|f| f.display().to_string());
        let cmd = ProjectCommand {
            name:            p.name,
            path:            p.path,
            color:           p.color,
            icon_path:       icon_path_str,
            command:         p.command,
            force_window_id: config.force_window_id.clone(),
            data_dir:        config.data_dir.clone(),
            module:          ModuleRef::new(),
        };
        out.push(Item::Project(cmd));
    }

    out
}

/// Titles of the two groups, or `None` if there is only one group.
fn headings(projects: &[Project], first_group: usize) -> Option<(&'static str, &'static str)> {
    if first_group == 0 || first_group >= projects.len() { return None; }
    let pinned = projects[..first_group].iter().filter(|p| p.pinned).count();
    let top = match pinned {
        0 => "Recent",
        n if n == first_group => "Pinned",
        _ => "Pinned and recent",
    };
    Some((top, "Other projects"))
}

impl IEnumExplorerCommand_Impl for SubmenuEnumerator_Impl {
    fn Next(
        &self,
        celt: u32,
        puicommand: *mut Option<IExplorerCommand>,
        pcelt_fetched: *mut u32,
    ) -> windows_core::HRESULT {
        if puicommand.is_null() {
            return E_FAIL;
        }
        unsafe {
            if !pcelt_fetched.is_null() {
                *pcelt_fetched = 0;
            }

            let mut idx = self.index.load(Ordering::Relaxed);
            let mut fetched: u32 = 0;

            for i in 0..celt {
                if idx >= self.items.len() { break; }
                let item = self.items[idx].to_command();
                // The caller's array is uninitialized: write without dropping.
                puicommand.add(i as usize).write(Some(item));
                idx += 1;
                fetched += 1;
            }

            self.index.store(idx, Ordering::Relaxed);
            if !pcelt_fetched.is_null() {
                *pcelt_fetched = fetched;
            }

            if fetched == celt { S_OK } else { S_FALSE }
        }
    }

    fn Skip(&self, celt: u32) -> Result<()> {
        let new_idx = self.index.load(Ordering::Relaxed).saturating_add(celt as usize).min(self.items.len());
        self.index.store(new_idx, Ordering::Relaxed);
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        self.index.store(0, Ordering::Relaxed);
        Ok(())
    }

    fn Clone(&self) -> Result<IEnumExplorerCommand> {
        let clone = SubmenuEnumerator {
            items: self.items.clone(),
            index: AtomicUsize::new(self.index.load(Ordering::Relaxed)),
            _module: ModuleRef::new(),
        };
        Ok(IEnumExplorerCommand::from(clone))
    }
}

// Suppress clippy warning for the unused param name; required by trait signature.
#[allow(unused_variables)]
const fn _suppress_dead() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn projects(pinned: &[bool]) -> Vec<Project> {
        pinned.iter().map(|&pinned| Project { pinned, ..Default::default() }).collect()
    }

    #[test]
    fn groups_get_titles_only_when_there_are_two() {
        let title = |pinned: &[bool], first| headings(&projects(pinned), first).map(|h| h.0);
        assert_eq!(title(&[false, false, false], 2), Some("Recent"));
        assert_eq!(title(&[true, false, false], 1), Some("Pinned"));
        assert_eq!(title(&[true, false, false], 2), Some("Pinned and recent"));
        assert_eq!(title(&[false, false], 0), None);
        assert_eq!(title(&[false, false], 2), None);
        assert_eq!(title(&[], 0), None);
    }
}
