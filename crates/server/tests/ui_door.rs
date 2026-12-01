//! The human's door (`/api`): it refuses forged hosts and cross-site requests, reports field errors as 422, keeps edits
//! logged and undoable, and offers the settings snippets and backups.

mod common;

use common::*;
use serde_json::{json, Value};

#[tokio::test(flavor = "multi_thread")]
async fn api_door_rejects_forged_host_and_missing_or_foreign_fetch_site() {
    let s = start().await;
    let p = s.port;
    let host = format!("127.0.0.1:{p}");
    // No Sec-Fetch-Site (a script or curl): refused.
    assert_eq!(raw(p, &req("GET", "/api/status", &[("Host", &host)], None)).0, 403);
    // Other sites in a browser: refused.
    for site in ["cross-site", "same-site", ""] {
        assert_eq!(raw(p, &req("GET", "/api/status", &[("Host", &host), ("Sec-Fetch-Site", site)], None)).0, 403, "{site}");
    }
    // Forged Host (DNS rebinding) is refused even with a good Sec-Fetch-Site.
    for bad in ["evil.example.com", "evil.example.com:80", "127.0.0.1.evil.com", "localhost.evil.com:9", ""] {
        assert_eq!(raw(p, &req("GET", "/api/status", &[("Host", bad), ("Sec-Fetch-Site", "same-origin")], None)).0, 403, "host {bad:?}");
    }
    // A foreign Origin is refused too.
    assert_eq!(raw(p, &req("GET", "/api/status", &[("Host", &host), ("Sec-Fetch-Site", "same-origin"), ("Origin", "http://evil.example.com")], None)).0, 403);
    // Allowed: same-origin and none, with 127.0.0.1 or localhost (with or without port).
    for (h, site) in [(host.as_str(), "same-origin"), (host.as_str(), "none"), ("localhost", "same-origin"), ("localhost:5173", "same-origin")] {
        assert_eq!(raw(p, &req("GET", "/api/status", &[("Host", h), ("Sec-Fetch-Site", site)], None)).0, 200, "{h} {site}");
    }
    // The agent token does not open the browser door.
    let auth = format!("Bearer {TOKEN}");
    assert_eq!(raw(p, &req("GET", "/api/status", &[("Host", &host), ("Authorization", &auth)], None)).0, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn field_errors_come_back_as_422() {
    let s = start().await;
    let (st, r) = agent(s.port, "POST", "/agent/v1/proposals", "bot", Some(&json!({"summary": "x", "people": [{"given_name": "A", "sex": "Q"}]}).to_string()));
    assert_eq!(st, 422);
    let paths: Vec<&str> = r["error"]["fields"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert!(paths.contains(&"$.people[0].sex") && paths.contains(&"$.people[0].ref"), "{paths:?}");
    // Oversized body.
    let big = format!("{{\"summary\": \"{}\"}}", "x".repeat(1_100_000));
    assert_eq!(agent(s.port, "POST", "/agent/v1/proposals", "bot", Some(&big)).0, 413);
    // Malformed JSON is a 4xx, not a crash.
    let (st, _) = agent(s.port, "POST", "/agent/v1/proposals", "bot", Some("{nope"));
    assert!((400..500).contains(&st));
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_snippets_and_backup() {
    let s = start().await;
    let p = s.port;
    let (st, v) = ui(p, "GET", "/api/settings/agent", None);
    assert_eq!(st, 200);
    assert_eq!(v["token"], TOKEN);
    assert!(v["mcp_url"].as_str().unwrap().ends_with("/agent/mcp"));
    assert!(v["claude_desktop_config"].as_str().unwrap().contains("--mcp-stdio"));
    assert!(v["claude_code_http"].as_str().unwrap().contains("--transport http"));
    let (_, t) = ui(p, "POST", "/api/settings/agent/test", None);
    assert_eq!(t["tools"].as_array().unwrap().len(), 8);
    let (st, head, body) = raw(p, &req("GET", "/api/backup", &[("Host", &format!("127.0.0.1:{p}")), ("Sec-Fetch-Site", "same-origin")], None));
    assert_eq!(st, 200);
    assert!(head.contains("attachment"));
    assert!(body.starts_with("SQLite format 3"), "backup is a SQLite file");
}

#[tokio::test(flavor = "multi_thread")]
async fn human_edits_are_logged_and_undoable() {
    let s = start().await;
    let p = s.port;
    let gid = first_person_id(&s.st);
    let (st, _) = ui(p, "PATCH", &format!("/api/people/{gid}"), Some(&json!({"note": "hello", "birth_date": "1900"}).to_string()));
    assert_eq!(st, 200);
    let (st, e) = ui(p, "PATCH", &format!("/api/people/{gid}"), Some(&json!({"status": "pending"}).to_string()));
    assert_eq!(st, 422, "{e}");
    let (_, h) = ui(p, "GET", &format!("/api/history?target_type=person&target_id={gid}&limit=1"), None);
    let rid = h["revisions"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(ui(p, "POST", &format!("/api/history/{rid}/undo"), None).0, 200);
    let (_, d) = ui(p, "GET", &format!("/api/people/{gid}"), None);
    assert_eq!(d["person"]["note"], Value::Null);
}
