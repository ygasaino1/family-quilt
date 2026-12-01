//! `family-app --mcp-stdio`: a stdio MCP server that forwards tool calls to the **running** app's
//! localhost agent API. It never opens the database itself, so a second copy can never appear.
//!
//! Like the HTTP door it is dual-era (see [`crate::agent::protocol`]). A request that carries
//! `io.modelcontextprotocol/protocolVersion` in `_meta` is modern and stands alone; `initialize` starts the legacy
//! handshake for this process. `server/discover`, `initialize`, `tools/list`, `ping` and the guide resource are
//! answered here, so the client shows the server as healthy even when the app is closed.
//!
//! A tool call that cannot be answered says why, truthfully: the app is not running, it did not answer in time,
//! the connection broke, or the token changed are four different messages. A JSON-RPC error from the app (for
//! example an unsupported version) is passed on as the same JSON-RPC error, not turned into tool output.

use super::{mcp, token};
use crate::agent::protocol::{self, Era, RpcError};
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

const APP_CLOSED: &str = "Open the Family Tree app first, then try again. (The app must be running for AI assistants to reach the tree.)";
const TOKEN_CHANGED: &str = "The app refused the connection (the access token changed). Restart the AI assistant, or copy the settings again from Settings > AI assistant.";

/// How long a forwarded call may take before we give up on it.
pub const READ_TIMEOUT: Duration = Duration::from_secs(60);

fn tool_error(msg: &str) -> Value {
    json!({"content": [{"type": "text", "text": msg}], "isError": true})
}

/// Why a request to the app failed: three different situations that need three different answers.
#[derive(Debug)]
pub enum PostError {
    /// Nothing is listening (the app is closed, or the endpoint file is left over from a run that ended).
    NotRunning,
    /// Connected, but no complete answer arrived in time.
    TimedOut,
    /// The connection broke or the answer was not HTTP.
    Broken(String),
}

/// Minimal HTTP/1.1 POST over a plain socket (localhost only, no TLS, no extra dependency).
pub fn post(port: u16, path: &str, headers: &[(&str, &str)], body: &str, read_timeout: Duration) -> Result<(u16, String), PostError> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(3)).map_err(|_| PostError::NotRunning)?;
    let broken = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => PostError::TimedOut,
        _ => PostError::Broken(e.to_string()),
    };
    s.set_read_timeout(Some(read_timeout)).map_err(broken)?;
    let mut req = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        if !v.contains(['\r', '\n']) {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes()).map_err(broken)?;
    s.write_all(body.as_bytes()).map_err(broken)?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(broken)?;
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(|| PostError::Broken("the answer was cut off".into()))?;
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let status: u16 = head.split_whitespace().nth(1).and_then(|x| x.parse().ok()).ok_or_else(|| PostError::Broken("bad response".into()))?;
    let body = &raw[split + 4..];
    let chunked = head.to_ascii_lowercase().contains("transfer-encoding: chunked");
    let body = if chunked { dechunk(body) } else { body.to_vec() };
    Ok((status, String::from_utf8_lossy(&body).to_string()))
}

