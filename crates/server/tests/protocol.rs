//! The MCP protocol layer end to end over real sockets: the HTTP door speaking the 2026-07-28 revision (stateless,
//! headers that must match the body, `server/discover`) and the 2025 handshake side by side, and the stdio bridge
//! with the truthful errors it owes an assistant.

use family_server::agent::{bridge, token};
use family_server::{serve, AppState, Shared};
use family_store::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::Duration;

const TOKEN: &str = "test-token-123";
const CTX: AccessContext = AccessContext::Everything;
const MODERN: &str = "2026-07-28";
const META: &str = "io.modelcontextprotocol/protocolVersion";
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";

struct Srv {
    port: u16,
    st: Shared,
    dir: tempfile::TempDir,
    _h: tokio::task::JoinHandle<()>,
}

async fn start() -> Srv {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open_in_memory().unwrap();
    for (n, s) in [("Gus Tester", Sex::Male), ("Dan Tester", Sex::Male)] {
        store.create_person(&CTX, NewPerson { sex: s, names: vec![NewName::full(n)], ..Default::default() }, &Origin::human()).unwrap();
    }
    let st = AppState::new(store, TOKEN.into(), dir.path().to_path_buf());
    let (port, h) = serve(st.clone(), 0).await.unwrap();
    Srv { port, st, dir, _h: h }
}

/// POST `body` to the MCP door with extra headers; (status, lowercase header block, parsed body).
fn rpc(p: u16, body: &Value, extra: &[(&str, &str)]) -> (u16, String, Value) {
    let auth = format!("Bearer {TOKEN}");
    let host = format!("127.0.0.1:{p}");
    let b = body.to_string();
    let mut r = format!("POST /agent/mcp HTTP/1.1\r\nConnection: close\r\nHost: {host}\r\nAuthorization: {auth}\r\nAccept: application/json, text/event-stream\r\n");
    for (k, v) in extra {
        r.push_str(&format!("{k}: {v}\r\n"));
    }
    r.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
    let mut s = TcpStream::connect(("127.0.0.1", p)).unwrap();
    s.write_all(r.as_bytes()).unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).unwrap();
    let text = String::from_utf8_lossy(&buf).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
    (status, head.to_lowercase(), serde_json::from_str(body).unwrap_or(Value::Null))
}

/// A modern request: the revision in `_meta` and in the headers, the client named in `_meta`.
fn modern(p: u16, client: &str, method: &str, params: Value) -> (u16, String, Value) {
    let mut params = params;
    params["_meta"] = json!({META: MODERN, CLIENT: {"name": client, "version": "1"}});
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let name = params["name"].as_str().or(params["uri"].as_str()).map(String::from);
    let mut h = vec![("MCP-Protocol-Version", MODERN.to_string()), ("Mcp-Method", method.to_string())];
    if matches!(method, "tools/call" | "resources/read") {
        h.push(("Mcp-Name", family_server::agent::protocol::encode_header_value(&name.unwrap_or_default())));
    }
    let hs: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
    rpc(p, &body, &hs)
}

