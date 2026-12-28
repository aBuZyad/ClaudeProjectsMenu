//! Pure-Rust core: config, path decoder, color hash, auto-exclude, discovery, terminal.
//! Mostly `std`-only; `dll_path` and the Windows branch of `terminal` touch the
//! `windows` crate for module-handle lookups that are inherently OS-specific.

pub mod auto_exclude;
pub mod colors;
pub mod config;
pub mod discovery;
pub mod dll_path;
pub mod files;
pub mod fnv_hash;
pub mod folder_dialog;
pub mod icon;
pub mod json;
pub mod notice;
pub mod package;
pub mod path_decoder;
pub mod session;
pub mod terminal;
#[cfg(test)]
pub(crate) mod test_dir;
pub mod trust;
pub mod update;
pub mod wt_fragment;
