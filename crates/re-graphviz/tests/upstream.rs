//! The upstream bookkeeping stays true. `UPSTREAM` says which Graphviz revision the port follows and
//! `UPSTREAM_PATHS` lists the upstream files it was taken from; a daily workflow watches exactly those paths. If a
//! file is moved or a new one is ported and these are not updated, the watch quietly watches the wrong thing.

use std::path::PathBuf;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(name: &str) -> String {
    std::fs::read_to_string(crate_dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The data lines of `UPSTREAM_PATHS`: not comments, not blank.
fn watched() -> Vec<Vec<String>> {
    read("UPSTREAM_PATHS").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| l.split('\t').map(str::to_string).collect()).collect()
}

#[test]
fn the_baseline_names_a_repository_a_branch_a_tag_and_a_full_commit() {
    let text = read("UPSTREAM");
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(&format!("{key}="))).unwrap_or_else(|| panic!("UPSTREAM has no {key}=")).trim().to_string();
    assert!(get("REPOSITORY").starts_with("https://"));
    assert!(!get("BRANCH").is_empty() && !get("TAG").is_empty());
    let commit = get("COMMIT");
    assert!(commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()), "COMMIT must be a full 40-character id: {commit}");
}

#[test]
fn every_watched_path_names_an_upstream_file_a_rust_file_that_exists_and_what_was_taken() {
    let rows = watched();
    assert!(!rows.is_empty(), "nothing is watched");
    for r in &rows {
        assert!(r.len() >= 3, "a row needs <upstream path> TAB <Rust file> TAB <what was taken>: {r:?}");
        assert!(r[0].starts_with("lib/") && r[0].ends_with(".c"), "not a Graphviz source path: {}", r[0]);
        assert!(crate_dir().join("../..").join(&r[1]).is_file(), "{} names {} but there is no such file (moved or renamed?)", r[0], r[1]);
        assert!(!r[2].trim().is_empty(), "{}: say what was taken", r[0]);
        if let Some(evidence) = r.get(3) {
            assert!(evidence.split_whitespace().all(|e| matches!(e, "H" | "C" | "O")), "{}: evidence is H, C and/or O: {evidence}", r[0]);
        }
    }
}

#[test]
fn every_ported_source_file_is_watched_and_credits_graphviz() {
    let listed: Vec<String> = watched().into_iter().filter_map(|r| r.get(1).cloned()).collect();
    for f in std::fs::read_dir(crate_dir().join("src")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".rs") && n != "lib.rs") {
        assert!(listed.contains(&format!("crates/re-graphviz/src/{f}")), "{f} is ported code but UPSTREAM_PATHS does not list what it was taken from");
        let header: String = read(&format!("src/{f}")).lines().take(30).collect::<Vec<_>>().join("\n");
        assert!(
            header.contains("Graphviz") && header.contains("Eclipse Public License") && header.contains("UPSTREAM"),
            "{f}: the header must credit Graphviz, name the licence as recorded in NOTICE, and point at UPSTREAM"
        );
    }
}
