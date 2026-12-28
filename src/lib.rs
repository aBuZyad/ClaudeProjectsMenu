//! ClaudeProjectsMenu — Windows 11 shell extension.
//!
//! Compiles into `claude_projects_menu.dll`. Explorer.exe loads it, asks for
//! `IExplorerCommand` implementations, and renders the "Claude Projects"
//! menu with the user's tools and all discovered Claude Code projects as colored WT tabs.

pub mod logic;
pub mod interop;
pub mod commands;
pub mod class_factory;
pub mod dll_exports;
