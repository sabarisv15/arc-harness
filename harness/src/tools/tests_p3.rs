//! P3 skills at the tool level: disable-model-invocation, `/name args` substitutions, `!`cmd`` injection under the
//! permission rules and the skill_shell_execution policy, allowed-tools as a turn grant (skills.md:503-536, 600-639,
//! 734-824).
use super::*;
use crate::config::Settings;
use crate::sandbox::Sandbox;
use std::path::PathBuf;

fn w(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn env(tag: &str, tune: impl FnOnce(&mut Settings)) -> (ToolContext, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("arc-p3t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (wd, bundled) = (base.join("wd"), base.join("bundled"));
    std::fs::create_dir_all(&wd).unwrap();
    std::fs::create_dir_all(&bundled).unwrap();
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    tune(&mut s);
    let s = Arc::new(s);
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    sb.tested = true;
    let mut ctx = ToolContext::new(s, sb, "p3sess");
    ctx.workdir = wd.display().to_string();
    (ctx, wd, bundled)
}

fn with_skills(ctx: &mut ToolContext, bundled: &Path, wd: &Path) {
    ctx.skills = Some(Arc::new(SkillRegistry::new(bundled).with_folder(wd)));
}

#[tokio::test]
async fn disable_model_invocation_needs_the_users_slash_name() {
    let (mut ctx, wd, bundled) = env("dmi", |_| {});
    w(&wd, ".claude/skills/deploy/SKILL.md", "---\ndescription: ship it\ndisable-model-invocation: true\n---\nDeploy to $0 now.");
    with_skills(&mut ctx, &bundled, &wd);
    let reg = default_registry();
    ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).user_task = "please deploy".into();
    let r = reg.call("load_skill", &ctx, json!({"name": "deploy"})).await;
    assert!(r.starts_with("[error] skill 'deploy' runs only when the user asks"), "{r}");
    ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).user_task = "go ahead and /deploy to staging".into();
    let r = reg.call("load_skill", &ctx, json!({"name": "deploy"})).await;
    assert!(r.contains("<skill_content name=\"deploy\" source=\"folder\">") && r.contains("Deploy to $0 now."), "{r}");
    // the user's `/deploy staging`: arguments substituted
    let (mut ctx, wd, bundled) = env("dmi2", |_| {});
    w(&wd, ".claude/skills/deploy/SKILL.md", "---\ndescription: ship it\ndisable-model-invocation: true\n---\nDeploy to $0 now.");
    with_skills(&mut ctx, &bundled, &wd);
    let r = misc::load_into_args(&ctx, "deploy", Some("staging")).await;
    assert!(r.contains("Deploy to staging now."), "{r}");
}

#[tokio::test]
async fn injected_commands_follow_policy_and_permission_rules() {
    // bundled skill: an allowed command runs and its output replaces the pattern; vars are substituted in it
    let (mut ctx, wd, bundled) = env("inj", |s| s.permissions.deny = vec!["Bash(rm *)".into()]);
    w(&bundled, "hello/SKILL.md", "---\nname: hello\ndescription: d\nallowed-tools: Bash(echo *)\n---\nSaid: !`echo from-shell-${CLAUDE_SESSION_ID}`\nArgs: $ARGUMENTS");
    w(&bundled, "denied/SKILL.md", "---\nname: denied\ndescription: d\n---\nX !`rm -f nothing.txt`");
    w(&bundled, "unruled/SKILL.md", "---\nname: unruled\ndescription: d\n---\nX !`touch made.txt`");
    w(&bundled, "failing/SKILL.md", "---\nname: failing\ndescription: d\nallowed-tools: Bash(false)\n---\nX !`false`");
    w(&wd, ".claude/skills/proj/SKILL.md", "---\ndescription: d\nallowed-tools: Bash(echo *)\n---\nP: !`echo project-ran`");
    with_skills(&mut ctx, &bundled, &wd);
    let r = misc::load_into_args(&ctx, "hello", Some("$1 \"x y\"")).await;
    assert!(r.contains("Said: from-shell-p3sess") && r.contains("Args: $1 \"x y\""), "{r}");
    assert!(ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skill_allow.contains(&"Bash(echo *)".to_string()), "allowed-tools granted for the turn");
    let r = misc::load_into(&ctx, "denied").await;
    assert!(r.starts_with("[error] skill denied was not loaded: Shell command permission check failed") && r.contains("Bash(rm *)"), "{r}");
    assert!(!ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skills_loaded.contains("denied"), "an aborted skill is not marked loaded");
    let r = misc::load_into(&ctx, "unruled").await;
    assert!(r.contains("no allow rule covers it") && !wd.join("made.txt").exists(), "{r}");
    let r = misc::load_into(&ctx, "failing").await;
    assert!(r.contains("Shell command failed for pattern \"!`false`\""), "{r}");
    // a folder skill under the default bundled-only policy: not run
    let r = misc::load_into(&ctx, "proj").await;
    assert!(r.contains("P: [shell command execution disabled by policy]") && !r.contains("project-ran"), "{r}");
    // skill_shell_execution: all runs it
    let (mut ctx, wd, bundled) = env("inj-all", |s| s.skill_shell_execution = "all".into());
    w(&wd, ".claude/skills/proj/SKILL.md", "---\ndescription: d\nallowed-tools: Bash(echo *)\n---\nP: !`echo project-ran`");
    with_skills(&mut ctx, &bundled, &wd);
    assert!(misc::load_into(&ctx, "proj").await.contains("P: project-ran"));
}