fn tool(p: u16, client: &str, name: &str, args: Value) -> Value {
    let (st, _, r) = modern(p, client, "tools/call", json!({"name": name, "arguments": args}));
    assert_eq!(st, 200, "{r}");
    assert_ne!(r["result"]["isError"], true, "{r}");
    serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_modern_client_discovers_lists_calls_and_reads_with_no_handshake_and_no_session() {
    let s = start().await;
    let p = s.port;
    let (st, head, d) = modern(p, "Modern Bot", "server/discover", json!({}));
    assert_eq!(st, 200, "{d}");
    assert!(!head.contains("mcp-session-id"), "a modern server issues no session");
    let r = &d["result"];
    assert_eq!(r["resultType"], "complete");
    assert_eq!(r["supportedVersions"], json!(["2026-07-28", "2025-11-25", "2025-06-18"]));
    assert!(r["capabilities"]["tools"].is_object() && r["ttlMs"].is_u64() && r["cacheScope"] == "private");
    assert_eq!(r["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "family-quilt");

    let (_, _, list) = modern(p, "Modern Bot", "tools/list", json!({}));
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 8);
    assert!(list["result"]["ttlMs"].is_u64() && list["result"]["resultType"] == "complete");

    // A tool call: complete, tagged with our identity, and not cacheable.
    let (_, _, call) = modern(p, "Modern Bot", "tools/call", json!({"name": "search_people", "arguments": {"q": "gus"}}));
    assert_eq!(call["result"]["resultType"], "complete");
    assert!(call["result"].get("ttlMs").is_none());
    assert!(call["result"]["content"][0]["text"].as_str().unwrap().contains("Gus Tester"));

    // A resource read is named by its uri (here sent in the Base64 form a proxy-safe client may use).
    let (_, _, g) = modern(p, "Modern Bot", "resources/read", json!({"uri": "family-quilt://guide"}));
    assert!(g["result"]["contents"][0]["text"].as_str().unwrap().contains("Search before you propose"));
    assert!(g["result"]["ttlMs"].is_u64());
    let body = json!({"jsonrpc": "2.0", "id": 2, "method": "resources/read", "params": {"uri": "family-quilt://guide", "_meta": {META: MODERN}}});
    let enc = format!("=?base64?{}?=", family_server::agent::protocol::b64_encode(b"family-quilt://guide"));
    let (st, _, _) = rpc(p, &body, &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "resources/read"), ("Mcp-Name", &enc)]);
    assert_eq!(st, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn who_is_calling_comes_from_each_modern_request_and_ownership_follows_it() {
    let s = start().await;
    let p = s.port;
    let gid = s.st.store.lock().unwrap().all_people(&CTX, false).unwrap()[0].id.clone();
    let made = tool(p, "Modern Bot", "create_proposal", json!({"summary": "x", "people": [{"ref": "n", "full_name": "Kid Zzz"}], "relationships": [{"type": "parent_child", "a": gid, "b": "n"}]}));
    let pid = made["proposal_id"].as_str().unwrap().to_string();
    assert_eq!(s.st.store.lock().unwrap().get_proposal(&CTX, &pid).unwrap().created_by, "agent:Modern Bot");
    // The same client name sees it, with no session and nothing else to carry.
    assert_eq!(tool(p, "Modern Bot", "proposals", json!({}))["proposals"].as_array().unwrap().len(), 1);
    // Another client does not, and is told the difference between "not yours" and "not found".
    assert!(tool(p, "Other Bot", "proposals", json!({}))["proposals"].as_array().unwrap().is_empty());
    let (_, _, r) = modern(p, "Other Bot", "tools/call", json!({"name": "proposals", "arguments": {"id": pid}}));
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("not_yours"), "{r}");
    // Without client info in `_meta` the X-Agent-Name header is the fallback, then a default.
    let body = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "proposals", "arguments": {}, "_meta": {META: MODERN}}});
    let hs = [("MCP-Protocol-Version", MODERN), ("Mcp-Method", "tools/call"), ("Mcp-Name", "proposals")];
    let (_, _, r) = rpc(p, &body, &[hs[0], hs[1], hs[2], ("X-Agent-Name", "Modern Bot")]);
    assert_eq!(serde_json::from_str::<Value>(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()["proposals"].as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_modern_request_that_is_wrong_is_refused_with_the_specs_error_and_status() {
    let s = start().await;
    let p = s.port;
    let ok = |method: &str| json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": {"_meta": {META: MODERN}}});
    let code = |r: &(u16, String, Value)| (r.0, r.2["error"]["code"].as_i64().unwrap_or(0));

    // An unknown revision: -32022 listing what we speak and what was asked for.
    let r = rpc(p, &ok("tools/list"), &[("MCP-Protocol-Version", "1900-01-01"), ("Mcp-Method", "tools/list")]);
    assert_eq!(code(&r), (400, -32022));
    assert_eq!(r.2["error"]["data"]["requested"], "1900-01-01");
    assert_eq!(r.2["error"]["data"]["supported"], json!(["2026-07-28", "2025-11-25", "2025-06-18"]));
    // The batching revision is not one of them.
    assert_eq!(code(&rpc(p, &ok("tools/list"), &[("MCP-Protocol-Version", "2025-03-26")])), (400, -32022));

    // Headers that disagree with the body: -32020, whichever one it is.
    assert_eq!(code(&rpc(p, &ok("tools/list"), &[("MCP-Protocol-Version", MODERN)])), (400, -32020), "no Mcp-Method");
    assert_eq!(code(&rpc(p, &ok("tools/list"), &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "resources/list")])), (400, -32020), "wrong Mcp-Method");
    let mut other_meta = ok("tools/list");
    other_meta["params"]["_meta"][META] = json!("2025-11-25");
    assert_eq!(code(&rpc(p, &other_meta, &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "tools/list")])), (400, -32020), "header and _meta differ");
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "search_people", "arguments": {"q": "x"}, "_meta": {META: MODERN}}});
    assert_eq!(code(&rpc(p, &call, &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "tools/call")])), (400, -32020), "no Mcp-Name");
    let r = rpc(p, &call, &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "tools/call"), ("Mcp-Name", "withdraw_proposal")]);
    assert_eq!(code(&r), (400, -32020), "a proxy that routes on Mcp-Name must see the tool that runs");
    // Nothing was executed by any of the refused calls.
    assert!(s.st.store.lock().unwrap().list_proposals(&CTX, None, None, 10).unwrap().is_empty());

    // The body must carry the revision in `_meta` too.
    let bare = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}});
    assert_eq!(code(&rpc(p, &bare, &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "tools/list")])), (400, -32602));

    // Methods the modern revision does not have: 404 / -32601 (ping and the handshake are gone from it).
    assert_eq!(code(&rpc(p, &ok("ping"), &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "ping")])), (404, -32601));
    assert_eq!(code(&rpc(p, &ok("tools/approve"), &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "tools/approve")])), (404, -32601));
    // An unknown resource is invalid params in this revision.
    let (st, _, r) = modern(p, "Bot", "resources/read", json!({"uri": "family-quilt://nope"}));
    assert_eq!((st, r["error"]["code"].as_i64()), (200, Some(-32602)));
    // A session id means nothing to a modern request (even a made-up one): it is ignored, not rejected.
    let body = ok("tools/list");
    let (st, head, _) = rpc(p, &body, &[("MCP-Protocol-Version", MODERN), ("Mcp-Method", "tools/list"), ("Mcp-Session-Id", "whatever")]);
    assert_eq!(st, 200);
    assert!(!head.contains("mcp-session-id"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_2025_handshake_still_works_and_its_session_is_the_client_name_not_a_table() {
    let s = start().await;
    let p = s.port;
    let init = |v: &str, name: &str| json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": v, "capabilities": {}, "clientInfo": {"name": name, "version": "1"}}});

    // Negotiation: a revision we speak is kept, one we do not gets our newest 2025 one.
    for (asked, got) in [("2025-06-18", "2025-06-18"), ("2025-11-25", "2025-11-25"), ("2025-03-26", "2025-11-25")] {
        let (st, _, r) = rpc(p, &init(asked, "Claude Desktop"), &[]);
        assert_eq!((st, r["result"]["protocolVersion"].as_str()), (200, Some(got)), "asked {asked}");
        assert!(r["result"].get("resultType").is_none(), "legacy results are as they always were");
    }
    let (_, head, _) = rpc(p, &init("2025-11-25", "Claude Desktop"), &[]);
    let sid = head.lines().find_map(|l| l.strip_prefix("mcp-session-id: ")).unwrap().trim().to_string();
    assert_eq!(family_server::agent::protocol::client_of_session(&sid).as_deref(), Some("Claude Desktop"));
    // Asking twice gives the same id: there is no table behind it.
    let (_, head2, _) = rpc(p, &init("2025-11-25", "Claude Desktop"), &[]);
    assert!(head2.contains(&sid));

    // Follow-ups with the session (and the version header, or the session alone) work, as that client.
    let call = |extra: &[(&str, &str)], name: &str, args: Value| rpc(p, &json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": name, "arguments": args}}), extra);
    let both = [("Mcp-Session-Id", sid.as_str()), ("MCP-Protocol-Version", "2025-11-25")];
    let gid = s.st.store.lock().unwrap().all_people(&CTX, false).unwrap()[0].id.clone();
    let made = call(&both, "create_proposal", json!({"summary": "x", "people": [{"ref": "n", "full_name": "Kid Zzz"}], "relationships": [{"type": "parent_child", "a": gid, "b": "n"}]}));
    assert_eq!(made.0, 200);
    let pid: Value = serde_json::from_str(made.2["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(s.st.store.lock().unwrap().get_proposal(&CTX, pid["proposal_id"].as_str().unwrap()).unwrap().created_by, "agent:Claude Desktop");
    let session_only = call(&[("Mcp-Session-Id", sid.as_str())], "proposals", json!({}));
    assert_eq!(session_only.0, 200, "a session id alone is enough to be a legacy request");

    // The same client name over the modern door is the same agent: its proposals are visible there too.
    assert_eq!(tool(p, "Claude Desktop", "proposals", json!({}))["proposals"].as_array().unwrap().len(), 1);

    // A session id that is not ours (an old one from before a restart, or made up): 404, which tells the client to start over.
    for junk in ["0123456789abcdef", "fq-zz", "fq-"] {
        let r = call(&[("Mcp-Session-Id", junk), ("MCP-Protocol-Version", "2025-11-25")], "proposals", json!({}));
        assert_eq!((r.0, r.2["error"]["code"].as_i64()), (404, Some(-32001)), "{junk}");
    }
    // After the handshake a request must say which revision it speaks.
    assert_eq!(call(&[], "proposals", json!({})).0, 400);
    // Legacy has ping; the modern-only discovery is not part of it; an unknown resource keeps its 2025 code.
    assert_eq!(rpc(p, &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}), &[("MCP-Protocol-Version", "2025-06-18")]).0, 200);
    let (_, _, r) = rpc(p, &json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover"}), &[("MCP-Protocol-Version", "2025-11-25")]);
    assert_eq!(r["error"]["code"], -32601);
    let (_, _, r) = rpc(p, &json!({"jsonrpc": "2.0", "id": 1, "method": "resources/read", "params": {"uri": "family-quilt://nope"}}), &[("MCP-Protocol-Version", "2025-11-25")]);
    assert_eq!(r["error"]["code"], -32002);
    // Notifications are acknowledged without an answer.
    assert_eq!(rpc(p, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), &both).0, 202);
}

// ---------------------------------------------------------------- the stdio bridge

/// A stand-in for the app on a local port: records the request it gets, then answers with `reply`
/// (nothing at all when `hold` is set, to look like an app that is busy).
fn fake_app(reply: &'static str, hold: Option<Duration>) -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok((mut c, _)) = listener.accept() else { return };
        c.set_read_timeout(Some(Duration::from_secs(5))).ok();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        while let Ok(n) = c.read(&mut chunk) {
            buf.extend_from_slice(&chunk[..n]);
            let text = String::from_utf8_lossy(&buf).to_string();
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let want = head.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                if body.len() >= want || n == 0 {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        let _ = tx.send(String::from_utf8_lossy(&buf).to_string());
        match hold {
            Some(d) => std::thread::sleep(d),
            None => {
                let _ = c.write_all(reply.as_bytes());
            }
        }
    });
    (port, rx)
}

fn app_dir(port: u16) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(token::token_path(dir.path()), "t").unwrap();
    token::write_endpoint(dir.path(), port).unwrap();
    dir
}

fn bridge_call(dir: &std::path::Path, b: &mut bridge::Bridge, msg: Value) -> Value {
    bridge::handle_message(dir, b, &msg).expect("an answer")
}

fn modern_msg(id: u64, method: &str, params: Value) -> Value {
    let mut params = params;
    params["_meta"] = json!({META: MODERN, CLIENT: {"name": "Bridge Modern", "version": "1"}});
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bridge_answers_discovery_and_lists_itself_even_when_the_app_is_closed() {
    let closed = tempfile::tempdir().unwrap();
    let dir = closed.path().to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut b = bridge::Bridge::default();
        // A modern client probes with server/discover and needs no handshake.
        let d = bridge_call(&dir, &mut b, modern_msg(1, "server/discover", json!({})));
        assert_eq!(d["result"]["supportedVersions"], json!(["2026-07-28", "2025-11-25", "2025-06-18"]));
        assert_eq!(d["result"]["resultType"], "complete");
        let l = bridge_call(&dir, &mut b, modern_msg(2, "tools/list", json!({})));
        assert_eq!((l["result"]["tools"].as_array().unwrap().len(), l["result"]["resultType"].as_str()), (8, Some("complete")));
        // The same probe without `_meta` is still discovery.
        let bare = bridge_call(&dir, &mut b, json!({"jsonrpc": "2.0", "id": 3, "method": "server/discover"}));
        assert!(bare["result"]["supportedVersions"].is_array());
        // A revision it does not speak: the spec's error, as a JSON-RPC error.
        let mut old = modern_msg(4, "tools/list", json!({}));
        old["params"]["_meta"][META] = json!("1900-01-01");
        let e = bridge_call(&dir, &mut b, old);
        assert_eq!(e["error"]["code"], -32022);
        assert_eq!(e["error"]["data"]["requested"], "1900-01-01");
        // Modern has no ping and no handshake.
        assert_eq!(bridge_call(&dir, &mut b, modern_msg(5, "ping", json!({})))["error"]["code"], -32601);
        // A request that says nothing about its revision before any handshake is told how to begin.
        let e = bridge_call(&dir, &mut b, json!({"jsonrpc": "2.0", "id": 6, "method": "tools/list"}));
        assert_eq!(e["error"]["code"], -32602);
        assert!(e["error"]["message"].as_str().unwrap().contains("server/discover") && e["error"]["message"].as_str().unwrap().contains("initialize"));
        // Legacy still works: handshake, then lists and ping; the unknown-resource code is the 2025 one.
        let init = bridge_call(&dir, &mut b, json!({"jsonrpc": "2.0", "id": 7, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "clientInfo": {"name": "Legacy Bot"}}}));
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert!(init["result"].get("resultType").is_none());
        assert_eq!(b.agent, "Legacy Bot");
        assert_eq!(bridge_call(&dir, &mut b, json!({"jsonrpc": "2.0", "id": 8, "method": "tools/list"}))["result"]["tools"].as_array().unwrap().len(), 8);
        assert_eq!(bridge_call(&dir, &mut b, json!({"jsonrpc": "2.0", "id": 9, "method": "ping"}))["result"], json!({}));
        assert_eq!(bridge_call(&dir, &mut b, json!({"jsonrpc": "2.0", "id": 10, "method": "resources/read", "params": {"uri": "family-quilt://nope"}}))["error"]["code"], -32002);
        // And the modern unknown-resource code is -32602.
        assert_eq!(bridge_call(&dir, &mut b, modern_msg(11, "resources/read", json!({"uri": "family-quilt://nope"})))["error"]["code"], -32602);
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_modern_call_through_the_bridge_reaches_the_app_as_a_modern_request_from_the_named_client() {
    let s = start().await;
    let dir = s.dir.path().to_path_buf();
    std::fs::write(token::token_path(&dir), TOKEN).unwrap();
    token::write_endpoint(&dir, s.port).unwrap();
    let gid = s.st.store.lock().unwrap().all_people(&CTX, false).unwrap()[0].id.clone();
    let r = tokio::task::spawn_blocking(move || {
        let mut b = bridge::Bridge::default();
        let found = bridge_call(&dir, &mut b, modern_msg(1, "tools/call", json!({"name": "search_people", "arguments": {"q": "gus"}})));
        let made = bridge_call(
            &dir,
            &mut b,
            modern_msg(
                2,
                "tools/call",
                json!({"name": "create_proposal", "arguments": {"summary": "x", "people": [{"ref": "n", "full_name": "Kid Zzz"}], "relationships": [{"type": "parent_child", "a": gid, "b": "n"}]}}),
            ),
        );
        (found, made)
    })
    .await
    .unwrap();
    let (found, made) = r;
    assert_eq!(found["result"]["isError"], false, "{found}");
    assert!(found["result"]["content"][0]["text"].as_str().unwrap().contains("Gus Tester"));
    assert_eq!(found["result"]["resultType"], "complete");
    let pid: Value = serde_json::from_str(made["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    // The identity is the one in this request's `_meta`, carried to the app.
    assert_eq!(s.st.store.lock().unwrap().get_proposal(&CTX, pid["proposal_id"].as_str().unwrap()).unwrap().created_by, "agent:Bridge Modern");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bridge_forwards_the_headers_a_modern_server_requires_and_the_legacy_ones_otherwise() {
    const OK: &str = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"content\":[],\"isError\":false}}";
    // Modern: revision, method and name headers, the client name, the body untouched.
    let (port, rx) = fake_app(OK, None);
    let dir = app_dir(port);
    let d = dir.path().to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut b = bridge::Bridge::default();
        bridge_call(&d, &mut b, modern_msg(1, "tools/call", json!({"name": "search_people", "arguments": {"q": "x"}})));
    })
    .await
    .unwrap();
    let seen = rx.recv_timeout(Duration::from_secs(5)).unwrap().to_lowercase();
    for want in ["mcp-protocol-version: 2026-07-28", "mcp-method: tools/call", "mcp-name: search_people", "x-agent-name: bridge modern", "authorization: bearer t"] {
        assert!(seen.contains(want), "missing `{want}` in:\n{seen}");
    }
    assert!(seen.contains("io.modelcontextprotocol/protocolversion"), "the body keeps its _meta");

    // Legacy: the negotiated revision and the agent name from the handshake, no modern headers.
    let (port, rx) = fake_app(OK, None);
    let dir = app_dir(port);
    let d = dir.path().to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut b = bridge::Bridge::default();
        bridge_call(&d, &mut b, json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "clientInfo": {"name": "Legacy Bot"}}}));
        bridge_call(&d, &mut b, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "search_people", "arguments": {"q": "x"}}}));
    })
    .await
    .unwrap();
    let seen = rx.recv_timeout(Duration::from_secs(5)).unwrap().to_lowercase();
    assert!(seen.contains("mcp-protocol-version: 2025-06-18") && seen.contains("x-agent-name: legacy bot"), "{seen}");
    assert!(!seen.contains("mcp-method:") && !seen.contains("mcp-name:"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bridge_says_what_actually_went_wrong() {
    let call = |id: u64| modern_msg(id, "tools/call", json!({"name": "search_people", "arguments": {"q": "x"}}));
    let text = |r: &Value| (r["result"]["isError"].clone(), r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string());

    // 1. The app has never run here (no endpoint file), and 2. the endpoint file is left over from a run that ended.
    let never = tempfile::tempdir().unwrap();
    let stale = app_dir({
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        l.local_addr().unwrap().port() // the listener is dropped: nothing listens on this port any more
    });
    // 3. The app takes too long. 4. The connection breaks mid-answer.
    let (slow_port, _rx) = fake_app("", Some(Duration::from_secs(3)));
    let slow = app_dir(slow_port);
    let (cut_port, _rx2) = fake_app("HTTP/1.1 200 OK\r\nContent-Le", None);
    let cut = app_dir(cut_port);
    let (n, st, sl, ct) = (never.path().to_path_buf(), stale.path().to_path_buf(), slow.path().to_path_buf(), cut.path().to_path_buf());
    let (r_never, r_stale, r_slow, r_cut) = tokio::task::spawn_blocking(move || {
        let mut b = bridge::Bridge::default();
        let mut quick = bridge::Bridge { read_timeout: Duration::from_millis(300), ..Default::default() };
        (bridge_call(&n, &mut b, call(1)), bridge_call(&st, &mut b, call(2)), bridge_call(&sl, &mut quick, call(3)), bridge_call(&ct, &mut b, call(4)))
    })
    .await
    .unwrap();
    for r in [&r_never, &r_stale] {
        let (e, t) = text(r);
        assert_eq!(e, true);
        assert!(t.contains("Open the Family Tree app first"), "{t}");
    }
    let (e, t) = text(&r_slow);
    assert_eq!(e, true);
    assert!(t.contains("did not answer") && !t.contains("Open the Family Tree app first"), "a slow app is not a closed app: {t}");
    let (e, t) = text(&r_cut);
    assert_eq!(e, true);
    assert!(t.contains("broke") && !t.contains("Open the Family Tree app first"), "{t}");

    // 5. A wrong token: the real app refuses it, and the message says to refresh the settings.
    let s = start().await;
    let wrong = tempfile::tempdir().unwrap();
    std::fs::write(token::token_path(wrong.path()), "not-the-token").unwrap();
    token::write_endpoint(wrong.path(), s.port).unwrap();
    let w = wrong.path().to_path_buf();
    let r_token = tokio::task::spawn_blocking(move || bridge_call(&w, &mut bridge::Bridge::default(), call(5))).await.unwrap();
    let (e, t) = text(&r_token);
    assert_eq!(e, true);
    assert!(t.contains("access token changed"), "{t}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_json_rpc_error_from_the_app_stays_a_json_rpc_error() {
    let call = |id: u64| modern_msg(id, "tools/call", json!({"name": "search_people", "arguments": {"q": "x"}}));
    // The app refuses the revision: the same code, message and data come back, not a tool result.
    const REFUSED: &str = "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{\"code\":-32022,\"message\":\"Unsupported protocol version\",\"data\":{\"supported\":[\"2025-11-25\"],\"requested\":\"2026-07-28\"}}}";
    let (port, _rx) = fake_app(REFUSED, None);
    let dir = app_dir(port);
    // An answer that is not JSON-RPC at all is an internal error, said plainly.
    const GARBAGE: &str = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n<html>nope</html>";
    let (port2, _rx2) = fake_app(GARBAGE, None);
    let dir2 = app_dir(port2);
    let (a, b2) = (dir.path().to_path_buf(), dir2.path().to_path_buf());
    let (refused, garbage) = tokio::task::spawn_blocking(move || {
        let mut b = bridge::Bridge::default();
        (bridge_call(&a, &mut b, call(1)), bridge_call(&b2, &mut b, call(2)))
    })
    .await
    .unwrap();
    assert!(refused.get("result").is_none(), "{refused}");
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(refused["error"]["message"], "Unsupported protocol version");
    assert_eq!(refused["error"]["data"]["supported"], json!(["2025-11-25"]));
    assert_eq!(garbage["error"]["code"], -32603);
}
