//! 2026-11-28 (Claude-app parity, apps/docs/claude-parity-audit-20261128.md C 76-90): two tools that act on the
//! user's own desktop, each offered only when the message turns it on (api/manage.rs apply_switches).
//!
//! R13 `computer` (Claude "computer use", Claude Help Center ha-14128542.txt; the Anthropic computer use tool docs,
//! docs/reference/anthropic-raw/inv/cu.txt): Windows only, through PowerShell (System.Drawing screen capture, user32
//! SetCursorPos / SendInput / GetCursorPos via Add-Type). Written from those docs:
//!  - members and their inputs: cu.txt:144-155 (screenshot, zoom, left/right/middle/double/triple_click,
//!    left_click_drag, mouse_move, left_mouse_down/up, cursor_position, scroll, type, key, wait)
//!  - coordinates are screenshot pixels; screenshots are scaled down (here to at most 1280 px wide, the 1280x720
//!    baseline of cu.txt:282, 299) and coordinates scaled back up before they are used (cu.txt:157, 273-277)
//!  - only screenshot and zoom return an image, the others a short text (cu.txt:56, 75)
//!  - the first action of a chat goes through the approval gate ("Allow Arcnave to control this computer?",
//!    ha-14128542.txt: Claude asks before it controls your computer), whatever the permission mode
//!  - never types into a password field: the focused element is checked with UI Automation (IsPassword) before every
//!    `type`, and refused (cu.txt:126 on the risk of logins; Claude in Chrome / computer use never enter passwords)
//!  - every action is sent as a `computer_action` event with a one-line title, so the step shows what was done
//!
//! R14 `browser`: each action goes to the desktop app's browser broker (apps/desktop/browser.cjs): the broker file
//! (ARCNAVE_BROWSER_BROKER, else <data_dir>/browser-broker.json) = {"port", "token"}; POST
//! http://127.0.0.1:<port>/browser with `Authorization: Bearer <token>` and {"target", "action", ...args}. The broker
//! asks the user per site; a screenshot comes back as image_png_b64 and goes to the model as an image. Browsing loads
//! web pages, so it works only while the message has Web on (CLAUDE.md "Stay offline").

use super::{Tool, ToolContext, ToolFuture};
use base64::Engine;
use serde_json::{json, Map, Value};
use std::time::Duration;

pub const MAX_SHOT_W: i64 = 1280;
const PS_TIMEOUT: Duration = Duration::from_secs(30);

/// The C# helper the PowerShell scripts compile (Add-Type): DPI awareness, capture, mouse, keyboard, focus check.
const CS: &str = r#"
using System; using System.Runtime.InteropServices; using System.Drawing; using System.Drawing.Imaging; using System.IO;
public static class ArcDesk {
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] static extern short VkKeyScan(char c);
  [DllImport("user32.dll", SetLastError=true)] static extern uint SendInput(uint n, INPUT[] i, int size);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
  [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx; public int dy; public int mouseData; public uint dwFlags; public uint time; public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit)] struct UNION { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
  [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public UNION u; }
  public static void Init() { try { SetProcessDPIAware(); } catch {} }
  public static int W() { return GetSystemMetrics(0); }
  public static int H() { return GetSystemMetrics(1); }
  public static double Scale() { return Math.Min(1.0, 1280.0 / Math.Max(1, W())); }
  public static string Shot(int x0, int y0, int x1, int y1) {
    int w = Math.Max(1, x1 - x0), h = Math.Max(1, y1 - y0);
    using (var b = new Bitmap(w, h)) {
      using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x0, y0, 0, 0, new Size(w, h));
      double s = Math.Min(1.0, 1280.0 / w); int tw = Math.Max(1, (int)Math.Round(w * s)), th = Math.Max(1, (int)Math.Round(h * s));
      using (var t = new Bitmap(b, new Size(tw, th))) using (var ms = new MemoryStream()) { t.Save(ms, ImageFormat.Png); return Convert.ToBase64String(ms.ToArray()); }
    }
  }
  static void Send(INPUT[] a) { SendInput((uint)a.Length, a, Marshal.SizeOf(typeof(INPUT))); }
  static INPUT M(uint f, int data) { var i = new INPUT(); i.type = 0; i.u.mi.dwFlags = f; i.u.mi.mouseData = data; return i; }
  static INPUT K(ushort vk, ushort scan, uint f) { var i = new INPUT(); i.type = 1; i.u.ki.wVk = vk; i.u.ki.wScan = scan; i.u.ki.dwFlags = f; return i; }
  public static void Move(int x, int y) { SetCursorPos(x, y); }
  public static POINT Pos() { POINT p; GetCursorPos(out p); return p; }
  public static void Button(string b, bool down) {
    uint f = b == "right" ? (down ? 0x0008u : 0x0010u) : b == "middle" ? (down ? 0x0020u : 0x0040u) : (down ? 0x0002u : 0x0004u);
    Send(new INPUT[] { M(f, 0) });
  }
  public static void Click(string b, int n) { for (int k = 0; k < n; k++) { Button(b, true); Button(b, false); System.Threading.Thread.Sleep(40); } }
  public static void Wheel(int clicks, bool horizontal) { Send(new INPUT[] { M(horizontal ? 0x01000u : 0x0800u, clicks * 120) }); }
  public static void KeyDown(ushort vk) { Send(new INPUT[] { K(vk, 0, Ext(vk)) }); }
  public static void KeyUp(ushort vk) { Send(new INPUT[] { K(vk, 0, Ext(vk) | 0x0002u) }); }
  static uint Ext(ushort vk) { return (vk >= 0x21 && vk <= 0x2E) || vk == 0x5B ? 0x0001u : 0u; }
  public static void Text(string s) {
    foreach (char c in s) {
      if (c == '\n') { KeyDown(0x0D); KeyUp(0x0D); continue; }
      Send(new INPUT[] { K(0, (ushort)c, 0x0004u), K(0, (ushort)c, 0x0004u | 0x0002u) });
    }
  }
  public static ushort Vk(char c) { return (ushort)(VkKeyScan(c) & 0xFF); }
  // app tiers: the process that owns the foreground window, or the top-level window under a screen point
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint flags);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
  static string ProcOf(IntPtr h) {
    if (h == IntPtr.Zero) return "";
    uint pid; GetWindowThreadProcessId(h, out pid);
    try { return System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch { return ""; }
  }
  public static string FgProc() { return ProcOf(GetForegroundWindow()); }
  public static string ProcAt(int x, int y) {
    var p = new POINT(); p.X = x; p.Y = y; var h = WindowFromPoint(p); var r = GetAncestor(h, 2);
    return ProcOf(r == IntPtr.Zero ? h : r);
  }
  public static string ProcAtCursor() { POINT p; GetCursorPos(out p); return ProcAt(p.X, p.Y); }
  public static bool LeftDown() { return (GetAsyncKeyState(1) & 0x8000) != 0; }
}
"#;

