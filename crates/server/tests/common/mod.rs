//! Helpers shared by the door tests: a running server on a free port, raw HTTP (clients like reqwest set `Host`
//! themselves, so the tests write the bytes), and one caller per door.
#![allow(dead_code)] // each test file uses a different subset

use family_server::{serve, AppState, Shared};
use family_store::*;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;

pub const TOKEN: &str = "test-token-123";
pub const CTX: AccessContext = AccessContext::Everything;

pub struct Srv {
    pub port: u16,
    pub st: Shared,
    pub dir: tempfile::TempDir,
    pub _h: tokio::task::JoinHandle<()>,
}

pub async fn start() -> Srv {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open_in_memory().unwrap();
    for (n, s) in [("Gus Tester", Sex::Male), ("Dan Tester", Sex::Male)] {
        store.create_person(&CTX, NewPerson { sex: s, names: vec![NewName::full(n)], ..Default::default() }, &Origin::human()).unwrap();
    }
    let st = AppState::new(store, TOKEN.into(), dir.path().to_path_buf());
    let (port, h) = serve(st.clone(), 0).await.unwrap();
    Srv { port, st, dir, _h: h }
}

/// Send exact bytes; return (status, lowercase header block, body).
pub fn raw(port: u16, req: &str) -> (u16, String, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(req.as_bytes()).unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).unwrap();
    let text = String::from_utf8_lossy(&buf).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
    (status, head.to_lowercase(), body.to_string())
}

pub fn req(method: &str, path: &str, headers: &[(&str, &str)], body: Option<&str>) -> String {
    let mut r = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    for (k, v) in headers {
        r.push_str(&format!("{k}: {v}\r\n"));
    }
    if let Some(b) = body {
        r.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
    } else {
        r.push_str("\r\n");
    }
    r
}

pub fn ui(p: u16, method: &str, path: &str, body: Option<&str>) -> (u16, Value) {
    let (s, _, b) = raw(p, &req(method, path, &[("Host", &format!("127.0.0.1:{p}")), ("Sec-Fetch-Site", "same-origin")], body));
    (s, serde_json::from_str(&b).unwrap_or(Value::Null))
}

pub fn agent(p: u16, method: &str, path: &str, name: &str, body: Option<&str>) -> (u16, Value) {
    let auth = format!("Bearer {TOKEN}");
    let (s, _, b) = raw(p, &req(method, path, &[("Host", &format!("127.0.0.1:{p}")), ("Authorization", &auth), ("X-Agent-Name", name)], body));
    (s, serde_json::from_str(&b).unwrap_or(Value::Null))
}

pub fn first_person_id(st: &Shared) -> String {
    st.store.lock().unwrap().all_people(&CTX, false).unwrap()[0].id.clone()
}

pub fn mcp(p: u16, body: Value, extra: &[(&str, &str)]) -> (u16, String, Value) {
    let auth = format!("Bearer {TOKEN}");
    let host = format!("127.0.0.1:{p}");
    let mut h = vec![("Host", host.as_str()), ("Authorization", auth.as_str()), ("Accept", "application/json, text/event-stream")];
    h.extend_from_slice(extra);
    let (s, head, b) = raw(p, &req("POST", "/agent/mcp", &h, Some(&body.to_string())));
    (s, head, serde_json::from_str(&b).unwrap_or(Value::Null))
}
