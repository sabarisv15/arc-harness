//! 2026-11-28 M1-M4 against the real server: a fake OAuth 2.1 authorization server + MCP server on 127.0.0.1 (RFC 9728
//! protected resource metadata, RFC 8414 metadata, RFC 7591 registration, PKCE S256, RFC 7009 revocation, an MCP App
//! tool with a ui:// resource and an app-only tool).
use super::tests::{server_with, Srv};
use super::*;
use reqwest::Method as M;
use std::collections::HashSet;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Default)]
struct FakeState {
    /// access tokens the MCP endpoint refuses
    reject: HashSet<String>,
    refresh_refused: bool,
    codes: HashMap<String, (String, String)>,
    registered_redirect: String,
    authorize_query: HashMap<String, String>,
    token_forms: Vec<HashMap<String, String>>,
    revoked: Vec<String>,
    init_params: Vec<Value>,
    calls: Vec<String>,
}

type St = Arc<Mutex<FakeState>>;

async fn read_req(s: &mut tokio::net::TcpStream) -> (String, String) {
    let (mut buf, mut tmp) = (vec![], [0u8; 16384]);
    loop {
        let n = s.read(&mut tmp).await.unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        let t = String::from_utf8_lossy(&buf).to_string();
        if let Some(i) = t.find("\r\n\r\n") {
            let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
            if buf.len() >= i + 4 + len {
                return (t[..i].to_string(), t[i + 4..].to_string());
            }
        }
    }
    (String::from_utf8_lossy(&buf).to_string(), String::new())
}

fn resp(status: &str, ctype: &str, extra: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

fn hdr(head: &str, name: &str) -> String {
    head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string()))
        .unwrap_or_default()
}

fn rpc(id: &Value, result: Value) -> String {
    resp("200 OK", "application/json", "", &json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string())
}