/// Key names (xdotool style, cu.txt:153 "Return", "ctrl+s", "alt+Tab") to Windows virtual-key codes; one character
/// goes through VkKeyScan in the script (0 here).
pub fn vk_of(name: &str) -> Option<u16> {
    let n = name.trim().to_lowercase();
    let v = match n.as_str() {
        "ctrl" | "control" | "control_l" | "control_r" => 0x11,
        "shift" | "shift_l" | "shift_r" => 0x10,
        "alt" | "alt_l" | "alt_r" | "option" => 0x12,
        "super" | "win" | "windows" | "cmd" | "command" | "meta" | "super_l" => 0x5B,
        "return" | "enter" | "kp_enter" => 0x0D,
        "tab" => 0x09,
        "escape" | "esc" => 0x1B,
        "backspace" | "back_space" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" => 0x2D,
        "space" => 0x20,
        "up" => 0x26, "down" => 0x28, "left" => 0x25, "right" => 0x27,
        "home" => 0x24, "end" => 0x23,
        "pageup" | "page_up" | "prior" => 0x21,
        "pagedown" | "page_down" | "next" => 0x22,
        "capslock" | "caps_lock" => 0x14,
        "printscreen" | "print" => 0x2C,
        "menu" | "apps" => 0x5D,
        _ => {
            if let Some(f) = n.strip_prefix('f').and_then(|x| x.parse::<u16>().ok()).filter(|k| (1..=24).contains(k)) {
                return Some(0x6F + f);
            }
            let cs: Vec<char> = n.chars().collect();
            if cs.len() == 1 {
                return Some(0); // VkKeyScan in the script
            }
            return None;
        }
    };
    Some(v)
}

fn ps_str(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// One key combination as PowerShell lines: modifiers down, the key, then everything up in reverse.
pub fn key_script(combo: &str, repeat: u32) -> Result<String, String> {
    let parts: Vec<&str> = combo.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return Err("key needs text, e.g. \"Return\" or \"ctrl+s\"".into());
    }
    let mut codes = vec![];
    for p in &parts {
        match vk_of(p) {
            Some(0) => codes.push(format!("[ArcDesk]::Vk([char]{})", ps_str(p))),
            Some(v) => codes.push(format!("{v}")),
            None => return Err(format!("unknown key {p:?}")),
        }
    }
    let down: Vec<String> = codes.iter().map(|c| format!("[ArcDesk]::KeyDown({c})")).collect();
    let up: Vec<String> = codes.iter().rev().map(|c| format!("[ArcDesk]::KeyUp({c})")).collect();
    Ok(format!("for($k=0;$k -lt {repeat};$k++){{ {}; {}; Start-Sleep -Milliseconds 30 }}", down.join("; "), up.join("; ")))
}

fn coord(a: &Map<String, Value>, k: &str) -> Option<(f64, f64)> {
    let v = a.get(k)?.as_array()?;
    Some((v.first()?.as_f64()?, v.get(1)?.as_f64()?))
}

fn mods_of(a: &Map<String, Value>) -> Result<String, String> {
    let t = a.get("text").and_then(Value::as_str).unwrap_or("");
    if t.trim().is_empty() {
        return Ok(String::new());
    }
    let mut v = vec![];
    for m in t.split('+') {
        match vk_of(m) {
            Some(c) if [0x10, 0x11, 0x12, 0x5B].contains(&c) => v.push(c),
            _ => return Err(format!("modifier keys are shift, ctrl, alt or super, not {m:?}")),
        }
    }
    Ok(v.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(","))
}

/// The one-line title of an action (the step title and the computer_action event).
pub fn action_title(action: &str, a: &Map<String, Value>) -> String {
    let at = |k: &str| coord(a, k).map(|(x, y)| format!(" at ({}, {})", x as i64, y as i64)).unwrap_or_default();
    match action {
        "type" => {
            let t = a.get("text").and_then(Value::as_str).unwrap_or("");
            let short: String = t.chars().take(60).collect();
            format!("Type \"{short}{}\"", if t.chars().count() > 60 { "…" } else { "" })
        }
        "key" => format!("Press {}", a.get("text").and_then(Value::as_str).unwrap_or("")),
        "left_click" | "right_click" | "middle_click" | "double_click" | "triple_click" =>
            format!("{}{}", action.replace('_', " ").replace("left click", "Click"), at("coordinate")),
        "left_click_drag" => format!("Drag{} to{}", at("start_coordinate"), at("coordinate").trim_start_matches(" at")),
        "mouse_move" => format!("Move the mouse{}", at("coordinate")),
        "scroll" => format!("Scroll {} {}{}", a.get("scroll_direction").and_then(Value::as_str).unwrap_or("down"),
                            a.get("scroll_amount").and_then(Value::as_i64).unwrap_or(3), at("coordinate")),
        "zoom" => "Zoom into a screen region".into(),
        "screenshot" => "Take a screenshot".into(),
        "wait" => format!("Wait {} s", a.get("duration").and_then(Value::as_f64).unwrap_or(1.0)),
        other => other.replace('_', " "),
    }
}

