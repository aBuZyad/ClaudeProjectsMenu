//! Decodes Claude Code's encoded project-folder names back to real filesystem paths.
//!
//! Claude replaces every non-alphanumeric character of the path with `-`, which
//! is irreversible. This decoder is therefore only the FALLBACK for sessions
//! whose real path is not recorded (see `session`): it walks the filesystem and
//! collects every folder chain whose normalized names spell the encoded name.
//!
//! Because the result is a guess, two rules apply:
//!   - Only folders with a trusted owner are followed, so another local user
//!     cannot redirect or hide an entry by planting a look-alike folder.
//!   - One `Decoder` covers a whole discovery pass: listings are cached and the
//!     total work is capped, so a huge directory cannot stall the menu.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::trust;

/// Largest directory we are willing to list; bigger ones are treated as unreadable.
const MAX_DIR_ENTRIES: usize = 50_000;
/// Directory entries read per discovery pass, over all encoded names.
const MAX_TOTAL_ENTRIES: usize = 200_000;
/// Search states visited per discovery pass, over all encoded names.
const MAX_TOTAL_STATES: usize = 20_000;

#[derive(Debug, Clone)]
pub enum Decoded {
    Resolved(PathBuf),
    Ambiguous(Vec<PathBuf>),
    NotFound,
    Invalid,
}

type Children = HashMap<String, Vec<PathBuf>>;

pub struct Decoder {
    is_trusted: fn(&Path) -> bool,
    max_dir_entries: usize,
    entries_left: usize,
    states_left: usize,
    listings: HashMap<PathBuf, Option<Rc<Children>>>,
}

impl Default for Decoder {
    fn default() -> Self {
        Self {
            is_trusted: trust::is_trusted_owner,
            max_dir_entries: MAX_DIR_ENTRIES,
            entries_left: MAX_TOTAL_ENTRIES,
            states_left: MAX_TOTAL_STATES,
            listings: HashMap::new(),
        }
    }
}

/// Applies Claude's folder-name encoding, lower-cased because Windows paths are
/// case-insensitive. One dash per UTF-16 unit, matching JavaScript's `replace`.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else {
            for _ in 0..c.len_utf16() { out.push('-'); }
        }
    }
    out
}

impl Decoder {
    /// Decodes an encoded name like `C--Users-Bob-My-App`
    /// into the real path (if the folder exists).
    pub fn decode(&mut self, encoded: &str, max_ambiguous: usize) -> Decoded {
        let bytes = encoded.as_bytes();
        if bytes.len() < 3 || bytes[1] != b'-' || bytes[2] != b'-' || !bytes[0].is_ascii_alphabetic() {
            return Decoded::Invalid;
        }
        let root = PathBuf::from(format!("{}:\\", (bytes[0] as char).to_ascii_uppercase()));
        if !root.is_dir() {
            return Decoded::NotFound;
        }
        self.search(root, &normalize(&encoded[3..]), max_ambiguous)
    }

    /// BFS over (folder, unmatched rest of the name). `None` = fully matched.
    fn search(&mut self, root: PathBuf, name: &str, max_ambiguous: usize) -> Decoded {
        if name.is_empty() {
            return Decoded::Resolved(root);
        }
        let mut queue: VecDeque<(PathBuf, Option<&str>)> = VecDeque::from([(root, Some(name))]);
        let mut visited: HashSet<(PathBuf, usize)> = HashSet::new();
        let mut resolved: Vec<PathBuf> = Vec::new();

        while let Some((folder, rest)) = queue.pop_front() {
            if resolved.len() > max_ambiguous { break; }
            let Some(rest) = rest else {
                if !resolved.contains(&folder) { resolved.push(folder); }
                continue;
            };
            if !visited.insert((folder.clone(), rest.len())) { continue; }

            // An unfinished search could miss a second match and report a wrong
            // "unique" result, so running out of budget means "not found".
            if self.states_left == 0 { return Decoded::NotFound; }
            self.states_left -= 1;

            let Some(children) = self.children(&folder) else { continue };

            let cuts = rest.match_indices('-').map(|(i, _)| i).chain(Some(rest.len()));
            for cut in cuts {
                let Some(matches) = children.get(&rest[..cut]) else { continue };
                let next = (cut < rest.len()).then(|| &rest[cut + 1..]);
                for path in matches {
                    if (self.is_trusted)(path) {
                        queue.push_back((path.clone(), next));
                    }
                }
            }
        }

        match resolved.len() {
            0 => Decoded::NotFound,
            1 => Decoded::Resolved(resolved.remove(0)),
            _ => {
                resolved.sort();
                Decoded::Ambiguous(resolved)
            }
        }
    }

