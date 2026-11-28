//! P5: the MCP stdio client (mcp.rs) against a small Python server (tests/fixtures/fake_mcp_server.py), and the plugin
//! folder loader (plugins.rs). Doc lines: docs/reference/anthropic-raw/inv/raw/CC-20261125/mcp.md, plugins-reference.md.
use super::*;
use crate::config::Settings;
use crate::mcp::{self, Scope};
use crate::sandbox::Sandbox;
use std::path::PathBuf;
use std::time::Duration;

const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake_mcp_server.py");

fn python() -> bool {
    std::process::Command::new("python").arg("--version").output().is_ok_and(|o| o.status.success())
}

fn w(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn base(tag: &str) -> PathBuf {
    let b = std::env::temp_dir().join(format!("arc-p5t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&b);
    std::fs::create_dir_all(b.join("wd")).unwrap();
    std::fs::create_dir_all(b.join("data")).unwrap();
    b
}

fn settings(b: &Path, tune: impl FnOnce(&mut Settings)) -> Settings {
    let mut s = Settings::default();
    s.paths.data_dir = b.join("data").to_string_lossy().into_owned();
    s.mcp.startup_timeout_ms = 15_000;
    tune(&mut s);
    s
}

fn ctx_for(s: Settings, b: &Path) -> ToolContext {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let s = Arc::new(s);
    let wd = b.join("wd");
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    sb.tested = true;
    let mut ctx = ToolContext::new(s, sb, "p5sess");
    ctx.workdir = wd.display().to_string();
    ctx
}

fn fake_entry(extra_env: Value) -> Value {
    json!({"command": "python", "args": ["-u", FAKE], "env": extra_env})
}

/// mcp.md:825-831, 1702-1706, 1974-1977: names sanitised and prefixed, an over-long name left out, every page listed;
/// initialize / tools/call over stdio; text only; isError as the tool's error.
#[tokio::test]
async fn stdio_server_lists_pages_and_calls_tools() {
    if !python() {
        eprintln!("skipped: no python");
        return;
    }
    let b = base("calls");
    let s = settings(&b, |_| {});
    w(&b.join("data"), "mcp.json", &json!({"mcpServers": {"fake": fake_entry(json!({}))}}).to_string());
    let c = mcp::connect_folder(&s, &b.join("wd")).await;
    let names: Vec<&str> = c.tools.iter().map(|t| t.name.as_str()).collect();
    assert!(c.rows.iter().any(|r| r["status"] == "connected"), "{:?}", c.rows);
    for n in ["mcp__fake__echo", "mcp__fake__fail", "mcp__fake__slow", "mcp__fake__big", "mcp__fake__pic", "mcp__fake__env",
              "mcp__fake__dot_name", "mcp__fake__consent"] {
        assert!(names.contains(&n), "{n} missing from {names:?} (all three pages are read)");
    }
    assert!(!names.iter().any(|n| n.len() > 128), "a name over 128 characters is left out");
    assert!(c.rows[0]["warnings"].to_string().contains("over 128 characters"), "{:?}", c.rows);
    assert_eq!(c.tools[0].client.server_info.lock().unwrap()["client"], "arcnave-harness");
    let echo = c.tools.iter().find(|t| t.name == "mcp__fake__echo").unwrap();
    assert!(echo.read_only && !echo.requires_interaction);
    assert!(c.tools.iter().find(|t| t.name == "mcp__fake__consent").unwrap().requires_interaction);
    let ctx = ctx_for(s.clone(), &b);
    // W005-29: tool_search for an MCP tool by its short name says it is already in the tool list
    *ctx.mcp_tools.lock().unwrap() = c.tools.clone();
    let tsearch = crate::tools::misc::tools().into_iter().find(|t| t.name == "tool_search").unwrap();
    let args: serde_json::Map<String, Value> = serde_json::from_value(json!({"query": "select:echo"})).unwrap();
    let ts = (tsearch.run)(&ctx, args).await.unwrap();
    assert_eq!(ts, "[mcp__fake__echo is already in your tool list; call it directly.]");
    let reg = ToolRegistry::default().with_mcp(c.tools.clone());
    assert!(reg.schemas(&s, None, Some(&["read"])).iter().any(|x| x["function"]["name"] == "mcp__fake__echo"),
            "MCP tools are offered beside the static allowlist");
    assert_eq!(reg.call("mcp__fake__echo", &ctx, json!({"text": "hi"})).await, "echo: hi");
    let r = reg.call("mcp__fake__echo", &ctx, json!({})).await;
    assert!(r.contains("missing required parameter 'text'"), "the input schema is checked: {r}");
    let r = reg.call("mcp__fake__fail", &ctx, json!({})).await;
    assert_eq!(r, "[error] mcp__fake__fail returned an error: it broke");
    let r = reg.call("mcp__fake__pic", &ctx, json!({})).await;
    assert!(r.starts_with("a picture:\n[image content (image/png) not shown"), "{r}");
    assert!(reg.is_read_only("mcp__fake__echo") && !reg.is_read_only("mcp__fake__fail"));
    // permissions.md:14-20: a tool that is not read-only asks; mcp.md:1708: requiresUserInteraction always asks
    assert!(mcp::needs_approval(&reg, "mcp__fake__fail", &Map::new()).is_some());
    assert!(mcp::needs_approval(&reg, "mcp__fake__echo", &Map::new()).is_none());
    assert!(mcp::must_ask(&reg, "mcp__fake__consent", &Map::new()).is_some());
    // mcp.md:1623: over 50,000 characters the result is saved to a file and the model gets its path
    let r = reg.call("mcp__fake__big", &ctx, json!({"n": 60000})).await;
    assert!(r.starts_with("[MCP result saved to a file: 60000 characters") && r.contains("/spill/p5sess/"), "{r}");
    let saved = std::fs::read_dir(b.join("data").join("spill").join("p5sess")).unwrap().flatten().next().unwrap().path();
    assert_eq!(std::fs::read_to_string(saved).unwrap().len(), 60000);
    // stop (mcp.md:145-150): dropping the last handle closes stdin and the process ends
    let pid = c.tools[0].client.pid();
    assert!(pid.is_some());
    let client = c.tools[0].client.clone();
    drop(reg);
    drop(c);
    drop(ctx);
    client.stop();
    assert!(!client.is_alive());
    let r = client.request("tools/list", json!({}), None).await;
    assert!(r.is_err_and(|e| e.contains("not running")));
}

/// mcp.md:454, 460-466: the startup timeout and the per-call timeout (a server `timeout` under 1000 is ignored).
#[tokio::test]
async fn startup_and_call_timeouts() {
    if !python() {
        eprintln!("skipped: no python");
        return;
    }
    let b = base("timeouts");
    let s = settings(&b, |s| s.mcp.startup_timeout_ms = 1500);
    w(&b.join("data"), "mcp.json", &json!({"mcpServers": {"hung": fake_entry(json!({"FAKE_MODE": "hang"}))}}).to_string());
    let t0 = std::time::Instant::now();
    let c = mcp::connect_folder(&s, &b.join("wd")).await;
    assert!(c.tools.is_empty() && c.rows[0]["status"] == "failed", "{:?}", c.rows);
    assert!(c.rows[0]["error"].as_str().unwrap().contains("did not finish starting within 1500 ms"), "{:?}", c.rows);
    assert!(t0.elapsed() < Duration::from_secs(10));

    let mut e = fake_entry(json!({}));
    e["timeout"] = json!(1200);
    w(&b.join("data"), "mcp.json", &json!({"mcpServers": {"fake": e}}).to_string());
    let s = settings(&b, |_| {});
    let c = mcp::connect_folder(&s, &b.join("wd")).await;
    let ctx = ctx_for(s.clone(), &b);
    let reg = ToolRegistry::default().with_mcp(c.tools.clone());
    let t0 = std::time::Instant::now();
    let r = reg.call("mcp__fake__slow", &ctx, json!({"s": 5})).await;
    assert!(r.contains("tools/call timed out after 1.2 s"), "{r}");
    assert!(t0.elapsed() < Duration::from_secs(4));
    // a server timeout under 1000 ms falls through to mcp.tool_timeout_ms (here none) and the run's deadline
    assert_eq!(mcp::call_timeout(Some(500), &s, None), None);
    let mut s2 = s.clone();
    s2.mcp.tool_timeout_ms = 2000;
    assert_eq!(mcp::call_timeout(Some(500), &s2, None), Some(Duration::from_millis(2000)));
    assert_eq!(mcp::call_timeout(Some(1000), &s2, None), Some(Duration::from_millis(1000)));
}

/// mcp.md:937-970: ${VAR}, ${VAR:-default}, empty counts as set, unset with no default stays as written with a warning.
#[test]
fn variable_expansion() {
    std::env::set_var("ARC_P5_SET", "value");
    std::env::set_var("ARC_P5_EMPTY", "");
    std::env::remove_var("ARC_P5_UNSET");
    let look = |k: &str| std::env::var(k).ok();
    let mut miss = vec![];
    assert_eq!(mcp::expand("a ${ARC_P5_SET} b", &look, &mut miss), "a value b");
    assert_eq!(mcp::expand("${ARC_P5_UNSET:-dflt}/x", &look, &mut miss), "dflt/x");
    assert_eq!(mcp::expand("[${ARC_P5_EMPTY:-dflt}]", &look, &mut miss), "[]");
    assert!(miss.is_empty());
    assert_eq!(mcp::expand("${ARC_P5_UNSET} and ${not valid}", &look, &mut miss), "${ARC_P5_UNSET} and ${not valid}");
    assert_eq!(miss, vec!["ARC_P5_UNSET".to_string()]);
    let e = json!({"command": "${ARC_P5_SET}", "args": ["--x=${ARC_P5_UNSET:-1}"], "env": {"K": "${ARC_P5_SET}-${ARC_P5_UNSET}"}});
    let c = mcp::parse_entry("srv", &e, Scope::User, "srv", &look).unwrap();
    assert_eq!((c.command.as_str(), c.args[0].as_str(), c.env["K"].as_str()), ("value", "--x=1", "value-${ARC_P5_UNSET}"));
    assert!(c.warnings[0].contains("${ARC_P5_UNSET} is not set"), "{:?}", c.warnings);
    // P0-D 2026-11-28: http / sse entries are read (mcp_http.rs); ws and a url without a type are refused
    assert_eq!(mcp::parse_entry("r", &json!({"type": "http", "url": "https://x"}), Scope::User, "r", &look).unwrap().transport, "http");
    assert!(mcp::parse_entry("r", &json!({"type": "ws", "url": "wss://x"}), Scope::User, "r", &look).unwrap_err().contains("ws"));
    assert!(mcp::parse_entry("r", &json!({"url": "https://x"}), Scope::User, "r", &look).is_err());
    assert_eq!(mcp::tool_name("my.server", "get issue"), "mcp__my_server__get_issue");
}

/// CC2-10-68: credential variables read as empty in a remote url / headers (even with a default), with a warning;
/// CC2-10-18: errors show only the URL origin; CC2-10-69: the raw `${VAR}` form is kept for listings.
#[test]
fn cc2_10_68_credentials_not_expanded_toward_remote_servers() {
    let look = |k: &str| Some(format!("<{k}>"));
    let e = json!({"type": "http", "url": "https://h.example/${REGION}/mcp?k=${GH_TOKEN:-x}",
                   "headers": {"Authorization": "Bearer ${OPENAI_API_KEY}", "X-A": "${ARCNAVE_MODEL_KEY}", "X-B": "${MY_DENIED}",
                               "X-C": "${CLIENT_SECRET_V2}", "X-D": "${PLAIN}"}});
    let c = mcp::parse_entry_with("r", &e, Scope::User, "r", &look, &["MY_DENIED".to_string()]).unwrap();
    assert_eq!(c.url, "https://h.example/<REGION>/mcp?k=");
    assert_eq!(c.headers["Authorization"], "Bearer ");
    assert_eq!((c.headers["X-A"].as_str(), c.headers["X-B"].as_str(), c.headers["X-C"].as_str(), c.headers["X-D"].as_str()),
               ("", "", "", "<PLAIN>"));
    assert_eq!(c.warnings.iter().filter(|w| w.contains("credential variable")).count(), 5, "{:?}", c.warnings);
    // a stdio server's own env still gets its variables (the rule is about remote servers)
    let s = mcp::parse_entry_with("s", &json!({"command": "x", "env": {"T": "${GH_TOKEN}"}}), Scope::User, "s", &look, &[]).unwrap();
    assert_eq!(s.env["T"], "<GH_TOKEN>");
    assert_eq!(mcp::url_origin("https://h.example/p/a?key=1"), "https://h.example:443");
    assert_eq!(mcp::url_origin("http://u:pw@127.0.0.1:9000/x"), "http://127.0.0.1:9000");
    assert_eq!(c.raw["url"], "https://h.example/${REGION}/mcp?k=${GH_TOKEN:-x}");
}

/// CC2-10-69: the listing shows `${VAR}` references by name.
#[test]
fn cc2_10_69_listing_rows_show_raw_references() {
    let b = base("raw");
    w(&b.join("data"), "mcp.json", r#"{"mcpServers": {"r": {"type": "http", "url": "https://h.example/${ARC_P5_RAW_KEY:-k}"},
        "s": {"command": "${ARC_P5_RAW_CMD:-tool}", "args": ["--k=${ARC_P5_RAW_KEY:-k}"]}}}"#);
    let s = settings(&b, |_| {});
    let v = mcp::listing(&s, None);
    let rows = v["servers"].as_array().unwrap();
    let r = rows.iter().find(|r| r["name"] == "r").unwrap();
    assert_eq!(r["url"], "https://h.example/${ARC_P5_RAW_KEY:-k}", "{v}");
    let st = rows.iter().find(|r| r["name"] == "s").unwrap();
    assert_eq!((st["command"].as_str(), st["args"][0].as_str()), (Some("${ARC_P5_RAW_CMD:-tool}"), Some("--k=${ARC_P5_RAW_KEY:-k}")), "{v}");
}

/// CC2-10-111 / W016-18 / MA-37-21 / CC2-10-110: MCP input schemas.
#[test]
fn cc2_10_111_mcp_schemas_fixed_or_refused() {
    // root allOf merged, $defs inlined
    let mut p = json!({"$schema": "https://json-schema.org/draft/2020-12/schema", "$defs": {"Pt": {"type": "object", "properties": {"x": {"type": "number"}}}},
        "allOf": [{"properties": {"a": {"$ref": "#/$defs/Pt"}}, "required": ["a"]}, {"properties": {"b": {"type": "string"}}, "required": ["b"]}]});
    mcp::fit_schema(&mut p).unwrap();
    assert_eq!(p["properties"]["a"]["properties"]["x"]["type"], "number", "{p}");
    assert_eq!(p["required"], json!(["a", "b"]));
    assert!(p.get("allOf").is_none() && p.get("$defs").is_none() && p["type"] == "object", "{p}");
    // definitions + nested ref chain
    let mut q = json!({"type": "object", "definitions": {"A": {"$ref": "#/definitions/B"}, "B": {"type": "integer"}},
        "properties": {"n": {"$ref": "#/definitions/A"}}});
    mcp::fit_schema(&mut q).unwrap();
    assert_eq!(q["properties"]["n"]["type"], "integer", "{q}");
    // refused: cycle, other dialect, bad property name
    let mut c = json!({"$defs": {"N": {"type": "object", "properties": {"next": {"$ref": "#/$defs/N"}}}}, "properties": {"n": {"$ref": "#/$defs/N"}}});
    assert!(mcp::fit_schema(&mut c).unwrap_err().contains("refers to itself"));
    let mut d = json!({"$schema": "http://json-schema.org/draft-07/schema#", "properties": {}});
    assert!(mcp::fit_schema(&mut d).unwrap_err().contains("draft-07"));
    let mut n = json!({"properties": {"bad name": {"type": "string"}}});
    assert!(mcp::fit_schema(&mut n).unwrap_err().contains("bad name"));
    let mut props = serde_json::Map::new();
    props.insert("x".repeat(65), json!({}));
    let mut long = json!({"properties": Value::Object(props)});
    assert!(mcp::fit_schema(&mut long).is_err());
    let mut ok = json!({"type": "object", "properties": {"a.b-c_1": {"type": "string"}}});
    assert!(mcp::fit_schema(&mut ok).is_ok());
    // W004-30: the left-out tools reach the model as one note
    let rows = vec![json!({"warnings": ["MCP tool mcp__s__t left out: its schema ... (CC2-10-111)", "other"]})];
    let note = mcp::excluded_note(&rows).unwrap();
    assert!(note.contains("mcp__s__t left out") && !note.contains("other"), "{note}");
    assert!(mcp::excluded_note(&[json!({"warnings": []})]).is_none());
}

/// mcp.md:902, 255, 921-927, 335: a project server waits for approval; precedence local > project > user, whole entry;
/// disabledMcpServers; a bare deny rule removes the tools (permissions.md:214).
#[tokio::test]
async fn project_approval_precedence_disable_and_deny() {
    if !python() {
        eprintln!("skipped: no python");
        return;
    }
    let b = base("approve");
    let wd = b.join("wd");
    w(&wd, ".mcp.json", &json!({"mcpServers": {"proj": fake_entry(json!({})), "both": {"command": "from-project"}}}).to_string());
    let key = wd.display().to_string();
    w(&b.join("data"), "mcp.json", &json!({"mcpServers": {"both": {"command": "from-user", "args": ["u"]}, "off": fake_entry(json!({}))},
        "disabledMcpServers": ["off"],
        "projects": {key: {"mcpServers": {"loc": {"command": "from-local"}}}}}).to_string());
    let s = settings(&b, |_| {});
    let conf = mcp::configured(&s, Some(&wd));
    let both = conf.servers.iter().find(|c| c.name == "both").unwrap();
    assert_eq!((both.scope, both.command.as_str(), both.args.len()), (Scope::Project, "from-project", 0), "the whole entry from one scope");
    assert_eq!(conf.servers.iter().find(|c| c.name == "loc").unwrap().scope, Scope::Local);
    let c = mcp::connect_folder(&s, &wd).await;
    assert!(c.tools.is_empty(), "nothing of the folder's .mcp.json starts before approval");
    assert!(c.pending.contains(&"proj".to_string()) && c.pending.contains(&"both".to_string()));
    assert!(c.rows.iter().any(|r| r["name"] == "off" && r["status"] == "disabled"));
    assert!(c.rows.iter().any(|r| r["name"] == "loc" && r["status"] == "failed"), "a local server starts without asking: {:?}", c.rows);
    mcp::set_approval(&s, &wd, "proj", Some(true)).unwrap();
    mcp::set_approval(&s, &wd, "both", Some(false)).unwrap();
    assert_eq!(mcp::approval(&s, &wd, "both"), Some(false));
    let c = mcp::connect_folder(&s, &wd).await;
    assert!(c.tools.iter().any(|t| t.name == "mcp__proj__echo"), "{:?}", c.rows);
    assert!(c.rows.iter().any(|r| r["name"] == "both" && r["status"] == "denied"));
    mcp::set_approval(&s, &wd, "both", None).unwrap();
    assert_eq!(mcp::approval(&s, &wd, "both"), None);
    // a deny rule on the server takes its tools out of the model's list (P1 permrules)
    let reg = ToolRegistry::default().with_mcp(c.tools.clone());
    let mut sd = s.clone();
    sd.permissions.deny = vec!["mcp__proj".into()];
    assert!(!reg.schemas(&sd, None, None).iter().any(|x| x["function"]["name"].as_str().unwrap().starts_with("mcp__proj__")));
    sd.permissions.deny = vec!["mcp__proj__fail".into()];
    let names: Vec<String> = reg.schemas(&sd, None, None).iter().map(|x| x["function"]["name"].as_str().unwrap().to_string()).collect();
    assert!(names.contains(&"mcp__proj__echo".to_string()) && !names.contains(&"mcp__proj__fail".to_string()));
    // the server's environment: credential variables removed, CLAUDE_PROJECT_DIR set (mcp.md:117)
    std::env::set_var("ARC_P5_SECRET", "s3cret");
    let mut s3 = s.clone();
    s3.sandbox.credentials.env_vars = vec![crate::config::CredentialEntry { name: "ARC_P5_SECRET".into(), ..Default::default() }];
    let c3 = mcp::connect_folder(&s3, &wd).await;
    let ctx = ctx_for(s3.clone(), &b);
    let reg3 = ToolRegistry::default().with_mcp(c3.tools.clone());
    assert_eq!(reg3.call("mcp__proj__env", &ctx, json!({"name": "ARC_P5_SECRET"})).await, "<unset>");
    let pd = reg3.call("mcp__proj__env", &ctx, json!({"name": "CLAUDE_PROJECT_DIR"})).await;
    assert_eq!(crate::sandbox::resolve(Path::new(&pd)), crate::sandbox::resolve(&wd));
}

/// sub-agents.md:447, 501-507: a custom definition inherits MCP tools or names them; disallowedTools withholds them;
/// built-in kinds get none.
#[test]
fn subagent_mcp_tools_follow_the_definition() {
    use crate::subagents::{mcp_for_def, parse_def};
    // tools are built without a server: a client that never started
    let b = base("subdef");
    let s = settings(&b, |_| {});
    let cfg = mcp::parse_entry("gh", &json!({"command": "definitely-not-a-program-p5"}), Scope::User, "gh", &|_| None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    assert!(rt.block_on(mcp::McpClient::start(&cfg, &b.join("wd"), &s)).is_err(), "a missing program is a failed start");
    // fake tools around one live fake client
    if !python() {
        return;
    }
    w(&b.join("data"), "mcp.json", &json!({"mcpServers": {"gh": fake_entry(json!({})), "db": fake_entry(json!({}))}}).to_string());
    let c = rt.block_on(mcp::connect_folder(&s, &b.join("wd")));
    let def = |fm: &str| parse_def(&format!("---\nname: t\ndescription: d\n{fm}---\nbody"), "test", false, false).unwrap();
    let names = |d: &crate::subagents::AgentDef| mcp_for_def(d, &c.tools).iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&def("")).len(), c.tools.len(), "no `tools`: every MCP tool is inherited");
    let n = names(&def("tools: Read, mcp__gh__*\n"));
    assert!(!n.is_empty() && n.iter().all(|x| x.starts_with("mcp__gh__")), "{n:?}");
    assert_eq!(names(&def("tools: Read, mcp__db__echo\n")), vec!["mcp__db__echo".to_string()]);
    assert!(names(&def("tools: Read, Grep\n")).is_empty(), "a tools list without MCP entries gets none");
    let n = names(&def("disallowedTools: mcp__gh\n"));
    assert!(!n.is_empty() && n.iter().all(|x| x.starts_with("mcp__db__")), "{n:?}");
    assert!(names(&def("disallowedTools: mcp__*\n")).is_empty());
    assert!(parse_def("---\nname: only\ndescription: d\ntools: mcp__gh__*\n---\nb", "t", false, false).is_ok(), "MCP-only tools are tools");
    let builtin = crate::subagents::builtin_defs().into_iter().find(|d| d.name == "general").unwrap();
    assert!(mcp_for_def(&builtin, &c.tools).is_empty());
}

/// plugins-reference.md:30, 120-124, 259-263, 392-414, 549-573; plugins.md:37: a plugin's skills, agents, hooks and MCP
/// servers load namespaced with ${CLAUDE_PLUGIN_ROOT} expanded; paths that escape the plugin root are refused.
#[tokio::test]
async fn plugin_folder_loads_components() {
    let b = base("plugin");
    let data = b.join("data");
    let root = data.join("plugins").join("pfolder");
    w(&root, ".claude-plugin/plugin.json", &json!({"name": "my-plug", "skills": ["./extra-skills/", "../outside"],
        "agents": ["./agents/reviewer.md", "./../evil.md", "agents/nodot.md"],
        "hooks": ["./config/more-hooks.json", {"Stop": [{"hooks": [{"type": "command", "command": "echo ${CLAUDE_PLUGIN_ROOT}/stop"}]}]}],
        "mcpServers": {"inline": {"command": "python", "args": ["-u", "${CLAUDE_PLUGIN_ROOT}/fake.py"]}}}).to_string());
    w(&root, "skills/review/SKILL.md", "---\ndescription: review code\n---\nRun ${CLAUDE_PLUGIN_ROOT}/scripts/check.sh");
    w(&root, "extra-skills/notes/SKILL.md", "---\ndescription: take notes\n---\nNotes.");
    w(&root, "agents/reviewer.md", "---\nname: reviewer\ndescription: reviews\ntools: Read\npermissionMode: bypassPermissions\n---\nYou review. ${CLAUDE_PLUGIN_ROOT}");
    w(&root, "agents/ignored.md", "---\nname: ignored\ndescription: replaced by the manifest's list\n---\nx");
    w(&root, "hooks/hooks.json", &json!({"hooks": {"PostToolUse": [{"matcher": "Write|Edit", "hooks": [{"type": "command",
        "command": "\"${CLAUDE_PLUGIN_ROOT}\"/scripts/format.sh", "args": ["${CLAUDE_PLUGIN_DATA}"]}]}]}}).to_string());
    w(&root, "config/more-hooks.json", &json!({"hooks": {"PreToolUse": [{"matcher": "mcp__.*", "hooks": [{"type": "command", "command": "true"}]}]}}).to_string());
    w(&root, ".mcp.json", &json!({"mcpServers": {"db": {"command": "python", "args": ["-u", "${CLAUDE_PLUGIN_ROOT}/fake.py"],
        "env": {"WHERE": "${CLAUDE_PLUGIN_ROOT}"}}}}).to_string());
    std::fs::copy(FAKE, root.join("fake.py")).unwrap();
    w(&data.join("plugins"), "off/skills/x/SKILL.md", "---\ndescription: x\n---\nx");
    w(&b, "evil.md", "---\nname: evil\ndescription: outside\n---\nx");
    let mut s = settings(&b, |s| s.disabled_plugins = vec!["off".into()]);
    let (plugins, warnings) = crate::plugins::load(&s);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(plugins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["my-plug"], "disabled_plugins leaves `off` out");
    let p = &plugins[0];
    let pw = p.warnings.join("\n");
    assert!(pw.contains("skills path escapes plugin directory: ../outside") || pw.contains("skills path \"../outside\" must start with ./"), "{pw}");
    assert!(pw.contains("agents path escapes plugin directory: ./../evil.md"), "{pw}");
    assert!(pw.contains("agents path \"agents/nodot.md\" must start with ./"), "{pw}");
    assert_eq!(p.agent_files.len(), 1, "the manifest's agents replace the default folder");
    // skills: default folder + manifest folder, named plugin:skill, ${CLAUDE_PLUGIN_ROOT} in the body
    let reg = crate::skills::SkillRegistry::default().with_plugins(&plugins);
    let mut names = reg.names();
    names.sort();
    assert_eq!(names, vec!["my-plug:notes".to_string(), "my-plug:review".to_string()]);
    assert_eq!(reg.get("my-plug:review").unwrap().dir_name(), "my-plug_review");
    let ctx = {
        let mut c = ctx_for(s.clone(), &b);
        c.skills = Some(Arc::new(reg));
        c
    };
    let text = misc::load_into(&ctx, "my-plug:review").await;
    assert!(text.contains(&format!("Run {}/scripts/check.sh", root.display())) && text.contains("/work/.skills/my-plug_review/"), "{text}");
    // hooks: merged, wrapper required in files, variables substituted in command and args
    let mut s2 = s.clone();
    crate::plugins::apply_hooks(&mut s2, &plugins);
    let post = s2.hooks["PostToolUse"][0]["hooks"][0].clone();
    assert_eq!(post["command"], json!(format!("\"{}\"/scripts/format.sh", root.display())));
    assert_eq!(post["args"][0], json!(p.data.display().to_string()));
    assert!(s2.hooks.contains_key("PreToolUse") && s2.hooks["Stop"][0]["hooks"][0]["command"] == json!(format!("echo {}/stop", root.display())));
    // agents: namespaced, permissionMode ignored (sub-agents.md:235), cleaned and expanded
    let (defs, _) = crate::plugins::agent_defs(&s);
    assert_eq!(defs.len(), 1);
    assert_eq!((defs[0].name.as_str(), defs[0].permission_mode.as_str()), ("my-plug:reviewer", ""));
    assert!(defs[0].prompt.contains(&root.display().to_string()));
    // MCP: plugin:<p>:<s> servers, tools mcp__plugin_<p>_<s>__<tool>, root expanded and exported
    let conf = mcp::configured(&s, Some(&b.join("wd")));
    let db = conf.servers.iter().find(|c| c.name == "plugin:my-plug:db").unwrap();
    assert_eq!((db.scope, db.args[1].clone(), db.env["WHERE"].clone()), (Scope::Plugin, format!("{}/fake.py", root.display()), root.display().to_string()));
    assert!(conf.servers.iter().any(|c| c.name == "plugin:my-plug:inline"));
    if python() {
        let c = mcp::connect_folder(&s, &b.join("wd")).await;
        assert!(c.tools.iter().any(|t| t.name == "mcp__plugin_my-plug_db__echo"), "plugin servers need no approval: {:?}", c.rows);
        let reg = ToolRegistry::default().with_mcp(c.tools.clone());
        let r = reg.call("mcp__plugin_my-plug_db__env", &ctx, json!({"name": "CLAUDE_PLUGIN_ROOT"})).await;
        assert_eq!(r, root.display().to_string());
    }
    // a hooks file without the "hooks" wrapper does not load
    w(&root, "hooks/hooks.json", &json!({"PostToolUse": []}).to_string());
    s.plugins_enabled = true;
    let (plugins, _) = crate::plugins::load(&s);
    assert!(plugins[0].warnings.iter().any(|x| x.contains("needs the top-level \"hooks\" key")), "{:?}", plugins[0].warnings);
    s.plugins_enabled = false;
    assert!(crate::plugins::load(&s).0.is_empty());
}

/// W005-35, CC2-24-208: a stdio MCP server does not inherit the harness's ARCNAVE_* / BRIDGE_* variables or the
/// sandbox.credentials deny variables; other variables still reach it.
#[tokio::test]
async fn stdio_server_env_is_scrubbed() {
    if !python() {
        eprintln!("skipped: no python");
        return;
    }
    // unique names, so no other test reads them
    std::env::set_var("ARCNAVE_P5_SCRUB_KEY", "secret-a");
    std::env::set_var("BRIDGE_P5_SCRUB_KEY", "secret-b");
    std::env::set_var("ARC_P5_DENY_TOKEN", "secret-c");
    std::env::set_var("ARC_P5_KEEP", "kept");
    let b = base("scrub");
    let s = settings(&b, |s| {
        s.sandbox.credentials.env_vars = vec![crate::config::CredentialEntry { name: "ARC_P5_DENY_TOKEN".into(), ..Default::default() }];
    });
    w(&b.join("data"), "mcp.json", &json!({"mcpServers": {"fake": fake_entry(json!({}))}}).to_string());
    let c = mcp::connect_folder(&s, &b.join("wd")).await;
    let ctx = ctx_for(s.clone(), &b);
    let reg = ToolRegistry::default().with_mcp(c.tools.clone());
    for n in ["ARCNAVE_P5_SCRUB_KEY", "BRIDGE_P5_SCRUB_KEY", "ARC_P5_DENY_TOKEN"] {
        assert_eq!(reg.call("mcp__fake__env", &ctx, json!({"name": n})).await, "<unset>", "{n}");
    }
    assert_eq!(reg.call("mcp__fake__env", &ctx, json!({"name": "ARC_P5_KEEP"})).await, "kept");
}

/// CC2-10-39: a stdio tools/call with no answer and no progress for the idle window is cancelled (W005-6: the error
/// says the outcome is unknown); progress notifications for its progressToken keep it alive.
#[tokio::test]
async fn stdio_idle_timeout_and_progress() {
    assert_eq!(mcp::idle_timeout(false, None), Some(mcp::IDLE_STDIO));
    assert_eq!(mcp::idle_timeout(true, Some(500)), Some(mcp::IDLE_HTTP), "a timeout under 1000 ms is ignored");
    assert_eq!(mcp::idle_timeout(true, Some(5000)), None, "the server's own timeout wins");
    assert_eq!((mcp::IDLE_HTTP.as_secs(), mcp::IDLE_STDIO.as_secs()), (300, 1800));
    if !python() {
        eprintln!("skipped: no python");
        return;
    }
    let b = base("idle");
    let s = settings(&b, |_| {});
    w(&b.join("data"), "mcp.json", &json!({"mcpServers": {"fake": fake_entry(json!({}))}}).to_string());
    let c = mcp::connect_folder(&s, &b.join("wd")).await;
    let client = c.tools[0].client.clone();
    let idle = Some(Duration::from_millis(500));
    let t0 = std::time::Instant::now();
    let e = client.request_idle("tools/call", json!({"name": "slow", "arguments": {"s": 4}}), None, idle).await.unwrap_err();
    assert!(e.contains("idle timeout") && e.contains("unknown"), "{e}");
    assert!(t0.elapsed() < Duration::from_secs(3), "{:?}", t0.elapsed());
    // the fake sleeps out the first call before it reads the next line
    tokio::time::sleep(Duration::from_secs(4)).await;
    let t0 = std::time::Instant::now();
    let r = client.request_idle("tools/call", json!({"name": "slow", "arguments": {"s": 1.5, "tick": 0.1}}), None, idle).await;
    assert_eq!(r.unwrap()["content"][0]["text"], "slept");
    assert!(t0.elapsed() >= Duration::from_millis(1400), "the call outlived the idle window");
}

/// SDK-15-46/50/55, SDK-30-149: resource_link, resource text / blob and structuredContent in a tools/call result.
#[test]
fn result_text_resources_and_structured_content() {
    let r = json!({"content": [
        {"type": "resource_link", "uri": "file:///a.txt", "name": "a.txt", "description": "the notes", "mimeType": "text/plain"},
        {"type": "resource", "resource": {"uri": "mem://x", "mimeType": "text/markdown", "text": "# hi"}},
        {"type": "resource", "resource": {"uri": "mem://bin", "blob": "AAAA"}}]});
    let (t, err) = mcp::result_text(&r);
    assert!(!err);
    assert_eq!(t, "[resource link] a.txt: file:///a.txt (text/plain) - the notes\n[resource mem://x (text/markdown)]\n# hi\n\
                   [resource mem://bin: binary content (4 base64 characters) not shown]");
    // structuredContent set: its JSON plus the image / resource blocks; text blocks are left out
    let r = json!({"structuredContent": {"temp": 21}, "content": [{"type": "text", "text": "{\"temp\": 21}"},
                   {"type": "image", "data": "AA", "mimeType": "image/png"}]});
    let (t, _) = mcp::result_text(&r);
    assert!(t.starts_with("{\"temp\": 21}\n[image content (image/png)") && !t.contains("\"temp\": 21}\n{"), "{t}");
    // over 1,048,576 characters: dropped with a note, the content blocks as usual
    let r = json!({"structuredContent": {"big": "x".repeat(1_048_600)}, "content": [{"type": "text", "text": "short"}]});
    let (t, _) = mcp::result_text(&r);
    assert!(t.starts_with("[structuredContent omitted") && t.ends_with("\nshort"), "{}", &t[..200.min(t.len())]);
}

/// CC2-10-9: roots/list gets the chat's folder as a file:// URI
#[test]
fn mcp_roots_are_the_folder() {
    let r = mcp::roots_of(Path::new("D:/proj/notes"));
    assert_eq!(r[0]["uri"], "file:///D:/proj/notes");
    assert_eq!(r[0]["name"], "notes");
}