/// The PowerShell body for one action (after Init and the screen scale `$s` are set). Coordinates arrive in screenshot
/// pixels and are divided by `$s` (cu.txt:157).
pub fn action_script(action: &str, a: &Map<String, Value>) -> Result<String, String> {
    let pt = |k: &str| -> Result<String, String> {
        let (x, y) = coord(a, k).ok_or_else(|| format!("{action} needs {k}: [x, y] in screenshot pixels"))?;
        if !(x.is_finite() && y.is_finite()) || x < 0.0 || y < 0.0 {
            return Err(format!("{k} must be two non-negative numbers"));
        }
        Ok(format!("[ArcDesk]::Move([int][Math]::Round({x}/$s), [int][Math]::Round({y}/$s))"))
    };
    let opt_move = |k: &str| -> Result<String, String> { if a.contains_key(k) { pt(k) } else { Ok(String::new()) } };
    let with_mods = |body: String| -> Result<String, String> {
        let m = mods_of(a)?;
        if m.is_empty() {
            return Ok(body);
        }
        Ok(format!("$m=@({m}); foreach($c in $m){{[ArcDesk]::KeyDown($c)}}; {body}; [array]::Reverse($m); foreach($c in $m){{[ArcDesk]::KeyUp($c)}}"))
    };
    Ok(match action {
        "screenshot" => "'IMG:' + [ArcDesk]::Shot(0, 0, [ArcDesk]::W(), [ArcDesk]::H())".into(),
        "zoom" => {
            let r: Vec<f64> = a.get("region").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
            if r.len() != 4 || r[2] <= r[0] || r[3] <= r[1] || r.iter().any(|x| *x < 0.0) {
                return Err("zoom needs region: [x0, y0, x1, y1] with x1 > x0 and y1 > y0, in screenshot pixels".into());
            }
            format!("'IMG:' + [ArcDesk]::Shot([int]({}/$s), [int]({}/$s), [Math]::Min([ArcDesk]::W(), [int]({}/$s)), [Math]::Min([ArcDesk]::H(), [int]({}/$s)))",
                    r[0], r[1], r[2], r[3])
        }
        "left_click" | "right_click" | "middle_click" | "double_click" | "triple_click" => {
            let (b, n) = match action { "right_click" => ("right", 1), "middle_click" => ("middle", 1), "double_click" => ("left", 2),
                                        "triple_click" => ("left", 3), _ => ("left", 1) };
            let mv = opt_move("coordinate")?;
            with_mods(format!("{mv}; Start-Sleep -Milliseconds 60; [ArcDesk]::Click('{b}', {n}); 'OK'"))?
        }
        "left_click_drag" => {
            let (s0, s1) = (pt("start_coordinate")?, pt("coordinate")?);
            with_mods(format!("{s0}; Start-Sleep -Milliseconds 60; [ArcDesk]::Button('left', $true); Start-Sleep -Milliseconds 120; {s1}; \
                               Start-Sleep -Milliseconds 120; [ArcDesk]::Button('left', $false); 'OK'"))?
        }
        "mouse_move" => format!("{}; 'OK'", pt("coordinate")?),
        "left_mouse_down" => "[ArcDesk]::Button('left', $true); 'OK'".into(),
        "left_mouse_up" => "[ArcDesk]::Button('left', $false); 'OK'".into(),
        "cursor_position" => "$p=[ArcDesk]::Pos(); 'POS:' + [int]($p.X*$s) + ',' + [int]($p.Y*$s)".into(),
        "scroll" => {
            let dir = a.get("scroll_direction").and_then(Value::as_str).unwrap_or("down");
            let n = a.get("scroll_amount").and_then(Value::as_i64).unwrap_or(3).clamp(1, 50);
            let (clicks, h) = match dir { "up" => (n, false), "down" => (-n, false), "left" => (-n, true), "right" => (n, true),
                                          d => return Err(format!("scroll_direction must be up, down, left or right, not {d:?}")) };
            let mv = opt_move("coordinate")?;
            with_mods(format!("{mv}; [ArcDesk]::Wheel({clicks}, ${h}); 'OK'"))?
        }
        "type" => {
            let t = a.get("text").and_then(Value::as_str).unwrap_or("");
            if t.is_empty() {
                return Err("type needs text".into());
            }
            if t.chars().count() > 5000 {
                return Err("type takes at most 5000 characters at a time".into());
            }
            let b64 = base64::engine::general_purpose::STANDARD.encode(t.as_bytes());
            // the focused element is checked first: a password box is refused (UI Automation IsPassword)
            format!("Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes; $pw=$false; \
                     try {{ $f=[System.Windows.Automation.AutomationElement]::FocusedElement; if ($f) {{ $pw=$f.Current.IsPassword }} }} catch {{}}; \
                     if ($pw) {{ 'PASSWORD' }} else {{ [ArcDesk]::Text([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{b64}'))); 'OK' }}")
        }
        "key" => {
            let t = a.get("text").and_then(Value::as_str).unwrap_or("");
            let rep = a.get("repeat").and_then(Value::as_u64).unwrap_or(1).clamp(1, 100) as u32;
            format!("{}; 'OK'", key_script(t, rep)?)
        }
        other => return Err(format!("unknown action {other:?}")),
    })
}

// ------------------------------------------------------------------ per-app tiers
//
// Claude Code desktop computer-use access tiers, 2026-11-29 audit (docs/reference/anthropic-rules/audit-20261129/
// skills-browser-computer-viz.md CU13-15): every app gets a tier. Web browsers are "read" (seen in screenshots, no
// clicks or typing: web pages go through the browser tool); terminals and code editors are "click" (plain left clicks
// and scrolling only: no typing, keys, right/middle clicks, modifier clicks or drags: commands go through bash); every
// other app is "full". The check runs before each action, in the same PowerShell call, against the app that gets the
// input at that moment: keyboard actions against the foreground window's process; pointer actions against the
// top-level window under the target point (on Windows a click goes to the window under the pointer, which may not be
// the foreground one; this also keeps the taskbar and other windows clickable to bring an app forward, which the
// source allows at any tier). Screenshots, zoom, cursor position and waiting are always allowed.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Read,
    Click,
    Full,
}

/// Process names (lower case, no ".exe", no trailing "64") of web browsers: tier read.
const READ_APPS: &[&str] = &["chrome", "chromium", "msedge", "iexplore", "firefox", "waterfox", "librewolf", "floorp", "zen",
    "brave", "opera", "opera_gx", "vivaldi", "arc", "comet", "thorium"];

