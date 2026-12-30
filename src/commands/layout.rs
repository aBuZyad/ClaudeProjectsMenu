//! What the menu shows, and in which place.
//!
//! Windows creates every place separately, on each right-click, before the menu is even
//! opened. They must agree on one list, so the first one builds it for all.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::UI::Shell::IExplorerCommand;

use super::menu::{MenuCommand, UnusedPlace};
use super::settings::SettingsCommand;
use super::tab::TabCommand;
use super::update::UpdateCommand;
use crate::dll_exports::ModuleRef;
use crate::interop::PLACES;
use crate::logic::config::{self, Config, MAX_RECENT};
use crate::logic::discovery::{self, Project};
use crate::logic::dll_path::dll_folder;
use crate::logic::{icon, terminal::Tab, update};

const SETTINGS: usize = 0;
const UPDATE: usize = 1;
const TOOLS: usize = 2;
const FIRST_PROJECT: usize = 3;
const OTHER_PROJECTS: usize = FIRST_PROJECT + DIRECT;
/// Projects that can stand in the first level.
const DIRECT: usize = MAX_RECENT as usize;
const _: () = assert!(OTHER_PROJECTS + 1 == PLACES);

/// Long enough for all places of one right-click, too short to show old settings.
const KEEP: Duration = Duration::from_secs(2);
/// A project on a disconnected network drive can take many seconds. The right-click menu
/// must not wait for that.
const PATIENCE: Duration = Duration::from_millis(400);

/// Plain data for one entry. COM may use our objects from any thread, so they hold these
/// and create the COM object of an entry only when it is handed out.
#[derive(Debug, Clone)]
pub enum Item {
    Settings { label: String, icon: Option<String>, install_root: std::path::PathBuf },
    Update { version: update::Version, icon: Option<String> },
    Tab { tab: Tab, icon: Option<String> },
    Menu { title: &'static str, icon: Option<String>, entries: Entries },
}

#[derive(Debug, Clone)]
pub enum Entries {
    Ready(Vec<Item>),
    /// Every project, looked up when the menu is opened.
    AllProjects,
}

impl Item {
    pub fn to_command(&self) -> IExplorerCommand {
        let module = ModuleRef::new();
        match self.clone() {
            Item::Settings { label, icon, install_root } =>
                SettingsCommand { label, icon_path: icon, install_root, module }.into(),
            Item::Update { version, icon } => UpdateCommand { version, icon_path: icon, module }.into(),
            Item::Tab { tab, icon } => TabCommand { tab, icon_path: icon, module }.into(),
            Item::Menu { title, icon, entries } => MenuCommand { title, icon_path: icon, entries, module }.into(),
        }
    }
}

type Layout = [Option<Item>; PLACES];

/// The command for `place` in the menu that is being opened.
pub fn command_at(place: usize) -> IExplorerCommand {
    static CURRENT: Mutex<Option<(Instant, Arc<Layout>)>> = Mutex::new(None);
    let layout = {
        let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
        match current.as_ref().filter(|(built, _)| built.elapsed() < KEEP) {
            Some((_, layout)) => layout.clone(),
            None => {
                let cfg = load_config();
                let layout = Arc::new(arrange(&cfg, find_projects(&cfg, PATIENCE)));
                *current = Some((Instant::now(), layout.clone()));
                layout
            }
        }
    };
    match layout.get(place) {
        Some(Some(item)) => item.to_command(),
        _ => UnusedPlace { module: ModuleRef::new() }.into(),
    }
}

fn load_config() -> Config {
    let start = dll_folder().unwrap_or_else(|| ".".into());
    // install_root = the folder with our DLL, for the icons.
    let root = config::find_install_root(&start).unwrap_or(start);
    config::load(Some(&root)).unwrap_or_else(|_| {
        // Damaged settings: the menu still works, and Settings explains it.
        Config { install_root: root, data_dir: config::user_data_dir(), ..Config::default() }
    })
}

/// All projects, or `None` if that takes longer than `patience`.
fn find_projects(cfg: &Config, patience: Duration) -> Option<Vec<Project>> {
    /// A search that got stuck; no second one is started beside it.
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::AcqRel) { return None; }
    let (sender, receiver) = mpsc::channel();
    let (cfg, module) = (cfg.clone(), ModuleRef::new());
    let search = std::thread::spawn(move || {
        let _module = module; // the DLL must stay loaded until the thread ends
        let projects = discovery::discover_all(&cfg);
        BUSY.store(false, Ordering::Release);
        let _ = sender.send(projects);
    });
    let projects = receiver.recv_timeout(patience).ok()?;
    let _ = search.join();
    Some(projects)
}

