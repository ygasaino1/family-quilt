//! The `AGENTS.md` files stay true. They are for developers (the guide for AI assistants is a different file), they stay
//! short enough to be read, and the repository paths they name still exist: restructuring is exactly when such text rots.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn agents_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() && !matches!(name.as_str(), ".git" | "target" | "node_modules") {
                walk(&p, out);
            } else if name == "AGENTS.md" {
                out.push(p);
            }
        }
    }
    let mut v = vec![];
    walk(&root(), &mut v);
    v.sort();
    v
}

#[test]
fn claude_code_gets_the_same_file_through_a_one_line_import() {
    assert_eq!(std::fs::read_to_string(root().join("CLAUDE.md")).unwrap().trim(), "@AGENTS.md");
}

#[test]
fn the_developers_file_is_not_a_copy_of_the_assistants_guide() {
    let md = std::fs::read_to_string(root().join("AGENTS.md")).unwrap();
    assert_ne!(md, family_review::guide::GUIDE, "AGENTS.md is for coding agents; the MCP guide is crates/review/src/guide.md");
    assert!(md.contains("crates/review/src/guide.md"), "it should say where the assistants' guide is");
}

#[test]
fn every_area_the_root_file_points_at_has_its_own_file() {
    for dir in ["crates/store", "crates/review", "crates/server", "crates/layout", "crates/re-graphviz", "web"] {
        assert!(root().join(dir).join("AGENTS.md").is_file(), "{dir} has no AGENTS.md");
    }
}

#[test]
fn every_agents_file_is_short_enough_to_be_read() {
    for f in agents_files() {
        let lines = std::fs::read_to_string(&f).unwrap().lines().count();
        assert!(lines <= 200, "{} has {lines} lines; the guidance for these files is under 200", f.display());
    }
}

#[test]
fn every_repository_path_an_agents_file_names_exists() {
    let roots = ["crates/", "web/", "docs/", "tools/", "dist/", ".github/"];
    let mut checked = 0;
    for f in agents_files() {
        let dir = f.parent().unwrap().to_path_buf();
        let text = std::fs::read_to_string(&f).unwrap();
        for token in text.split(|c: char| !(c.is_ascii_alphanumeric() || "_./-".contains(c))) {
            let t = token.trim_end_matches(['.', '-']);
            if !roots.iter().any(|r| t.starts_with(r)) {
                continue;
            }
            checked += 1;
            // Named from the repository root, or (in an area's own file) from that area's directory.
            assert!(root().join(t).exists() || dir.join(t).exists(), "{} names `{t}`, which does not exist", f.strip_prefix(root()).unwrap().display());
        }
    }
    assert!(checked > 40, "the path check found only {checked} paths: is it still looking at the right text?");
}