/// Process names of terminals, shells and code editors: tier click.
const CLICK_APPS: &[&str] = &[
    // terminals and shells
    "windowsterminal", "wt", "openconsole", "conhost", "cmd", "powershell", "powershell_ise", "pwsh", "mintty", "git-bash",
    "bash", "sh", "wsl", "wslhost", "ubuntu", "ubuntu2204", "ubuntu2404", "debian", "kali", "alacritty", "wezterm",
    "wezterm-gui", "hyper", "tabby", "kitty", "putty", "mobaxterm", "conemu", "cmder",
    // code editors and IDEs
    "code", "code - insiders", "codium", "vscodium", "cursor", "windsurf", "zed", "devenv", "sublime_text", "fleet",
    "idea", "pycharm", "webstorm", "clion", "rider", "goland", "phpstorm", "rubymine", "datagrip", "rustrover",
    "dataspell", "aqua", "studio", "jetbrains_client"];

/// "C:\...\Chrome.EXE" / "idea64" / "Code" -> "chrome" / "idea" / "code".
fn norm_app(exe: &str) -> String {
    let base = exe.trim().rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    let base = base.strip_suffix(".exe").unwrap_or(&base).to_string();
    match base.strip_suffix("64") {
        Some(b) if !b.is_empty() => b.to_string(),
        _ => base,
    }
}

/// The tier of an app from its process or exe name (pure; unknown and empty names are full).
pub fn tier_of(exe: &str) -> Tier {
    let n = norm_app(exe);
    if READ_APPS.contains(&n.as_str()) {
        Tier::Read
    } else if CLICK_APPS.contains(&n.as_str()) {
        Tier::Click
    } else {
        Tier::Full
    }
}

/// Key combinations that only switch to another app (bringing an app forward is allowed at any tier).
fn is_app_switch(combo: &str) -> bool {
    let mut p: Vec<String> = combo.split('+').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    p.sort();
    let p: Vec<&str> = p.iter().map(String::as_str).collect();
    matches!(p.as_slice(), ["alt", "tab"] | ["alt", "shift", "tab"] | ["super" | "win" | "windows" | "meta"])
}

/// Which window an action's input goes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// the foreground window (keyboard input)
    Foreground,
    /// the window under these screenshot-pixel points, or under the cursor when empty (pointer input)
    Points(Vec<(f64, f64)>),
    /// the window under these points (or the cursor), checked only while the left button is held (a drag in progress)
    WhileDragging(Vec<(f64, f64)>),
}

/// The tiers that refuse this action, and where its input goes; None = allowed at every tier.
pub fn tier_rule(action: &str, a: &Map<String, Value>) -> Option<(Vec<Tier>, Target)> {
    let mods = a.get("text").and_then(Value::as_str).is_some_and(|t| !t.trim().is_empty());
    let here = |k: &str| Target::Points(coord(a, k).into_iter().collect());
    let both = vec![Tier::Read, Tier::Click];
    match action {
        "screenshot" | "zoom" | "cursor_position" | "wait" | "left_mouse_up" => None,
        "key" if is_app_switch(a.get("text").and_then(Value::as_str).unwrap_or("")) => None,
        "type" | "key" => Some((both, Target::Foreground)),
        "left_click" | "double_click" | "triple_click" | "scroll" =>
            Some((if mods { both } else { vec![Tier::Read] }, here("coordinate"))),
        "right_click" | "middle_click" | "left_mouse_down" => Some((both, here("coordinate"))),
        "left_click_drag" => Some((both, Target::Points(["start_coordinate", "coordinate"].iter().filter_map(|k| coord(a, k)).collect()))),
        "mouse_move" => Some((both, Target::WhileDragging(coord(a, "coordinate").into_iter().collect()))),
        _ => None,
    }
}

/// The refusal for an action in an app of this tier.
pub fn tier_refusal(app: &str, tier: Tier, action: &str) -> String {
    let what = action.replace('_', " ");
    match tier {
        Tier::Read => format!("[refused] {app} is a web browser, which has tier \"read\" for screen control: it can be seen in \
            screenshots, but {what} is not allowed there. Use the browser tool for web pages (or web_fetch for a page's \
            text); to work in another app, bring it forward first."),
        Tier::Click => format!("[refused] {app} is a terminal or code editor, which has tier \"click\" for screen control: \
            only screenshots, plain left clicks and scrolling are allowed there, so {what} is not. Run commands and edit \
            files with bash and the file tools instead; never work around this limit by other means."),
        Tier::Full => String::new(),
    }
}

/// The PowerShell guard that runs before the action body: prints `TIER:<process>` and does nothing when the app that
/// gets the input has a refused tier, else runs the body. Empty refused list = the body unchanged.
pub fn guarded(body: &str, refused: &[Tier], target: &Target) -> String {
    let deny: Vec<String> = READ_APPS.iter().filter(|_| refused.contains(&Tier::Read))
        .chain(CLICK_APPS.iter().filter(|_| refused.contains(&Tier::Click)))
        .map(|n| ps_str(n)).collect();
    if deny.is_empty() {
        return body.to_string();
    }
    let probe = |x: f64, y: f64| format!("[ArcDesk]::ProcAt([int][Math]::Round({x}/$s), [int][Math]::Round({y}/$s))");
    let procs: Vec<String> = match target {
        Target::Foreground => vec!["[ArcDesk]::FgProc()".into()],
        Target::Points(p) if p.is_empty() => vec!["[ArcDesk]::ProcAtCursor()".into()],
        Target::Points(p) => p.iter().map(|(x, y)| probe(*x, *y)).collect(),
        Target::WhileDragging(p) => {
            let at: Vec<String> = if p.is_empty() { vec!["[ArcDesk]::ProcAtCursor()".into()] } else { p.iter().map(|(x, y)| probe(*x, *y)).collect() };
            at.into_iter().map(|q| format!("$(if ([ArcDesk]::LeftDown()) {{ {q} }} else {{ '' }})")).collect()
        }
    };
    // the same normalisation as norm_app: lower case, no trailing "64"
    format!("$deny=@({}); $hit=''; foreach($ap in @({})) {{ $k=\"$ap\".ToLower(); if ($k.Length -gt 2 -and $k.EndsWith('64')) \
             {{ $k=$k.Substring(0, $k.Length-2) }}; if ($k -and ($deny -contains $k) -and -not $hit) {{ $hit=\"$ap\" }} }}; \
             if ($hit) {{ 'TIER:' + $hit }} else {{ {body} }}", deny.join(","), procs.join(", "))
}