async fn fake(st: St) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let b2 = base.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let (st, base) = (st.clone(), b2.clone());
            tokio::spawn(async move {
                let (head, body) = read_req(&mut s).await;
                let first = head.lines().next().unwrap_or("").to_string();
                let mut parts = first.split(' ');
                let (verb, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
                let (path, query) = target.split_once('?').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((target.clone(), String::new()));
                let q: HashMap<String, String> = crate::pyurl::parse_qsl(&query).into_iter().collect();
                let issuer = format!("{base}/as");
                let out = match (verb.as_str(), path.as_str()) {
                    ("POST", "/mcp") | ("DELETE", "/mcp") => {
                        let auth = hdr(&head, "authorization");
                        let tok = auth.strip_prefix("Bearer ").unwrap_or("").to_string();
                        let ok = (tok == "AT1" || tok == "AT2") && !st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).reject.contains(&tok);
                        if !ok {
                            let ch = format!("Bearer resource_metadata=\"{base}/.well-known/oauth-protected-resource/mcp\", scope=\"read\"");
                            resp("401 Unauthorized", "text/plain", &format!("WWW-Authenticate: {ch}\r\n"), "sign in")
                        } else if verb == "DELETE" {
                            resp("200 OK", "text/plain", "", "")
                        } else {
                            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                            let id = v["id"].clone();
                            match v["method"].as_str().unwrap_or("") {
                                "initialize" => {
                                    st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).init_params.push(v["params"].clone());
                                    rpc(&id, json!({"protocolVersion": "2025-06-18", "serverInfo": {"name": "board"}, "capabilities": {"tools": {}, "resources": {}}}))
                                }
                                "tools/list" => rpc(&id, json!({"tools": [
                                    {"name": "board", "description": "Show the board", "annotations": {"readOnlyHint": true},
                                     "_meta": {"ui": {"resourceUri": "ui://board/view"}}},
                                    {"name": "move_card", "description": "Move a card", "inputSchema": {"type": "object", "properties": {"card": {"type": "integer"}}},
                                     "_meta": {"ui": {"visibility": ["app"]}}},
                                    {"name": "secret_admin", "description": "Model only", "_meta": {"ui": {"visibility": ["model"]}}}]})),
                                "tools/call" => {
                                    let name = v.pointer("/params/name").and_then(Value::as_str).unwrap_or("").to_string();
                                    st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).calls.push(format!("{name} {tok}"));
                                    let text = if name == "board" { "3 cards".to_string() } else { format!("moved {}", v.pointer("/params/arguments")
                                        .cloned().unwrap_or(Value::Null)) };
                                    rpc(&id, json!({"content": [{"type": "text", "text": text}], "structuredContent": null}))
                                }
                                "resources/read" => rpc(&id, json!({"contents": [{"uri": "ui://board/view", "mimeType": "text/html;profile=mcp-app",
                                    "text": "<!doctype html><html><body>board</body></html>",
                                    "_meta": {"ui": {"csp": {"connectDomains": ["https://api.example.com", "evil; script-src *"],
                                                             "resourceDomains": ["https://cdn.example.com"]}, "prefersBorder": true}}}]})),
                                _ if v.get("id").is_none() => resp("202 Accepted", "text/plain", "", ""),
                                m => resp("200 OK", "application/json", "", &json!({"jsonrpc": "2.0", "id": id,
                                    "error": {"code": -32601, "message": format!("no {m}")}}).to_string()),
                            }
                        }
                    }
                    ("GET", "/.well-known/oauth-protected-resource/mcp") => resp("200 OK", "application/json", "",
                        &json!({"resource": format!("{base}/mcp"), "authorization_servers": [issuer], "scopes_supported": ["read"]}).to_string()),
                    ("GET", "/.well-known/oauth-authorization-server/as") => resp("200 OK", "application/json", "", &json!({
                        "issuer": issuer, "authorization_endpoint": format!("{issuer}/authorize"), "token_endpoint": format!("{issuer}/token"),
                        "registration_endpoint": format!("{issuer}/register"), "revocation_endpoint": format!("{issuer}/revoke"),
                        "code_challenge_methods_supported": ["S256"], "scopes_supported": ["read", "offline_access"],
                        "response_types_supported": ["code"], "authorization_response_iss_parameter_supported": true}).to_string()),
                    ("POST", "/as/register") => {
                        let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                        st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).registered_redirect = v["redirect_uris"][0].as_str().unwrap_or("").to_string();
                        resp("201 Created", "application/json", "", &json!({"client_id": "cid-1", "token_endpoint_auth_method": "none"}).to_string())
                    }
                    ("GET", "/as/authorize") => {
                        let redirect = q.get("redirect_uri").cloned().unwrap_or_default();
                        let mut g = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        g.authorize_query = q.clone();
                        g.codes.insert("C1".into(), (q.get("code_challenge").cloned().unwrap_or_default(), redirect.clone()));
                        let loc = format!("{redirect}?{}", crate::pyurl::urlencode(&[("code", "C1"), ("state", q.get("state").map(String::as_str).unwrap_or("")),
                                                                                     ("iss", &issuer)]));
                        resp("302 Found", "text/plain", &format!("Location: {loc}\r\n"), "")
                    }
                    ("POST", "/as/token") => {
                        let f: HashMap<String, String> = crate::pyurl::parse_qsl(&body).into_iter().collect();
                        let mut g = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        g.token_forms.push(f.clone());
                        let good_res = f.get("resource").map(String::as_str) == Some(format!("{base}/mcp").as_str());
                        match f.get("grant_type").map(String::as_str) {
                            Some("authorization_code") => {
                                let (ch, red) = g.codes.remove(f.get("code").map(String::as_str).unwrap_or("")).unwrap_or_default();
                                let pk = crate::mcp_oauth::pkce_challenge(f.get("code_verifier").map(String::as_str).unwrap_or(""));
                                if !ch.is_empty() && pk == ch && f.get("redirect_uri") == Some(&red) && f.get("client_id").map(String::as_str) == Some("cid-1") && good_res {
                                    resp("200 OK", "application/json", "", &json!({"access_token": "AT1", "token_type": "Bearer", "expires_in": 3600,
                                                                                    "refresh_token": "RT1", "scope": "read"}).to_string())
                                } else {
                                    resp("400 Bad Request", "application/json", "", &json!({"error": "invalid_grant", "error_description": "bad code AT1"}).to_string())
                                }
                            }
                            Some("refresh_token") if !g.refresh_refused && f.get("refresh_token").map(String::as_str) == Some("RT1") && good_res =>
                                resp("200 OK", "application/json", "", &json!({"access_token": "AT2", "token_type": "bearer", "expires_in": 3600,
                                                                                "refresh_token": "RT2"}).to_string()),
                            _ => resp("400 Bad Request", "application/json", "", &json!({"error": "invalid_grant"}).to_string()),
                        }
                    }
                    ("POST", "/as/revoke") => {
                        let f: HashMap<String, String> = crate::pyurl::parse_qsl(&body).into_iter().collect();
                        st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).revoked.push(f.get("token").cloned().unwrap_or_default());
                        resp("200 OK", "text/plain", "", "")
                    }
                    _ => resp("404 Not Found", "text/plain", "", ""),
                };
                let _ = s.write_all(out.as_bytes()).await;
            });
        }
    });
    base
}

