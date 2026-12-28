//! Reads the real project path from Claude Code's session files.
//!
//! Every `<claude home>/projects/<encoded>/*.jsonl` transcript records its
//! working directory as `"cwd":"..."` near the top. That is authoritative,
//! unlike decoding the lossy folder name.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{json, path_decoder};

/// Observed offset of the first `cwd` is under 1 KB; 64 KB leaves ample room.
const HEAD_BYTES: u64 = 64 * 1024;
const MAX_FILES_TRIED: usize = 3;

#[derive(Debug, Default)]
pub struct Sessions {
    /// Latest modification time of any file, approximating "last activity".
    pub last_used: Option<SystemTime>,
    /// Transcripts, newest first.
    transcripts: Vec<PathBuf>,
}

impl Sessions {
    pub fn scan(folder: &Path) -> Self {
        let mut last_used = None;
        let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(md) = entry.metadata() else { continue };
            if !md.is_file() { continue; }
            let Ok(modified) = md.modified() else { continue };
            last_used = last_used.max(Some(modified));
            let path = entry.path();
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("jsonl")) {
                files.push((modified, path));
            }
        }
        files.sort_by(|a, b| b.0.cmp(&a.0));
        Self { last_used, transcripts: files.into_iter().map(|(_, p)| p).collect() }
    }

    /// The recorded project path, or `None` if no transcript has one that
    /// matches `encoded`. The path may no longer exist; the caller checks.
    pub fn project_path(&self, encoded: &str) -> Option<PathBuf> {
        self.transcripts.iter().take(MAX_FILES_TRIED).find_map(|p| {
            let mut head = Vec::new();
            File::open(p).ok()?.take(HEAD_BYTES).read_to_end(&mut head).ok()?;
            matching_cwd(&String::from_utf8_lossy(&head), encoded)
        })
    }
}

/// First `cwd` in `text` that encodes to `encoded`. The match matters because a
/// session may `cd` elsewhere. Quoted text inside a message cannot be mistaken
/// for the key: its quotes are escaped (`\"cwd\":`).
fn matching_cwd(text: &str, encoded: &str) -> Option<PathBuf> {
    const KEY: &str = "\"cwd\":\"";
    let want = path_decoder::normalize(encoded);
    text.match_indices(KEY).find_map(|(at, _)| {
        let literal = string_literal(&text[at + KEY.len() - 1..])?;
        let cwd = json::parse(literal).ok()?.as_str()?.replace('/', "\\");
        // Drive-letter paths only: probing a dead UNC host would stall the menu.
        let b = cwd.as_bytes();
        let has_drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\";
        (has_drive && path_decoder::normalize(&cwd) == want).then(|| PathBuf::from(cwd))
    })
}

/// The JSON string literal (quotes included) at the start of `s`.
fn string_literal(s: &str) -> Option<&str> {
    let mut escaped = false;
    for (i, b) in s.bytes().enumerate().skip(1) {
        match b {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => return Some(&s[..=i]),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_cwd_with_characters_the_decoder_cannot_recover() {
        let line = r#"{"type":"user","cwd":"G:\\Claude\\claude.md enhancement","x":1}"#;
        assert_eq!(
            matching_cwd(line, "G--Claude-claude-md-enhancement"),
            Some(PathBuf::from(r"G:\Claude\claude.md enhancement")),
        );
    }

    #[test]
    fn skips_cwd_that_does_not_match_the_folder() {
        let text = r#"{"cwd":"C:\\evil"}
{"cwd":"C:\\work\\app"}"#;
        assert_eq!(matching_cwd(text, "C--work-app"), Some(PathBuf::from(r"C:\work\app")));
        assert_eq!(matching_cwd(text, "C--other"), None);
    }

    #[test]
    fn ignores_quoted_text_unc_and_truncated_values() {
        assert_eq!(matching_cwd(r#"{"text":"\"cwd\":\"C:\\\\a\""}"#, "C--a"), None);
        assert_eq!(matching_cwd(r#"{"cwd":"\\\\host\\share"}"#, "--host-share"), None);
        assert_eq!(matching_cwd(r#"{"cwd":"C:\\a"#, "C--a"), None);
    }
}