/// The whole PowerShell script for one action.
pub fn full_script(body: &str) -> String {
    format!("$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Drawing; \
             Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'\n{CS}\n'@; [ArcDesk]::Init(); $s=[ArcDesk]::Scale(); {body}")
}

async fn run_ps(script: &str) -> Result<String, String> {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let enc = base64::engine::general_purpose::STANDARD.encode(utf16);
    let argv = vec!["powershell.exe".into(), "-NoProfile".into(), "-NonInteractive".into(), "-ExecutionPolicy".into(), "Bypass".into(),
                    "-EncodedCommand".into(), enc];
    let r = crate::sandbox::run_program(argv, None, PS_TIMEOUT).await?;
    if r.timed_out {
        return Err("the action did not finish in 30 s".into());
    }
    if r.exit_code != 0 {
        return Err(format!("PowerShell exit {}: {}", r.exit_code, r.stderr.chars().take(600).collect::<String>()));
    }
    Ok(r.stdout.trim().to_string())
}

const ACTIONS: [&str; 17] = ["screenshot", "zoom", "left_click", "right_click", "middle_click", "double_click", "triple_click",
    "left_click_drag", "mouse_move", "left_mouse_down", "left_mouse_up", "cursor_position", "scroll", "type", "key", "wait", "hold_key"];

fn run_computer<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        if !cfg!(windows) {
            return Ok("[error] computer use works only in the Windows desktop app.".into());
        }
        if !ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).computer_use {
            return Ok("[error] Computer use is off for this message; the user turns it on in the message box.".into());
        }
        let action = a.get("action").and_then(Value::as_str).unwrap_or("").to_string();
        if !ACTIONS.contains(&action.as_str()) || action == "hold_key" {
            return Ok(format!("[error] action must be one of: {}", ACTIONS[..16].join(", ")));
        }
        let title = action_title(&action, &a);
        // plan mode changes nothing (permission-modes.md:293): only looking is allowed
        if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode && !["screenshot", "zoom", "cursor_position", "wait"].contains(&action.as_str()) {
            return Ok(super::claude::PLAN_MODE_REFUSED.into());
        }
        if !ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).computer_ok {
            let Some(gate) = &ctx.approvals else { return Ok("[denied] no one can approve computer use in this chat".into()) };
            // force: asked in every permission mode; the user's answer holds for this chat
            let ok = gate.confirm(&ctx.session_id, "Allow Arcnave to control this computer?",
                &format!("The agent wants to see your screen and use the mouse and keyboard in this chat. First action: {title}.\n\
                          It never types passwords; you can stop it at any time with Stop."), true, None).await;
            if !ok {
                return Ok("[denied] The user did not allow computer use in this chat. Do not try again; continue without it.".into());
            }
            ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).computer_ok = true;
        }
        if let Some(ev) = &ctx.events {
            ev.emit(&ctx.session_id, "computer_action", crate::data!("action" => action.clone(), "title" => title.clone()));
        }
        if action == "wait" {
            let d = a.get("duration").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 30.0);
            tokio::time::sleep(Duration::from_secs_f64(d)).await;
            return Ok(format!("OK (waited {d} s)"));
        }
        let body = match action_script(&action, &a) {
            Ok(b) => b,
            Err(e) => return Ok(format!("[error] {e}")),
        };
        // per-app tiers: checked in the same call, right before the action, against the app that gets the input
        let body = match tier_rule(&action, &a) {
            Some((refused, target)) => guarded(&body, &refused, &target),
            None => body,
        };
        let out = match run_ps(&full_script(&body)).await {
            Ok(o) => o,
            Err(e) => return Ok(format!("[error] {title} failed: {e}")),
        };
        let last = out.lines().last().unwrap_or("").trim().to_string();
        if let Some(b64) = last.strip_prefix("IMG:") {
            let png = base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|e| e.to_string())?;
            let (w, h) = super::docs::image_size(&png);
            super::docs::attach_image(ctx, png, "image/png", &format!("{title} ({w}x{h}; coordinates are pixels of the full screenshot)"));
            return Ok(format!("{title}: the image is attached ({w}x{h} pixels)."));
        }
        if let Some(p) = last.strip_prefix("POS:") {
            return Ok(format!("Cursor at ({p}) in screenshot pixels."));
        }
        if let Some(app) = last.strip_prefix("TIER:") {
            return Ok(tier_refusal(app.trim(), tier_of(app), &action));
        }
        if last == "PASSWORD" {
            return Ok("[refused] The focused field is a password field. Never type passwords: ask the user to type it themselves, \
                       then continue.".into());
        }
        Ok(format!("OK: {title}"))
    })
}

// ------------------------------------------------------------------ R14 browser

// 2026-11-29 audit: the broker already answers workflows_list / workflow_get (apps/desktop/browser.cjs workflowAct; the
// workflows the user recorded, Claude in Chrome "Record a workflow", ha-12012173:85-91) but this list refused them
const BROWSER_ACTIONS: [&str; 18] = ["navigate", "back", "forward", "reload", "screenshot", "click", "type", "key", "scroll",
    "read_page", "find", "get_text", "tabs_list", "tab_new", "tab_select", "tab_close", "workflows_list", "workflow_get"];

/// The broker file: ARCNAVE_BROWSER_BROKER (the desktop app sets it, apps/desktop/local.cjs), else
/// <data_dir>/browser-broker.json (where the app's broker writes it, apps/desktop/main.cjs startBrowser).
pub fn broker_file(s: &crate::config::Settings) -> std::path::PathBuf {
    std::env::var_os("ARCNAVE_BROWSER_BROKER").filter(|v| !v.is_empty()).map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(&s.paths.data_dir).join("browser-broker.json"))
}

/// (port, token) from the broker file.
pub fn broker_of(s: &crate::config::Settings) -> Option<(u16, String)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(broker_file(s)).ok()?).ok()?;
    let port = v.get("port")?.as_u64().filter(|p| *p > 0 && *p < 65536)? as u16;
    let token = v.get("token")?.as_str().filter(|t| !t.is_empty())?.to_string();
    Some((port, token))
}

const NOT_OPEN: &str = "[error] The Arcnave browser is not open (the desktop app's browser broker is not running), so \
                        nothing was done. Ask the user to open the app's browser, or use web_fetch for a page's text.";