/// `projects` is `None` if they are not known yet.
fn arrange(cfg: &Config, projects: Option<Vec<Project>>) -> Layout {
    let mut places: Layout = [const { None }; PLACES];
    let icon = |name: &str| shipped_icon(cfg, name);

    places[SETTINGS] = Some(Item::Settings {
        label: cfg.settings_label.clone(),
        icon: icon("settings.ico"),
        install_root: cfg.install_root.clone(),
    });
    places[UPDATE] = cfg.data_dir.as_deref().filter(|_| cfg.check_for_updates).and_then(update::available)
        .map(|version| Item::Update { version, icon: icon("update.ico") });

    let tools: Vec<Item> = cfg.menu_tools().map(|t| tab_item(cfg, Tab {
        name: t.name.trim().into(),
        folder: None,
        color: t.color.clone(),
        command: t.command.clone(),
        icon: None,
        window_id: cfg.force_window_id.clone(),
        data_dir: cfg.data_dir.clone(),
    })).collect();
    if !tools.is_empty() {
        places[TOOLS] = Some(Item::Menu { title: "Tools", icon: icon("tools.ico"), entries: Entries::Ready(tools) });
    }

    let menu = |title, entries| Some(Item::Menu { title, icon: icon("projects.ico"), entries });
    let Some(projects) = projects else {
        places[OTHER_PROJECTS] = menu("Projects", Entries::AllProjects);
        return places;
    };
    let (projects, first_group) = discovery::menu_order(projects, cfg.recent_count as usize);
    // A second menu is not worth a click if everything fits here.
    let direct = if projects.len() <= DIRECT { projects.len() } else { first_group.min(DIRECT) };
    let mut items = projects.into_iter().map(|p| project_item(cfg, p));
    for place in &mut places[FIRST_PROJECT..FIRST_PROJECT + direct] { *place = items.next(); }
    let others: Vec<Item> = items.collect();
    if !others.is_empty() {
        places[OTHER_PROJECTS] = menu(if direct == 0 { "Projects" } else { "Other projects" }, Entries::Ready(others));
    }
    places
}

/// Every project, however long it takes.
pub fn all_projects() -> Vec<Item> {
    let cfg = load_config();
    discovery::menu_order(discovery::discover_all(&cfg), cfg.recent_count as usize).0
        .into_iter().map(|p| project_item(&cfg, p)).collect()
}

fn project_item(cfg: &Config, p: Project) -> Item {
    tab_item(cfg, Tab {
        name: p.name,
        folder: Some(p.path),
        color: p.color,
        command: p.command,
        icon: p.icon,
        window_id: cfg.force_window_id.clone(),
        data_dir: cfg.data_dir.clone(),
    })
}

fn tab_item(cfg: &Config, tab: Tab) -> Item {
    let icon = tab.icon.clone().or_else(|| icon::circle_icon(&cfg.install_root, &tab.color)).map(|f| f.display().to_string());
    Item::Tab { tab, icon }
}