fn dechunk(mut b: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    while let Some(p) = b.windows(2).position(|w| w == b"\r\n") {
        let size = usize::from_str_radix(String::from_utf8_lossy(&b[..p]).split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
        b = &b[p + 2..];
        if size == 0 || b.len() < size {
            break;
        }
        out.extend_from_slice(&b[..size]);
        b = b.get(size + 2..).unwrap_or(&[]);
    }
    out
}

fn endpoint(data_dir: &Path) -> Option<(u16, String)> {
    let e: Value = serde_json::from_str(&std::fs::read_to_string(token::endpoint_path(data_dir)).ok()?).ok()?;
    let port = e["port"].as_u64()? as u16;
    let tok = std::env::var("FAMILY_AGENT_TOKEN").ok().filter(|t| !t.trim().is_empty()).or_else(|| std::fs::read_to_string(token::token_path(data_dir)).ok())?;
    Some((port, tok.trim().to_string()))
}

/// What this process knows about its client: who it is, and whether it did the legacy handshake (and which revision).
pub struct Bridge {
    pub agent: String,
    pub legacy: Option<&'static str>,
    pub read_timeout: Duration,
}

impl Default for Bridge {
    fn default() -> Self {
        Bridge { agent: "mcp-client".into(), legacy: None, read_timeout: READ_TIMEOUT }
    }
}

/// Forward one `tools/call` to the running app. The result is the JSON-RPC `result` (a tool error when the problem is
/// the app being unreachable, which the model can pass on to the user) or the app's own JSON-RPC error, unchanged.
fn forward(data_dir: &Path, b: &Bridge, era: Era, msg: &Value) -> Result<Value, RpcError> {
    let Some((port, tok)) = endpoint(data_dir) else { return Ok(tool_error(APP_CLOSED)) };
    let auth = format!("Bearer {tok}");
    let params = &msg["params"];
    let (agent, version, name) = match era {
        Era::Modern => (
            family_review::clean_agent_name(params["_meta"][protocol::META_CLIENT_INFO]["name"].as_str().unwrap_or(&b.agent)),
            params["_meta"][protocol::META_VERSION].as_str().unwrap_or(protocol::MODERN[0]).to_string(),
            protocol::encode_header_value(params["name"].as_str().unwrap_or("")),
        ),
        Era::Legacy => (b.agent.clone(), b.legacy.unwrap_or(protocol::LEGACY[0]).to_string(), String::new()),
    };
    let mut headers = vec![("Authorization", auth.as_str()), ("X-Agent-Name", agent.as_str()), ("MCP-Protocol-Version", version.as_str())];
    if era == Era::Modern {
        headers.push(("Mcp-Method", "tools/call"));
        headers.push(("Mcp-Name", name.as_str()));
    }
    match post(port, "/agent/mcp", &headers, &msg.to_string(), b.read_timeout) {
        Err(PostError::NotRunning) => Ok(tool_error(APP_CLOSED)),
        Err(PostError::TimedOut) => Ok(tool_error(&format!("The app did not answer within {} seconds. It may be busy (a large file, say); try again in a moment.", b.read_timeout.as_secs()))),
        Err(PostError::Broken(why)) => Ok(tool_error(&format!("The connection to the app broke while it was answering ({why}). Try again; if it keeps happening, restart the app."))),
        Ok((401 | 403, _)) => Ok(tool_error(TOKEN_CHANGED)),
        Ok((_, body)) => match serde_json::from_str::<Value>(&body) {
            Ok(v) if v.get("result").is_some() => Ok(v["result"].clone()),
            Ok(v) if v["error"]["code"].is_i64() => Err(RpcError {
                code: v["error"]["code"].as_i64().unwrap_or(protocol::INTERNAL_ERROR),
                message: v["error"]["message"].as_str().unwrap_or("The app could not answer.").to_string(),
                data: v["error"].get("data").cloned(),
            }),
            _ => Err(RpcError::new(protocol::INTERNAL_ERROR, "The app sent an answer that could not be read.")),
        },
    }
}

/// One JSON-RPC message in, zero or one out.
pub fn handle_message(data_dir: &Path, b: &mut Bridge, msg: &Value) -> Option<Value> {
    let method = msg["method"].as_str()?;
    let id = msg.get("id").filter(|i| !i.is_null())?.clone(); // notifications get no answer
    let params = &msg["params"];
    let fail = |e: RpcError| Some(e.response(&id));

    // Which revision this message speaks. A modern request says so itself; `initialize` starts the legacy handshake;
    // a legacy process is only a legacy process after it. `ping` is legacy-only and allowed at any time.
    let era = match params["_meta"][protocol::META_VERSION].as_str() {
        Some(v) if protocol::era_of(v) == Some(Era::Modern) => Era::Modern,
        Some(v) => return fail(protocol::unsupported_version(v)),
        None if method == "server/discover" => Era::Modern,
        None if method == "initialize" || method == "ping" || b.legacy.is_some() => Era::Legacy,
        None => return fail(RpcError::new(
            protocol::INVALID_PARAMS,
            "This server speaks MCP 2026-07-28 (every request carries io.modelcontextprotocol/protocolVersion in `_meta`; start with server/discover) and the 2025 revisions (start with initialize)",
        )),
    };

    let result: Result<Value, RpcError> = match (era, method) {
        (Era::Legacy, "initialize") => {
            b.agent = family_review::clean_agent_name(params["clientInfo"]["name"].as_str().unwrap_or("mcp-client"));
            let r = protocol::initialize_result(params["protocolVersion"].as_str());
            b.legacy = protocol::LEGACY.iter().copied().find(|v| Some(*v) == r["protocolVersion"].as_str());
            Ok(r)
        }
        (_, "tools/call") => forward(data_dir, b, era, msg),
        _ => mcp::static_method(era, method, params).unwrap_or_else(|| Err(RpcError::new(protocol::METHOD_NOT_FOUND, format!("Method not found: {method}")))),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": if era == Era::Modern { protocol::decorate_modern(method, r) } else { r }}),
        Err(e) => e.response(&id),
    })
}

/// Run until stdin closes. One JSON message per line, as the stdio transport defines.
pub fn run(data_dir: &Path) {
    let mut bridge = Bridge::default();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            let _ = writeln!(out, "{}", RpcError::new(-32700, "Parse error").response(&Value::Null));
            continue;
        };
        if let Some(resp) = handle_message(data_dir, &mut bridge, &msg) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
}