fn run_browser<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let Some(target) = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).browser_target.clone() else {
            return Ok("[error] The browser is off for this message.".into());
        };
        if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web != Some(true) {
            return Ok("[error] Web is off for this message, so the browser cannot load pages (the app stays offline). Ask the \
                       user to turn Web on.".into());
        }
        let action = a.get("action").and_then(Value::as_str).unwrap_or("").to_string();
        if !BROWSER_ACTIONS.contains(&action.as_str()) {
            return Ok(format!("[error] action must be one of: {}", BROWSER_ACTIONS.join(", ")));
        }
        // plan mode changes nothing (permission-modes.md:293): reading and looking only
        if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode
            && !["screenshot", "read_page", "find", "get_text", "tabs_list", "navigate", "back", "forward", "reload", "scroll", "workflows_list", "workflow_get"].contains(&action.as_str()) {
            return Ok(super::claude::PLAN_MODE_REFUSED.into());
        }
        let Some((port, token)) = broker_of(&ctx.settings) else { return Ok(NOT_OPEN.into()) };
        let mut body = a.clone();
        body.insert("target".into(), json!(target));
        if action == "workflow_get" { if let Some(w) = a.get("workflow").cloned() { body.insert("id".into(), w); } }
        // 2026-11-28: Claude's browser asks per site only in "Manually approve"; "Automatically approve" keeps working
        // without stopping (ha-12902446:5-21). Arcnave's Auto (bypass, no classifier) tells the broker to skip its site
        // prompt; protected steps (passwords, payments, downloads) stay with the model rules and the user.
        let auto = ctx.approvals.as_ref().is_some_and(|g| matches!(g.mode_for(&ctx.session_id), crate::approvals::Mode::BypassPermissions | crate::approvals::Mode::Auto));
        body.insert("auto".into(), json!(auto));
        let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(120)).build().map_err(|e| e.to_string())?;
        let resp = client.post(format!("http://127.0.0.1:{port}/browser")).bearer_auth(&token).json(&Value::Object(body)).send().await;
        let v: Value = match resp {
            Ok(r) => match r.json().await { Ok(v) => v, Err(e) => return Ok(format!("[error] the browser's answer was not JSON: {e}")) },
            Err(e) if e.is_connect() => return Ok(NOT_OPEN.into()),
            Err(e) => return Ok(format!("[error] the browser did not answer: {e}")),
        };
        if v.get("ok") == Some(&Value::Bool(false)) {
            return Ok(format!("[error] {}", v.get("error").and_then(Value::as_str).unwrap_or("the browser refused the action")));
        }
        let mut rest = v.as_object().cloned().unwrap_or_default();
        rest.remove("ok");
        if let Some(b64) = rest.remove("image_png_b64").and_then(|x| x.as_str().map(String::from)) {
            if let Ok(png) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) {
                super::docs::attach_image(ctx, png, "image/png", &format!("Browser screenshot ({target})"));
                rest.insert("screenshot".into(), json!("attached as an image"));
            }
        }
        let text = rest.remove("text").and_then(|t| t.as_str().map(String::from)).unwrap_or_default();
        let mut out = crate::llm::py_dumps(&Value::Object(rest));
        if !text.is_empty() {
            // page text is untrusted web content (gates::clean_untrusted, like web_fetch)
            out += &format!("\n{}", crate::gates::clean_untrusted(&text, "browser page", ctx.settings.gates.injection_scan_enabled));
        }
        Ok(out)
    })
}