fn shipped_icon(cfg: &Config, name: &str) -> Option<String> {
    let file: &Path = &cfg.install_root.join("icons").join(name);
    file.is_file().then(|| file.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::config::Tool;
    use crate::logic::test_dir::TestDir;
    use std::time::SystemTime;

    fn projects(count: usize) -> Vec<Project> {
        (0..count).map(|i| Project {
            name: format!("p{i}"),
            path: format!(r"C:\p{i}").into(),
            color: "#112233".into(),
            last_used: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1000 - i as u64)),
            ..Project::default()
        }).collect()
    }

    fn name(item: &Item) -> String {
        match item {
            Item::Settings { label, .. } => label.clone(),
            Item::Update { version, .. } => format!("Update {version}"),
            Item::Tab { tab, .. } => tab.name.clone(),
            Item::Menu { title, entries: Entries::Ready(e), .. } =>
                format!("{title}: {}", e.iter().map(name).collect::<Vec<_>>().join(" ")),
            Item::Menu { title, entries: Entries::AllProjects, .. } => format!("{title}: later"),
        }
    }

    fn shown(cfg: &Config, projects: Option<Vec<Project>>) -> Vec<String> {
        arrange(cfg, projects).iter().flatten().map(name).collect()
    }

    #[test]
    fn a_chosen_picture_replaces_the_circle() {
        let mut list = projects(1);
        list[0].icon = Some(r"C:\i.ico".into());
        let layout = arrange(&Config::default(), Some(list));
        let Some(Item::Tab { tab, icon }) = &layout[FIRST_PROJECT] else { panic!("no project") };
        assert_eq!(icon.as_deref(), Some(r"C:\i.ico"));
        assert_eq!(tab.icon.as_deref(), Some(Path::new(r"C:\i.ico")));
    }

    #[test]
    fn recent_projects_come_first_and_the_others_get_a_menu() {
        let cfg = Config { recent_count: 2, ..Config::default() };
        let mut list = projects(10);
        list[9].pinned = true;
        list[1].hidden = true;
        assert_eq!(shown(&cfg, Some(list)), ["Settings", "p9", "p0", "p2", "Other projects: p3 p4 p5 p6 p7 p8"]);
    }

    #[test]
    fn a_few_projects_need_no_second_menu() {
        let cfg = Config { recent_count: 2, ..Config::default() };
        assert_eq!(shown(&cfg, Some(projects(8))).len(), 1 + 8);
        assert_eq!(shown(&cfg, Some(vec![])), ["Settings"]);
    }

    #[test]
    fn pinned_projects_without_room_move_to_the_second_menu() {
        let mut list = projects(11);
        for p in &mut list { p.pinned = true; }
        let shown = shown(&Config::default(), Some(list));
        assert_eq!(shown.len(), 1 + 8 + 1);
        assert_eq!(shown[9].matches('p').count(), 3 + 1, "{}", shown[9]);
    }

    #[test]
    fn without_recent_projects_there_is_one_menu() {
        let cfg = Config { recent_count: 0, ..Config::default() };
        assert!(shown(&cfg, Some(projects(9)))[1].starts_with("Projects: p"));
    }

    #[test]
    fn a_slow_search_does_not_hold_up_the_menu() {
        assert_eq!(shown(&Config::default(), None), ["Settings", "Projects: later"]);
    }

    #[test]
    fn tools_show_only_when_usable_and_wanted() {
        let tool = |name: &str, command: &str| Tool { name: name.into(), command: command.into(), color: "#112233".into() };
        let mut cfg = Config { tools: vec![tool("", "x"), tool("y", " ")], ..Config::default() };
        assert_eq!(shown(&cfg, Some(vec![])), ["Settings"]);
        cfg.tools.push(tool(" My IP ", "ipconfig"));
        assert_eq!(shown(&cfg, Some(projects(1))), ["Settings", "Tools: My IP", "p0"]);
        cfg.show_tools = false;
        assert_eq!(shown(&cfg, Some(vec![])), ["Settings"]);
    }

    #[test]
    fn a_newer_version_is_in_the_menu_unless_turned_off() {
        let t = TestDir::new("menu_update");
        update::record(t.path(), update::Version::parse("9999.0.0")).unwrap();
        let mut cfg = Config { data_dir: Some(t.path().into()), ..Config::default() };
        assert_eq!(shown(&cfg, Some(vec![])), ["Settings", "Update 9999.0.0"]);
        cfg.check_for_updates = false;
        assert_eq!(shown(&cfg, Some(vec![])), ["Settings"]);
    }
}