    /// Cached `normalized name -> full paths` for the immediate subfolders.
    fn children(&mut self, folder: &Path) -> Option<Rc<Children>> {
        if let Some(cached) = self.listings.get(folder) {
            return cached.clone();
        }
        let listed = self.list(folder).map(Rc::new);
        self.listings.insert(folder.to_path_buf(), listed.clone());
        listed
    }

    fn list(&mut self, folder: &Path) -> Option<Children> {
        let limit = self.max_dir_entries.min(self.entries_left);
        let mut map = Children::new();
        for entry in fs::read_dir(folder).ok()?.enumerate().map(|(i, e)| (i < limit).then_some(e)) {
            let entry = entry?; // over the limit: give up on this folder
            self.entries_left -= 1;
            let Ok(entry) = entry else { continue };
            // Junctions and symlinks report `is_dir() == false`, so loops are impossible.
            if !entry.file_type().is_ok_and(|t| t.is_dir()) { continue; }
            let name = normalize(&entry.file_name().to_string_lossy());
            map.entry(name).or_default().push(entry.path());
        }
        Some(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::test_dir::TestDir;

    fn decoder(is_trusted: fn(&Path) -> bool) -> Decoder {
        Decoder { is_trusted, ..Decoder::default() }
    }

    #[test]
    fn invalid_input_is_rejected() {
        let mut d = Decoder::default();
        assert!(matches!(d.decode("", 5), Decoded::Invalid));
        assert!(matches!(d.decode("not-encoded", 5), Decoded::Invalid));
        assert!(matches!(d.decode("1--x", 5), Decoded::Invalid));
    }

    #[test]
    fn non_existent_drive_yields_not_found() {
        // Assumes drive Z: is not mapped on the developer machine.
        assert!(matches!(Decoder::default().decode("Z--Users-whatever", 5), Decoded::NotFound));
    }

    #[test]
    fn matches_dots_underscores_and_spaces() {
        let t = TestDir::new("decode_chars");
        let want = t.mkdir(r"my_src\claude.md enhancement");
        t.mkdir("my"); // must not match: a leftover "-" is not a full match
        match decoder(|_| true).search(t.path().into(), "my-src-claude-md-enhancement", 5) {
            Decoded::Resolved(p) => assert_eq!(p, want),
            other => panic!("{other:?}"),
        }
        assert!(matches!(decoder(|_| true).search(t.path().into(), "my-", 5), Decoded::NotFound));
    }

    #[test]
    fn two_trusted_matches_are_ambiguous() {
        let t = TestDir::new("decode_ambiguous");
        t.mkdir(r"a\b");
        t.mkdir("a b");
        assert!(matches!(decoder(|_| true).search(t.path().into(), "a-b", 5), Decoded::Ambiguous(v) if v.len() == 2));
    }

    /// Security regression: a planted look-alike can neither replace the real
    /// project nor hide it by making the name ambiguous.
    #[test]
    fn untrusted_folders_are_ignored() {
        fn not_planted(p: &Path) -> bool { !p.to_string_lossy().contains("bob-src") }
        let t = TestDir::new("decode_planted");
        t.mkdir(r"bob-src\pay-svc");
        assert!(matches!(decoder(not_planted).search(t.path().into(), "bob-src-pay-svc", 5), Decoded::NotFound));

        let real = t.mkdir(r"bob\src\pay-svc");
        match decoder(not_planted).search(t.path().into(), "bob-src-pay-svc", 5) {
            Decoded::Resolved(p) => assert_eq!(p, real),
            other => panic!("{other:?}"),
        }
    }

    /// Security regression: work is bounded and never yields a partial answer.
    #[test]
    fn exhausted_budget_yields_not_found() {
        let t = TestDir::new("decode_budget");
        for i in 0..10 { t.mkdir(&format!("x{i}")); }
        let root = || t.path().to_path_buf();

        let mut d = Decoder { max_dir_entries: 5, ..decoder(|_| true) };
        assert!(matches!(d.search(root(), "x1", 5), Decoded::NotFound));

        let mut d = Decoder { states_left: 0, ..decoder(|_| true) };
        assert!(matches!(d.search(root(), "x1", 5), Decoded::NotFound));

        // Listings are cached: many names cost one enumeration of the root.
        let mut d = Decoder { entries_left: 10, ..decoder(|_| true) };
        for i in 0..10 {
            assert!(matches!(d.search(root(), &format!("x{i}"), 5), Decoded::Resolved(_)));
        }
    }
}