fn on_windows(_: &crate::config::Settings) -> bool {
    cfg!(windows)
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool { name: "computer", description: "See and control this Windows computer's screen with the mouse and keyboard, for \
            work in desktop apps that no other tool can do. Start with action screenshot; coordinates are pixels of the \
            last full screenshot. Use zoom on a region to read small text. After an action, take a screenshot to check \
            what happened. Never type passwords or payment details: ask the user to do that. The first action asks the \
            user for permission. Each app has a limit, checked before every action: web browsers can only be seen \
            (use the browser tool for web pages); terminals and code editors allow only plain left clicks and scrolling \
            (use bash for commands); other apps allow everything.".into(),
            parameters: json!({"type": "object", "properties": {
                "action": {"type": "string", "enum": &ACTIONS[..16]},
                "coordinate": {"type": "array", "items": {"type": "number"}, "description": "[x, y] in screenshot pixels"},
                "start_coordinate": {"type": "array", "items": {"type": "number"}, "description": "left_click_drag: where the drag starts"},
                "region": {"type": "array", "items": {"type": "number"}, "description": "zoom: [x0, y0, x1, y1]"},
                "text": {"type": "string", "description": "type: the text; key: a key or combination such as \"Return\", \"ctrl+s\", \"alt+Tab\"; clicks and scroll: modifier keys held, e.g. \"shift\""},
                "repeat": {"type": "integer", "description": "key: 1-100"},
                "scroll_direction": {"type": "string", "enum": ["up", "down", "left", "right"]},
                "scroll_amount": {"type": "integer", "description": "scroll: wheel clicks"},
                "duration": {"type": "number", "description": "wait: seconds, at most 30"}},
                "required": ["action"]}),
            run: run_computer, read_only: false, schema_fn: None, available: Some(on_windows) },
        Tool { name: "browser", description: "Use the Arcnave app's browser (the built-in browser pane, or the user's Chrome \
            through the Arcnave extension) to open pages, read them and click, type or scroll like a person. Start with \
            navigate or read_page; read_page returns the page text and its interactive elements with ref ids for click \
            {ref}. screenshot returns an image. workflows_list lists the workflows the user recorded; workflow_get \n            {workflow} gives one's steps to follow. The user approves each new site. Never type passwords or payment details. \
            Works only with Web on.".into(),
            parameters: json!({"type": "object", "properties": {
                "action": {"type": "string", "enum": BROWSER_ACTIONS},
                "url": {"type": "string", "description": "navigate, tab_new"},
                "x": {"type": "number"}, "y": {"type": "number"},
                "ref": {"type": "string", "description": "click: an element ref from read_page or find"},
                "text": {"type": "string", "description": "type: the text"},
                "keys": {"type": "string", "description": "key: e.g. \"Enter\", \"Control+a\""},
                "direction": {"type": "string", "enum": ["up", "down", "left", "right"]},
                "amount": {"type": "integer"},
                "query": {"type": "string", "description": "find: what to look for on the page"},
                "id": {"type": "integer", "description": "tab_select, tab_close: the tab id"},
                "workflow": {"type": "string", "description": "workflow_get: the workflow id from workflows_list"}},
                "required": ["action"]}),
            run: run_browser, read_only: false, schema_fn: None, available: None },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn keys_titles_and_scripts() {
        assert_eq!(vk_of("Return"), Some(0x0D));
        assert_eq!(vk_of("ctrl"), Some(0x11));
        assert_eq!(vk_of("F5"), Some(0x74));
        assert_eq!(vk_of("a"), Some(0));
        assert_eq!(vk_of("nonsense"), None);
        let k = key_script("ctrl+s", 1).unwrap();
        assert!(k.contains("KeyDown(17)") && k.contains("[ArcDesk]::Vk([char]'s')"), "{k}");
        assert!(key_script("ctrl+bogus", 1).is_err());
        let c = action_script("left_click", &m(json!({"coordinate": [640, 360]}))).unwrap();
        assert!(c.contains("Round(640/$s)") && c.contains("Click('left', 1)"), "{c}");
        assert!(action_script("left_click", &m(json!({"coordinate": [-1, 3]}))).is_err());
        assert!(action_script("zoom", &m(json!({"region": [10, 10, 5, 50]}))).is_err());
        let t = action_script("type", &m(json!({"text": "it's \"x\"; rm -rf /"}))).unwrap();
        assert!(!t.contains("rm -rf") && t.contains("IsPassword"), "the text goes in base64, never as script: {t}");
        assert_eq!(action_title("type", &m(json!({"text": "hello"}))), "Type \"hello\"");
        assert_eq!(action_title("left_click", &m(json!({"coordinate": [1, 2]}))), "Click at (1, 2)");
        assert_eq!(action_title("key", &m(json!({"text": "ctrl+s"}))), "Press ctrl+s");
        let s = action_script("scroll", &m(json!({"scroll_direction": "down", "scroll_amount": 2, "text": "shift"}))).unwrap();
        assert!(s.contains("Wheel(-2, $false)") && s.contains("$m=@(16)"), "{s}");
    }

    #[test]
    fn app_tiers() {
        for b in ["chrome.exe", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", "msedge", "Firefox", "brave",
                  "opera", "Arc", "comet", "vivaldi"] {
            assert_eq!(tier_of(b), Tier::Read, "{b}");
        }
        for c in ["WindowsTerminal", "powershell.exe", "pwsh", "cmd", "mintty", "wsl", "ubuntu2404", "Code", "Code - Insiders",
                  "Cursor", "idea64.exe", "pycharm64", "rider64", "devenv", "OpenConsole", "conhost"] {
            assert_eq!(tier_of(c), Tier::Click, "{c}");
        }
        for f in ["notepad", "explorer.exe", "WINWORD", "Arcnave", "", "64", "calc"] {
            assert_eq!(tier_of(f), Tier::Full, "{f:?}");
        }
        // always allowed: looking, waiting, releasing the button, switching apps
        for act in ["screenshot", "zoom", "cursor_position", "wait", "left_mouse_up"] {
            assert_eq!(tier_rule(act, &Map::new()), None, "{act}");
        }
        assert_eq!(tier_rule("key", &m(json!({"text": "alt+Tab"}))), None);
        assert_eq!(tier_rule("key", &m(json!({"text": "Super"}))), None);
        let both = vec![Tier::Read, Tier::Click];
        assert_eq!(tier_rule("key", &m(json!({"text": "ctrl+v"}))), Some((both.clone(), Target::Foreground)));
        assert_eq!(tier_rule("type", &m(json!({"text": "ls"}))), Some((both.clone(), Target::Foreground)));
        // plain left clicks and scrolling: refused only in browsers, checked at the target point
        assert_eq!(tier_rule("left_click", &m(json!({"coordinate": [5, 6]}))), Some((vec![Tier::Read], Target::Points(vec![(5.0, 6.0)]))));
        assert_eq!(tier_rule("scroll", &Map::new()), Some((vec![Tier::Read], Target::Points(vec![]))));
        assert_eq!(tier_rule("double_click", &m(json!({"coordinate": [1, 1], "text": "shift"}))).unwrap().0, both, "modifier click");
        assert_eq!(tier_rule("right_click", &Map::new()).unwrap().0, both);
        assert_eq!(tier_rule("middle_click", &Map::new()).unwrap().0, both);
        assert_eq!(tier_rule("left_click_drag", &m(json!({"start_coordinate": [1, 2], "coordinate": [3, 4]}))),
                   Some((both.clone(), Target::Points(vec![(1.0, 2.0), (3.0, 4.0)]))));
        assert_eq!(tier_rule("mouse_move", &m(json!({"coordinate": [9, 9]}))), Some((both.clone(), Target::WhileDragging(vec![(9.0, 9.0)]))));
        // the guard: names of the refused tiers only, the probe for the target, the body untouched
        let g = guarded("[ArcDesk]::Text('x'); 'OK'", &both, &Target::Foreground);
        assert!(g.contains("[ArcDesk]::FgProc()") && g.contains("'chrome'") && g.contains("'pwsh'") && g.contains("'TIER:' + $hit")
                && g.ends_with("else { [ArcDesk]::Text('x'); 'OK' }"), "{g}");
        let g = guarded("'OK'", &[Tier::Read], &Target::Points(vec![(640.0, 360.0)]));
        assert!(g.contains("ProcAt([int][Math]::Round(640/$s), [int][Math]::Round(360/$s))") && g.contains("'msedge'") && !g.contains("'code'"), "{g}");
        assert!(guarded("'OK'", &[Tier::Read], &Target::Points(vec![])).contains("ProcAtCursor()"));
        assert!(guarded("'OK'", &both, &Target::WhileDragging(vec![])).contains("LeftDown()"));
        assert_eq!(guarded("'OK'", &[], &Target::Foreground), "'OK'");
        let r = tier_refusal("chrome", Tier::Read, "left_click");
        assert!(r.contains("\"read\"") && r.contains("browser tool") && r.contains("left click"), "{r}");
        let r = tier_refusal("WindowsTerminal", Tier::Click, "type");
        assert!(r.contains("\"click\"") && r.contains("bash") && r.contains("WindowsTerminal"), "{r}");
    }

    /// Runs PowerShell on this desktop: reads the foreground app and the app under the cursor, sends no input.
    /// `--ignored` to run.
    #[tokio::test]
    #[ignore]
    async fn tier_probe_read_only() {
        let out = run_ps(&full_script("'FG:' + [ArcDesk]::FgProc() + '|' + [ArcDesk]::ProcAtCursor() + '|' + [ArcDesk]::LeftDown()")).await.unwrap();
        let last = out.lines().last().unwrap().to_string();
        eprintln!("{last}");
        assert!(last.starts_with("FG:") && last.matches('|').count() == 2, "{last}");
        // a guarded no-op: either runs (full app in front) or names the refused app
        let fg = last.trim_start_matches("FG:").split('|').next().unwrap().to_string();
        let g = run_ps(&full_script(&guarded("'RAN'", &[Tier::Read, Tier::Click], &Target::Foreground))).await.unwrap();
        let g = g.lines().last().unwrap().to_string();
        if tier_of(&fg) == Tier::Full { assert_eq!(g, "RAN", "{fg}") } else { assert_eq!(g, format!("TIER:{fg}")) }
        // the refusing branch, live: the foreground app put on the deny list
        if !fg.is_empty() {
            let s = guarded("'RAN'", &[Tier::Read], &Target::Foreground).replace("'chrome'", &format!("'{}'", norm_app(&fg)));
            let g = run_ps(&full_script(&s)).await.unwrap();
            assert_eq!(g.lines().last().unwrap(), format!("TIER:{fg}"));
            let s = guarded("'RAN'", &[Tier::Read], &Target::Points(vec![])).replace("'chrome'", "'no-such-app'");
            assert_eq!(run_ps(&full_script(&s)).await.unwrap().lines().last().unwrap(), "RAN");
        }
    }

    /// Runs PowerShell on this desktop: cursor position and a screenshot only (no click, no key). `--ignored` to run.
    #[tokio::test]
    #[ignore]
    async fn computer_smoke_read_only() {
        let pos = run_ps(&full_script(&action_script("cursor_position", &Map::new()).unwrap())).await.unwrap();
        assert!(pos.lines().last().unwrap().starts_with("POS:"), "{pos}");
        let shot = run_ps(&full_script(&action_script("screenshot", &Map::new()).unwrap())).await.unwrap();
        let b64 = shot.lines().last().unwrap().strip_prefix("IMG:").unwrap().to_string();
        let png = base64::engine::general_purpose::STANDARD.decode(b64.trim()).unwrap();
        let (w, h) = crate::tools::docs::image_size(&png);
        assert!(w > 0 && w <= MAX_SHOT_W as u32 && h > 0, "{w}x{h}");
        let z = run_ps(&full_script(&action_script("zoom", &m(json!({"region": [0, 0, 200, 100]}))).unwrap())).await.unwrap();
        assert!(z.lines().last().unwrap().starts_with("IMG:"));
    }

    /// R14 against a fake broker: the bearer token and target go along, the screenshot comes back as an image.
    #[tokio::test]
    async fn browser_tool_talks_to_the_broker() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if std::env::var_os("ARCNAVE_BROWSER_BROKER").is_some() {
            return;
        }
        let d = std::env::temp_dir().join(format!("arc-broker2-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        std::fs::write(d.join("browser-broker.json"), json!({"port": port, "token": "tok123"}).to_string()).unwrap();
        let got = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let g2 = got.clone();
        tokio::spawn(async move {
            let (mut sock, _) = l.accept().await.unwrap();
            let mut buf = vec![0u8; 65536];
            let mut all = vec![];
            loop {
                let n = sock.read(&mut buf).await.unwrap();
                all.extend_from_slice(&buf[..n]);
                let t = String::from_utf8_lossy(&all).to_string();
                if let Some(i) = t.find("\r\n\r\n") {
                    let len: usize = t[..i].lines().find_map(|x| x.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                    if all.len() >= i + 4 + len { break; }
                }
                if n == 0 { break; }
            }
            *g2.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = String::from_utf8_lossy(&all).to_string();
            let png = {
                let mut c = std::io::Cursor::new(vec![]);
                image::RgbImage::new(4, 3).write_to(&mut c, image::ImageFormat::Png).unwrap();
                base64::engine::general_purpose::STANDARD.encode(c.into_inner())
            };
            let b = json!({"ok": true, "target": "pane", "url": "https://example.com/", "image_png_b64": png}).to_string();
            let r = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
            sock.write_all(r.as_bytes()).await.unwrap();
        });
        let mut s = crate::config::Settings::default();
        s.paths.data_dir = d.display().to_string();
        let s = std::sync::Arc::new(s);
        let sb = crate::sandbox::Sandbox::new(s.clone(), &d.display().to_string(), Some("unsafe"), Some(false));
        let ctx = ToolContext::new(s, sb, "br1");
        {
            let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            st.browser_target = Some("pane".into());
            st.web = Some(true);
        }
        let out = run_browser(&ctx, m(json!({"action": "screenshot"}))).await.unwrap();
        assert!(out.contains("attached as an image") && out.contains("example.com"), "{out}");
        let req = got.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        assert!(req.contains("Bearer tok123") && req.contains("\"target\":\"pane\"") && req.contains("\"action\":\"screenshot\""), "{req}");
        assert_eq!(ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).attach_images.len(), 1);
        // web off: nothing is sent
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web = Some(false);
        assert!(run_browser(&ctx, m(json!({"action": "navigate", "url": "https://x"}))).await.unwrap().contains("Web is off"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn browser_broker_file_and_missing_broker() {
        let d = std::env::temp_dir().join(format!("arc-broker-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut s = crate::config::Settings::default();
        s.paths.data_dir = d.display().to_string();
        if std::env::var_os("ARCNAVE_BROWSER_BROKER").is_none() {
            assert_eq!(broker_of(&s), None);
            std::fs::write(d.join("browser-broker.json"), r#"{"port": 47999, "token": "abc", "pid": 1}"#).unwrap();
            assert_eq!(broker_of(&s), Some((47999, "abc".into())));
            std::fs::write(d.join("browser-broker.json"), r#"{"port": 0, "token": "abc"}"#).unwrap();
            assert_eq!(broker_of(&s), None);
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
