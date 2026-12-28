//! Gives every project a color that no other project has, while the palette lasts,
//! and remembers it so that adding a project never changes the others.
//!
//! Remembered colors live in `colors.json` in the data folder: `{ "<path>": "#RRGGBB" }`.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::discovery::Project;
use super::{files, fnv_hash, json};

const FILE: &str = "colors.json";
/// Beyond this, projects that are no longer found are forgotten.
const MAX_REMEMBERED: usize = 500;

pub type Remembered = BTreeMap<String, String>;

pub fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

pub fn load(data_dir: &Path) -> Remembered {
    // Missing or damaged: colors are simply chosen again.
    let Ok(text) = fs::read_to_string(data_dir.join(FILE)) else { return Remembered::new() };
    let Ok(root) = json::parse(&text) else { return Remembered::new() };
    root.as_object().into_iter().flatten()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
        .collect()
}

pub fn save(data_dir: &Path, remembered: &Remembered) -> std::io::Result<()> {
    let lines: Vec<String> = remembered.iter()
        .map(|(k, v)| format!("  {}: {}", json::quote(k), json::quote(v)))
        .collect();
    files::write_atomic(&data_dir.join(FILE), format!("{{\n{}\n}}\n", lines.join(",\n")).as_bytes())
}

/// Fills in `color` where it is empty; a color that is already set was chosen by the
/// user and is kept. Returns whether `remembered` changed.
pub fn assign(projects: &mut [Project], palette: &[String], remembered: &mut Remembered) -> bool {
    let before = remembered.clone();
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let mut uses: Vec<usize> = palette.iter()
        .map(|c| projects.iter().filter(|p| same(&p.color, c)).count())
        .collect();

    for p in projects.iter_mut().filter(|p| p.color.is_empty()) {
        let Some(old) = remembered.get(&key(&p.path)) else { continue };
        if let Some(i) = palette.iter().position(|c| same(c, old)) {
            p.color = palette[i].clone();
            uses[i] += 1;
        }
    }

    // Projects in use choose first, so they keep the color they had before colors
    // were remembered.
    let mut rest: Vec<&mut Project> = projects.iter_mut().filter(|p| p.color.is_empty()).collect();
    rest.sort_by_key(|p| (p.hidden, Reverse(p.last_used)));
    for p in rest {
        if palette.is_empty() {
            p.color = "#888888".into();
            continue;
        }
        let start = fnv_hash::fnv1a_32(&p.folder_name()) as usize % palette.len();
        // `min_by_key` returns the first minimum, so the hash color wins when free.
        let i = (0..palette.len())
            .map(|k| (start + k) % palette.len())
            .min_by_key(|&i| uses[i])
            .unwrap_or(start);
        uses[i] += 1;
        p.color = palette[i].clone();
        remembered.insert(key(&p.path), p.color.clone());
    }

    if remembered.len() > MAX_REMEMBERED {
        remembered.retain(|k, _| projects.iter().any(|p| key(&p.path) == *k));
    }
    *remembered != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::test_dir::TestDir;
    use std::collections::HashSet;
    use std::path::PathBuf;

    fn project(name: &str) -> Project {
        Project { name: name.into(), path: PathBuf::from(r"C:\w").join(name), ..Default::default() }
    }
    fn palette(n: usize) -> Vec<String> { (0..n).map(|i| format!("#0000{i:02X}")).collect() }
    fn colors(ps: &[Project]) -> Vec<String> { ps.iter().map(|p| p.color.clone()).collect() }

    #[test]
    fn no_color_repeats_while_another_is_free() {
        let mut ps: Vec<Project> = (0..16).map(|i| project(&format!("p{i}"))).collect();
        assert!(assign(&mut ps, &palette(16), &mut Remembered::new()));
        assert_eq!(colors(&ps).iter().collect::<HashSet<_>>().len(), 16);

        // More projects than colors: used as evenly as possible.
        let mut ps: Vec<Project> = (0..20).map(|i| project(&format!("p{i}"))).collect();
        assign(&mut ps, &palette(8), &mut Remembered::new());
        for c in palette(8) {
            assert!((2..=3).contains(&ps.iter().filter(|p| p.color == c).count()));
        }
    }

    #[test]
    fn a_new_project_does_not_change_the_others() {
        let mut memory = Remembered::new();
        let mut ps: Vec<Project> = (0..5).map(|i| project(&format!("p{i}"))).collect();
        assign(&mut ps, &palette(8), &mut memory);
        let first = colors(&ps);

        let mut again: Vec<Project> = [project("new"), project("other")].into();
        again.extend((0..5).map(|i| project(&format!("p{i}"))));
        assert!(assign(&mut again, &palette(8), &mut memory));
        assert_eq!(colors(&again[2..]), first);
        assert_eq!(colors(&again).iter().collect::<HashSet<_>>().len(), 7);

        for p in &mut again { p.color.clear(); }
        assert!(!assign(&mut again, &palette(8), &mut memory), "nothing new to remember");
    }

    #[test]
    fn chosen_colors_are_kept_and_avoided() {
        let mut ps = vec![project("a"), project("b")];
        ps[0].color = "#000001".into();
        assign(&mut ps, &palette(2), &mut Remembered::new());
        assert_eq!(colors(&ps), ["#000001", "#000000"]);
        // A color that left the palette is replaced.
        let mut memory = Remembered::from([(key(&ps[1].path), "#ABCDEF".to_string())]);
        ps[1].color.clear();
        assign(&mut ps, &palette(2), &mut memory);
        assert_eq!(ps[1].color, "#000000");
        assign(&mut [project("x")], &[], &mut Remembered::new());
    }

    #[test]
    fn memory_survives_a_round_trip_and_damage() {
        let t = TestDir::new("colors");
        let m = Remembered::from([(r#"c:\"مشروع""#.to_string(), "#123456".to_string())]);
        save(t.path(), &m).unwrap();
        assert_eq!(load(t.path()), m);
        fs::write(t.path().join(FILE), "{ broken").unwrap();
        assert!(load(t.path()).is_empty());
    }
}