async fn say(s: &Srv, sid: &str, text: &str) -> (u16, Value) {
    s.req(M::POST, "/v1/chat/completions", "owner", Some(json!({"messages": [{"role": "user", "content": text}], "session_id": sid, "web": false}))).await
}

fn events(sid: &str, ty: &str) -> Vec<Value> {
    bus().history(sid).into_iter().filter(|e| e["type"] == ty).collect()
}

fn board_row(v: &Value) -> Value {
    v["servers"].as_array().unwrap().iter().find(|r| r["name"] == "board").cloned().unwrap_or(Value::Null)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn m1_to_m4_oauth_sign_in_apps_and_directory() {
    let st: St = Arc::default();
    let base = fake(st.clone()).await;
    let mcp_url = format!("{base}/mcp");
    let s = server_with(|s| {
        std::fs::create_dir_all(&s.paths.data_dir).unwrap();
        std::fs::write(Path::new(&s.paths.data_dir).join("mcp.json"),
                       json!({"mcpServers": {"board": {"type": "http", "url": mcp_url}}}).to_string()).unwrap();
    }).await;
    let settings = s.app.settings.clone();

    // a chat opened before sign-in: the server needs sign-in, and the model is told the words for the user (M4)
    let (st0, v) = say(&s, "oa1", "hi").await;
    assert_eq!(st0, 200, "{v}");
    let chat = s.app.chat("oa1").unwrap();
    let row = chat.mcp.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(|r| r["name"] == "board").cloned().unwrap();
    assert_eq!(row["status"], "needs_auth", "{row}");
    assert!(row["error"].as_str().unwrap().starts_with("board needs you to sign in: Settings > Connectors"), "{row}");
    assert!(super::tests::STUB_BODIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|b| b.contains("board needs you to sign in: Settings > Connectors")),
            "the model got the needs-sign-in note");
    let ext = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).init_params.len();
    assert_eq!(ext, 0, "nothing reached initialize without a token");
    let (_, v) = s.req(M::GET, "/mcp/servers", "owner", None).await;
    let r = board_row(&v);
    assert_eq!((r["status"].clone(), r["oauth"].clone(), r["auth"]["signed_in"].clone()), (json!("needs_auth"), json!(true), json!(false)), "{v}");

    // M1 start: discovery from the 401 challenge, dynamic registration with the loopback redirect, PKCE S256, resource
    let (code, v) = s.req(M::POST, "/mcp/servers/board/auth/start", "owner", None).await;
    assert_eq!(code, 200, "{v}");
    let auth_url = v["authorize_url"].as_str().unwrap().to_string();
    let redirect = format!("http://127.0.0.1:{}/mcp/oauth/callback", settings.port);
    assert_eq!(v["redirect_uri"], json!(redirect));
    assert_eq!(st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).registered_redirect, redirect);
    let (_, v) = s.req(M::POST, "/mcp/servers/nope/auth/start", "owner", None).await;
    assert!(v["error"].as_str().unwrap().contains("no user or plugin server"), "{v}");

    // the browser: the service answers 302 to the harness callback
    let nofollow = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
    let r = nofollow.get(&auth_url).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 302);
    let loc = r.headers()["location"].to_str().unwrap().to_string();
    {
        let g = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let q = &g.authorize_query;
        assert_eq!((q["response_type"].as_str(), q["code_challenge_method"].as_str(), q["client_id"].as_str()), ("code", "S256", "cid-1"));
        assert_eq!(q["resource"], format!("{base}/mcp"));
        assert_eq!(q["scope"], "read offline_access", "challenge scope + offline_access (mcp.md:1255)");
        assert_eq!(q["code_challenge"].len(), 43);
    }
    assert!(loc.starts_with(&redirect), "{loc}");
    // a state the harness did not issue is refused; the real one works once
    let bad = nofollow.get(format!("{redirect}?code=C1&state=forged")).send().await.unwrap();
    assert_eq!(bad.status().as_u16(), 400);
    assert!(bad.text().await.unwrap().contains("unknown, already used or expired"));
    let ok = nofollow.get(&loc).send().await.unwrap();
    assert_eq!(ok.status().as_u16(), 200);
    assert!(ok.headers()["content-security-policy"].to_str().unwrap().contains("default-src 'none'"));
    assert!(ok.text().await.unwrap().contains("Signed in, you can close this tab"));
    let again = nofollow.get(&loc).send().await.unwrap();
    assert_eq!(again.status().as_u16(), 400, "single use");
    let tf = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).token_forms[0].clone();
    assert_eq!((tf["grant_type"].as_str(), tf["code_verifier"].len()), ("authorization_code", 43));
    let stored = crate::mcp_oauth::load(&settings, &format!("{base}/mcp")).unwrap();
    assert_eq!(stored["tokens"]["access_token"], "AT1");
    let (_, v) = s.req(M::GET, "/mcp/servers", "owner", None).await;
    assert!(!v.to_string().contains("AT1") && !v.to_string().contains("RT1"), "no token in the listing: {v}");
    assert_eq!(board_row(&v)["status"], "signed_in", "{v}");
    assert!(!events("oa1", "mcp_auth").is_empty());

    // the next message connects it in the open chat (Bearer on every request); MCP Apps advertised at initialize
    let (code, _) = say(&s, "oa1", "show my board").await;
    assert_eq!(code, 200);
    let row = chat.mcp.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(|r| r["name"] == "board").cloned().unwrap();
    assert_eq!(row["status"], "connected", "{row}");
    let init = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).init_params.last().cloned().unwrap();
    assert_eq!(init.pointer("/capabilities/extensions/io.modelcontextprotocol~1ui/mimeTypes/0"), Some(&json!("text/html;profile=mcp-app")), "{init}");
    {
        let o = chat.orch.lock().await;
        assert!(o.tools.mcp_tool("mcp__board__board").is_some());
        assert!(o.tools.mcp_tool("mcp__board__move_card").is_none(), "an app-only tool is not the model's");
        let names: Vec<String> = o.tools.schemas(&settings, None, None).iter().map(|x| x["function"]["name"].as_str().unwrap_or("").to_string()).collect();
        assert!(names.contains(&"mcp__board__secret_admin".to_string()) && !names.contains(&"mcp__board__move_card".to_string()), "{names:?}");
    }
    let (_, v) = s.req(M::GET, "/mcp/servers", "owner", None).await;
    assert_eq!(board_row(&v)["status"], "connected", "{v}");

    // M3: a call of the tool with a UI resource -> mcp_app with the page, the CSP it declares (bad entries dropped)
    let t = chat.tctx.mcp_tools.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(|t| t.name == "mcp__board__board").cloned().unwrap();
    let (out, _) = crate::tools::in_call_scope_for("call_7", crate::mcp::run_tool(&t, &chat.tctx, Map::new())).await;
    assert_eq!(out, "3 cards");
    let ev = events("oa1", "mcp_app").pop().expect("an mcp_app event");
    assert_eq!((ev["server"].clone(), ev["tool"].clone(), ev["call_id"].clone(), ev["uri"].clone()),
               (json!("board"), json!("mcp__board__board"), json!("call_7"), json!("ui://board/view")), "{ev}");
    assert!(ev["html"].as_str().unwrap().contains("board"));
    assert_eq!(ev["csp"]["connectDomains"], json!(["https://api.example.com"]), "{ev}");
    assert_eq!(ev["csp"]["resourceDomains"], json!(["https://cdn.example.com"]));
    assert_eq!((ev["tool_result_text"].clone(), ev["prefers_border"].clone(), ev["tool_input"].clone()), (json!("3 cards"), json!(true), json!({})));
    assert_eq!(ev["tool_result"]["content"][0]["text"], "3 cards");

    // POST /mcp/call: only this server's tools with "app" visibility; Never refuses; Always allow runs; else it asks
    let call = |tool: &str, args: Value| json!({"session_id": "oa1", "server": "board", "tool": tool, "arguments": args});
    let (code, v) = s.req(M::POST, "/mcp/call", "owner", Some(call("secret_admin", json!({})))).await;
    assert_eq!(code, 403, "{v}");
    let (code, _) = s.req(M::POST, "/mcp/call", "ravi", Some(call("move_card", json!({"card": 1})))).await;
    assert_eq!(code, 403, "another user's chat");
    let (code, _) = s.req(M::POST, "/mcp/call", "owner", Some(json!({"session_id": "oa1", "server": "other", "tool": "move_card"}))).await;
    assert_eq!(code, 404, "no cross-server calls");
    s.req(M::POST, "/mcp/tool_permissions", "owner", Some(json!({"tool": "mcp__board__move_card", "permission": "never"}))).await;
    let (code, v) = s.req(M::POST, "/mcp/call", "owner", Some(call("move_card", json!({"card": 1})))).await;
    assert_eq!(code, 403, "{v}");
    s.req(M::POST, "/mcp/tool_permissions", "owner", Some(json!({"tool": "mcp__board__move_card", "permission": "allow"}))).await;
    let (code, v) = s.req(M::POST, "/mcp/call", "owner", Some(call("move_card", json!({"card": 1})))).await;
    assert_eq!((code, v["content"][0]["text"].clone()), (200, json!("moved {\"card\":1}")), "{v}");
    let (code, v) = s.req(M::POST, "/mcp/call", "owner", Some(call("move_card", json!({"card": "x"})))).await;
    assert_eq!(code, 400, "the tool's schema applies: {v}");
    s.req(M::POST, "/mcp/tool_permissions", "owner", Some(json!({"tool": "mcp__board__move_card", "permission": null}))).await;
    let (url, c) = (format!("{}/mcp/call", s.url), s.c.clone());
    let pending = tokio::spawn(async move {
        let r = c.post(url).header("X-User", "owner").json(&json!({"session_id": "oa1", "server": "board", "tool": "mcp__board__move_card",
                                                                    "arguments": {"card": 2}})).send().await.unwrap();
        (r.status().as_u16(), r.json::<Value>().await.unwrap())
    });
    let mut rid = None;
    for _ in 0..100 {
        if let Some(r) = s.app.gate.pending_for("oa1").first() {
            rid = Some(r.clone());
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let req = events("oa1", "approval_request").pop().unwrap();
    assert!(req["action"].as_str().unwrap().starts_with("The board app in this chat wants to run"), "{req}");
    assert!(s.app.gate.resolve(&rid.expect("the call asked"), json!(true), None));
    let (code, v) = pending.await.unwrap();
    assert_eq!((code, v["content"][0]["text"].clone()), (200, json!("moved {\"card\":2}")), "{v}");
    assert!(events("oa1", "mcp_app_call").iter().any(|e| e["ok"] == true));

    // a rejected access token is refreshed once (RT1 -> AT2) and the call retried (mcp.md:1078)
    st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).reject.insert("AT1".into());
    let out = crate::mcp::run_tool(&t, &chat.tctx, Map::new()).await;
    assert_eq!(out, "3 cards", "{out}");
    assert!(st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).calls.iter().any(|c| c == "board AT2"));
    let stored = crate::mcp_oauth::load(&settings, &format!("{base}/mcp")).unwrap();
    assert_eq!((stored["tokens"]["access_token"].clone(), stored["tokens"]["refresh_token"].clone()), (json!("AT2"), json!("RT2")));

    // logout revokes (RFC 7009) and deletes the tokens and the client registration
    let (code, v) = s.req(M::POST, "/mcp/servers/board/logout", "owner", None).await;
    assert_eq!((code, v["revoked"].clone()), (200, json!(2)), "{v}");
    assert_eq!(st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).revoked, ["RT2", "AT2"]);
    assert!(crate::mcp_oauth::load(&settings, &format!("{base}/mcp")).is_none());

    // M4: the server now refuses the token and nothing can refresh it -> a clear tool error, and needs_auth
    st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).reject.insert("AT2".into());
    let out = crate::mcp::run_tool(&t, &chat.tctx, Map::new()).await;
    assert!(out.starts_with("[error] mcp__board__board failed: board needs you to sign in: Settings > Connectors"), "{out}");
    let (_, v) = s.req(M::GET, "/mcp/servers", "owner", None).await;
    assert_eq!(board_row(&v)["status"], "needs_auth", "{v}");

    // M2: the directory holds only servers from the docs, each with its source
    let (code, v) = s.req(M::GET, "/mcp/directory", "owner", None).await;
    assert_eq!(code, 200);
    let rows = v["servers"].as_array().unwrap();
    assert!(rows.iter().all(|r| !r["source"].as_str().unwrap().is_empty() && r["url"].as_str().unwrap().starts_with("https://")));
    // 2026-11-29 owner: Gmail, Google Drive and GitHub only
    let names: Vec<&str> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["gmail", "google-drive", "github"]);
    let gmail = rows.iter().find(|r| r["name"] == "gmail").unwrap();
    assert_eq!((gmail["url"].clone(), gmail["transport"].clone(), gmail["auth"].clone()),
               (json!("https://gmailmcp.googleapis.com/mcp/v1"), json!("http"), json!("oauth_client")));
    assert!(rows.iter().any(|r| r["name"] == "github" && r["auth"] == "header"));
    assert!(v["redirect_uri"].as_str().unwrap().starts_with("http://127.0.0.1:"), "{v}");

    // a pre-registered client (mcp.md:1146-1190): the ID goes into the config, the secret only with the sign-in
    let gurl = "https://gmailmcp.googleapis.com/mcp/v1";
    let (code, v) = s.req(M::PUT, "/mcp/servers/gmail", "owner",
                          Some(json!({"url": gurl, "oauth": {"clientId": "cid-1.apps"}, "client_secret": "sec-1"}))).await;
    assert_eq!(code, 200, "{v}");
    let cfg = crate::mcp::user_server(&settings, "gmail").unwrap();
    assert_eq!(cfg.raw["oauth"], json!({"clientId": "cid-1.apps"}));
    assert!(!cfg.raw.to_string().contains("sec-1"), "no secret in the config: {}", cfg.raw);
    assert_eq!(crate::mcp_oauth::load(&settings, gurl).unwrap()["client_secret"], json!("sec-1"));
    let (code, _) = s.req(M::PUT, "/mcp/servers/gmail2", "owner", Some(json!({"url": gurl, "oauth": {"clientId": "has space"}}))).await;
    assert_eq!(code, 400);
}

/// The callback answers without the API token; every other route still needs it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn callback_needs_no_api_token_but_only_takes_issued_states() {
    let s = server_with(|s| s.api_token = "tok-123".into()).await;
    let c = reqwest::Client::new();
    let r = c.get(format!("{}/mcp/oauth/callback?code=x&state=y", s.url)).header("Origin", "https://evil.example").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 400);
    assert!(r.text().await.unwrap().contains("Sign-in failed"));
    let r = c.get(format!("{}/mcp/servers", s.url)).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 401);
    let r = c.post(format!("{}/mcp/oauth/callback?code=x&state=y", s.url)).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 401, "only GET is the callback");
}
