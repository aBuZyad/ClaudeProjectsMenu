// Integration test against the live filesystem on the developer machine.
//
// This test is gated by the CLAUDE_HOME_TEST env var so it only runs when a
// real Claude projects folder is available. On CI / other machines it's a no-op.
//
// Run manually:
//   CLAUDE_HOME_TEST=G:\Claude\.claude cargo test --test live_discovery -- --nocapture

use claude_projects_menu::logic::{config::Config, discovery};

#[test]
fn discovers_real_claude_projects_when_available() {
    let Ok(home) = std::env::var("CLAUDE_HOME_TEST") else {
        println!("CLAUDE_HOME_TEST not set; skipping live discovery test");
        return;
    };

    let mut cfg = Config::default();
    cfg.claude_home = Some(home.into());

    let projects = discovery::discover_all(&cfg);

    println!("Discovered {} projects from {}", projects.len(), std::env::var("CLAUDE_HOME_TEST").unwrap());
    for p in &projects {
        println!("  {:<35} [{}]  -> {}", p.name, p.color, p.path.display());
    }

    // The real machine is expected to have at least one project.
    assert!(!projects.is_empty(), "expected at least one project from live Claude home");

    // Every project should have a non-empty name and a real directory.
    for p in &projects {
        assert!(!p.name.is_empty(), "project has empty name");
        assert!(p.path.is_dir(), "project path does not exist: {}", p.path.display());
        assert!(p.color.starts_with('#') && p.color.len() == 7, "bad color: {}", p.color);
    }

    // Auto-exclusion: none of the results should be the user profile itself.
    if let Ok(up) = std::env::var("USERPROFILE") {
        let up_path = std::path::PathBuf::from(up);
        for p in &projects {
            assert_ne!(p.path, up_path, "USERPROFILE should be auto-excluded");
        }
    }
}
