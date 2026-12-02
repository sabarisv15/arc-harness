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

/// The whole PowerShell script for one action.
pub fn full_script(body: &str) -> String {
    format!("$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Drawing; \
             Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'\n{CS}\n'@; [ArcDesk]::Init(); $s=[ArcDesk]::Scale(); {body}")
}

#[allow(dead_code)]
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

/// Pure-Rust screenshot scaling & optional region zoom shared by Unix desktop backends (Linux X11 / macOS).
/// Returns `(png_bytes, out_w, out_h, orig_w, orig_h)` where full screenshots are capped at `MAX_SHOT_W`.
pub fn scale_shot_png(raw: &[u8], region_shot_px: Option<[f64; 4]>) -> Result<(Vec<u8>, u32, u32, u32, u32), String> {
    let im = image::load_from_memory(raw).map_err(|e| format!("failed to decode screenshot: {e}"))?;
    let (orig_w, orig_h) = (im.width().max(1), im.height().max(1));
    let scale = (MAX_SHOT_W as f64 / orig_w as f64).min(1.0);
    let view = if let Some([rx0, ry0, rx1, ry1]) = region_shot_px {
        if !(rx0.is_finite() && ry0.is_finite() && rx1.is_finite() && ry1.is_finite()) || rx0 < 0.0 || ry0 < 0.0 || rx1 <= rx0 || ry1 <= ry0 {
            return Err("zoom needs region: [x0, y0, x1, y1] with x1 > x0 and y1 > y0, in screenshot pixels".into());
        }
        let x0 = ((rx0 / scale).floor().max(0.0) as u32).min(orig_w.saturating_sub(1));
        let y0 = ((ry0 / scale).floor().max(0.0) as u32).min(orig_h.saturating_sub(1));
        let x1 = ((rx1 / scale).ceil() as u32).clamp(x0 + 1, orig_w);
        let y1 = ((ry1 / scale).ceil() as u32).clamp(y0 + 1, orig_h);
        let cropped = im.crop_imm(x0, y0, x1 - x0, y1 - y0);
        if cropped.width() > MAX_SHOT_W as u32 {
            let s = MAX_SHOT_W as f64 / cropped.width() as f64;
            let nh = ((cropped.height() as f64 * s).round() as u32).max(1);
            cropped.resize_exact(MAX_SHOT_W as u32, nh, image::imageops::FilterType::Lanczos3)
        } else {
            cropped
        }
    } else if orig_w > MAX_SHOT_W as u32 {
        let nh = ((orig_h as f64 * scale).round() as u32).max(1);
        im.resize_exact(MAX_SHOT_W as u32, nh, image::imageops::FilterType::Lanczos3)
    } else {
        im
    };
    let (out_w, out_h) = (view.width(), view.height());
    let mut buf = std::io::Cursor::new(vec![]);
    view.write_to(&mut buf, image::ImageFormat::Png).map_err(|e| format!("failed to encode PNG: {e}"))?;
    Ok((buf.into_inner(), out_w, out_h, orig_w, orig_h))
}

/// Normalize xdotool-style key combinations (e.g. "ctrl+s", "Return", "alt+Tab") for Linux `xdotool key`.
pub fn xdotool_key(combo: &str) -> Result<String, String> {
    let parts: Vec<&str> = combo.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return Err("key needs text, e.g. \"Return\" or \"ctrl+s\"".into());
    }
    let mut mapped = Vec::with_capacity(parts.len());
    for p in parts {
        let n = p.to_lowercase();
        let sym = match n.as_str() {
            "ctrl" | "control" | "control_l" | "control_r" => "ctrl".to_string(),
            "shift" | "shift_l" | "shift_r" => "shift".to_string(),
            "alt" | "alt_l" | "alt_r" | "option" => "alt".to_string(),
            "super" | "win" | "windows" | "cmd" | "command" | "meta" | "super_l" => "Super_L".to_string(),
            "return" | "enter" | "kp_enter" => "Return".to_string(),
            "tab" => "Tab".to_string(),
            "escape" | "esc" => "Escape".to_string(),
            "backspace" | "back_space" => "BackSpace".to_string(),
            "delete" | "del" => "Delete".to_string(),
            "insert" => "Insert".to_string(),
            "space" => "space".to_string(),
            "up" => "Up".to_string(),
            "down" => "Down".to_string(),
            "left" => "Left".to_string(),
            "right" => "Right".to_string(),
            "home" => "Home".to_string(),
            "end" => "End".to_string(),
            "pageup" | "page_up" | "prior" => "Prior".to_string(),
            "pagedown" | "page_down" | "next" => "Next".to_string(),
            "capslock" | "caps_lock" => "Caps_Lock".to_string(),
            "printscreen" | "print" => "Print".to_string(),
            "menu" | "apps" => "Menu".to_string(),
            _ => {
                if let Some(f) = n.strip_prefix('f').and_then(|x| x.parse::<u16>().ok()).filter(|k| (1..=24).contains(k)) {
                    format!("F{f}")
                } else if p.chars().count() == 1 && !p.chars().next().unwrap().is_control() {
                    p.to_string()
                } else {
                    return Err(format!("unknown key {p:?}"));
                }
            }
        };
        mapped.push(sym);
    }
    Ok(mapped.join("+"))
}

/// Returns true when the current OS has the native desktop backend available for the `computer` tool.
pub fn desktop_available(_: &crate::config::Settings) -> bool {
    if cfg!(windows) {
        return true;
    }
    if cfg!(target_os = "linux") {
        let has_display = std::env::var("DISPLAY").map(|d| !d.trim().is_empty()).unwrap_or(false);
        let has_xdotool = crate::sandbox::which("xdotool").is_some();
        let has_shot = crate::sandbox::which("scrot").is_some() || crate::sandbox::which("import").is_some();
        return has_display && has_xdotool && has_shot;
    }
    if cfg!(target_os = "macos") {
        return crate::sandbox::which("screencapture").is_some() && crate::sandbox::which("cliclick").is_some();
    }
    false
}

#[cfg(target_os = "linux")]
async fn run_cmd_ok(argv: Vec<String>) -> Result<String, String> {
    let r = crate::sandbox::run_program(argv, None, PS_TIMEOUT).await?;
    if r.timed_out {
        return Err("the action did not finish in 30 s".into());
    }
    if r.exit_code != 0 {
        return Err(format!("exit {}: {}", r.exit_code, r.stderr.chars().take(400).collect::<String>()));
    }
    Ok(r.stdout.trim().to_string())
}

#[cfg(target_os = "linux")]
async fn linux_screen_scale() -> Result<f64, String> {
    let out = run_cmd_ok(vec!["xdotool".into(), "getdisplaygeometry".into()]).await?;
    let w: f64 = out.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(MAX_SHOT_W as f64);
    Ok((MAX_SHOT_W as f64 / w.max(1.0)).min(1.0))
}

#[cfg(target_os = "linux")]
async fn run_computer_linux(ctx: &ToolContext, action: &str, title: &str, a: &Map<String, Value>) -> Result<String, String> {
    if action == "screenshot" || action == "zoom" {
        let region = if action == "zoom" {
            let r: Vec<f64> = a.get("region").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
            if r.len() != 4 || r[2] <= r[0] || r[3] <= r[1] || r.iter().any(|x| !x.is_finite() || *x < 0.0) {
                return Ok("[error] zoom needs region: [x0, y0, x1, y1] with x1 > x0 and y1 > y0, in screenshot pixels".into());
            }
            Some([r[0], r[1], r[2], r[3]])
        } else {
            None
        };
        let tmp = std::env::temp_dir().join(format!("arc-desk-{}.png", uuid::Uuid::new_v4().simple()));
        let tmp_s = tmp.to_string_lossy().into_owned();
        let cap = if crate::sandbox::which("scrot").is_some() {
            run_cmd_ok(vec!["scrot".into(), "-z".into(), tmp_s.clone()]).await
        } else {
            run_cmd_ok(vec!["import".into(), "-window".into(), "root".into(), tmp_s.clone()]).await
        };
        let raw = match cap.and_then(|_| std::fs::read(&tmp).map_err(|e| e.to_string())) {
            Ok(b) => { let _ = std::fs::remove_file(&tmp); b }
            Err(e) => { let _ = std::fs::remove_file(&tmp); return Ok(format!("[error] {title} failed: {e}")); }
        };
        let (png, w, h, _, _) = match scale_shot_png(&raw, region) {
            Ok(v) => v,
            Err(e) => return Ok(format!("[error] {e}")),
        };
        super::docs::attach_image(ctx, png, "image/png", &format!("{title} ({w}x{h}; coordinates are pixels of the full screenshot)"));
        return Ok(format!("{title}: the image is attached ({w}x{h} pixels)."));
    }
    let scale = match linux_screen_scale().await {
        Ok(s) => s,
        Err(e) => return Ok(format!("[error] {title} failed: {e}")),
    };
    let to_native = |k: &str| -> Result<(i64, i64), String> {
        let (x, y) = coord(a, k).ok_or_else(|| format!("{action} needs {k}: [x, y] in screenshot pixels"))?;
        if !(x.is_finite() && y.is_finite()) || x < 0.0 || y < 0.0 {
            return Err(format!("{k} must be two non-negative numbers"));
        }
        Ok(((x / scale).round() as i64, (y / scale).round() as i64))
    };
    let run = match action {
        "cursor_position" => {
            match run_cmd_ok(vec!["xdotool".into(), "getmouselocation".into(), "--shell".into()]).await {
                Ok(out) => {
                    let mut x = 0.0;
                    let mut y = 0.0;
                    for line in out.lines() {
                        if let Some(v) = line.strip_prefix("X=") { x = v.trim().parse().unwrap_or(0.0); }
                        if let Some(v) = line.strip_prefix("Y=") { y = v.trim().parse().unwrap_or(0.0); }
                    }
                    return Ok(format!("Cursor at ({},{}) in screenshot pixels.", (x * scale).round() as i64, (y * scale).round() as i64));
                }
                Err(e) => return Ok(format!("[error] {title} failed: {e}")),
            }
        }
        "mouse_move" => {
            let (nx, ny) = match to_native("coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
            run_cmd_ok(vec!["xdotool".into(), "mousemove".into(), "--sync".into(), nx.to_string(), ny.to_string()]).await
        }
        "left_click" | "right_click" | "middle_click" | "double_click" | "triple_click" => {
            if a.contains_key("coordinate") {
                let (nx, ny) = match to_native("coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
                if let Err(e) = run_cmd_ok(vec!["xdotool".into(), "mousemove".into(), "--sync".into(), nx.to_string(), ny.to_string()]).await {
                    return Ok(format!("[error] {title} failed: {e}"));
                }
            }
            let (btn, rep) = match action {
                "right_click" => ("3", "1"), "middle_click" => ("2", "1"),
                "double_click" => ("1", "2"), "triple_click" => ("1", "3"), _ => ("1", "1"),
            };
            run_cmd_ok(vec!["xdotool".into(), "click".into(), "--repeat".into(), rep.into(), "--delay".into(), "40".into(), btn.into()]).await
        }
        "left_click_drag" => {
            let (sx, sy) = match to_native("start_coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
            let (ex, ey) = match to_native("coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
            run_cmd_ok(vec![
                "xdotool".into(), "mousemove".into(), "--sync".into(), sx.to_string(), sy.to_string(),
                "mousedown".into(), "1".into(),
                "mousemove".into(), "--sync".into(), ex.to_string(), ey.to_string(),
                "mouseup".into(), "1".into(),
            ]).await
        }
        "left_mouse_down" => run_cmd_ok(vec!["xdotool".into(), "mousedown".into(), "1".into()]).await,
        "left_mouse_up" => run_cmd_ok(vec!["xdotool".into(), "mouseup".into(), "1".into()]).await,
        "scroll" => {
            if a.contains_key("coordinate") {
                let (nx, ny) = match to_native("coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
                if let Err(e) = run_cmd_ok(vec!["xdotool".into(), "mousemove".into(), "--sync".into(), nx.to_string(), ny.to_string()]).await {
                    return Ok(format!("[error] {title} failed: {e}"));
                }
            }
            let dir = a.get("scroll_direction").and_then(Value::as_str).unwrap_or("down");
            let n = a.get("scroll_amount").and_then(Value::as_i64).unwrap_or(3).clamp(1, 50);
            let btn = match dir {
                "up" => "4", "down" => "5", "left" => "6", "right" => "7",
                d => return Ok(format!("[error] scroll_direction must be up, down, left or right, not {d:?}")),
            };
            run_cmd_ok(vec!["xdotool".into(), "click".into(), "--repeat".into(), n.to_string(), btn.into()]).await
        }
        "type" => {
            let t = a.get("text").and_then(Value::as_str).unwrap_or("");
            if t.is_empty() { return Ok("[error] type needs text".into()); }
            if t.chars().count() > 5000 { return Ok("[error] type takes at most 5000 characters at a time".into()); }
            run_cmd_ok(vec!["xdotool".into(), "type".into(), "--clearmodifiers".into(), "--delay".into(), "12".into(), "--".into(), t.into()]).await
        }
        "key" => {
            let t = a.get("text").and_then(Value::as_str).unwrap_or("");
            let rep = a.get("repeat").and_then(Value::as_u64).unwrap_or(1).clamp(1, 100);
            let k = match xdotool_key(t) { Ok(k) => k, Err(e) => return Ok(format!("[error] {e}")) };
            let mut argv = vec!["xdotool".into(), "key".into(), "--clearmodifiers".into(), "--delay".into(), "30".into()];
            for _ in 0..rep { argv.push(k.clone()); }
            run_cmd_ok(argv).await
        }
        other => return Ok(format!("[error] unknown action {other:?}")),
    };
    match run {
        Ok(_) => Ok(format!("OK: {title}")),
        Err(e) => Ok(format!("[error] {title} failed: {e}")),
    }
}

#[cfg(target_os = "macos")]
async fn run_computer_macos(ctx: &ToolContext, action: &str, title: &str, a: &Map<String, Value>) -> Result<String, String> {
    let run_ok = |argv: Vec<String>| async move {
        let r = crate::sandbox::run_program(argv, None, PS_TIMEOUT).await?;
        if r.timed_out { return Err("the action did not finish in 30 s".into()); }
        if r.exit_code != 0 { return Err(format!("exit {}: {}", r.exit_code, r.stderr.chars().take(400).collect::<String>())); }
        Ok(r.stdout.trim().to_string())
    };
    let tmp = std::env::temp_dir().join(format!("arc-desk-{}.png", uuid::Uuid::new_v4().simple()));
    let tmp_s = tmp.to_string_lossy().into_owned();
    if action == "screenshot" || action == "zoom" {
        let region = if action == "zoom" {
            let r: Vec<f64> = a.get("region").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
            if r.len() != 4 || r[2] <= r[0] || r[3] <= r[1] || r.iter().any(|x| !x.is_finite() || *x < 0.0) {
                return Ok("[error] zoom needs region: [x0, y0, x1, y1] with x1 > x0 and y1 > y0, in screenshot pixels".into());
            }
            Some([r[0], r[1], r[2], r[3]])
        } else { None };
        let cap = run_ok(vec!["screencapture".into(), "-x".into(), tmp_s.clone()]).await;
        let raw = match cap.and_then(|_| std::fs::read(&tmp).map_err(|e| e.to_string())) {
            Ok(b) => { let _ = std::fs::remove_file(&tmp); b }
            Err(e) => { let _ = std::fs::remove_file(&tmp); return Ok(format!("[error] {title} failed: {e}")); }
        };
        let (png, w, h, _, _) = match scale_shot_png(&raw, region) {
            Ok(v) => v,
            Err(e) => return Ok(format!("[error] {e}")),
        };
        super::docs::attach_image(ctx, png, "image/png", &format!("{title} ({w}x{h}; coordinates are pixels of the full screenshot)"));
        return Ok(format!("{title}: the image is attached ({w}x{h} pixels)."));
    }
    // Determine display scale from screencapture size vs MAX_SHOT_W
    let scale = match run_ok(vec!["screencapture".into(), "-x".into(), tmp_s.clone()]).await
        .and_then(|_| std::fs::read(&tmp).map_err(|e| e.to_string()))
    {
        Ok(b) => {
            let _ = std::fs::remove_file(&tmp);
            let (ow, _) = super::docs::image_size(&b);
            (MAX_SHOT_W as f64 / ow.max(1) as f64).min(1.0)
        }
        Err(_) => { let _ = std::fs::remove_file(&tmp); 1.0 }
    };
    let pt = |k: &str| -> Result<(i64, i64), String> {
        let (x, y) = coord(a, k).ok_or_else(|| format!("{action} needs {k}: [x, y] in screenshot pixels"))?;
        if !(x.is_finite() && y.is_finite()) || x < 0.0 || y < 0.0 { return Err(format!("{k} must be two non-negative numbers")); }
        Ok(((x / scale).round() as i64, (y / scale).round() as i64))
    };
    let res = match action {
        "cursor_position" => match run_ok(vec!["cliclick".into(), "p:.".into()]).await {
            Ok(s) => return Ok(format!("Cursor at ({s}) in screen pixels.")),
            Err(e) => return Ok(format!("[error] {title} failed: {e}")),
        },
        "mouse_move" => {
            let (x, y) = match pt("coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
            run_ok(vec!["cliclick".into(), format!("m:{x},{y}")]).await
        }
        "left_click" | "right_click" | "double_click" | "triple_click" => {
            let op = match action { "right_click" => "rc", "double_click" => "dc", "triple_click" => "tc", _ => "c" };
            let target = if a.contains_key("coordinate") {
                let (x, y) = match pt("coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
                format!("{op}:{x},{y}")
            } else { format!("{op}:.") };
            run_ok(vec!["cliclick".into(), target]).await
        }
        "left_click_drag" => {
            let (sx, sy) = match pt("start_coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
            let (ex, ey) = match pt("coordinate") { Ok(p) => p, Err(e) => return Ok(format!("[error] {e}")) };
            run_ok(vec!["cliclick".into(), format!("dd:{sx},{sy}"), format!("du:{ex},{ey}")]).await
        }
        "type" => {
            let t = a.get("text").and_then(Value::as_str).unwrap_or("");
            if t.is_empty() { return Ok("[error] type needs text".into()); }
            if t.chars().count() > 5000 { return Ok("[error] type takes at most 5000 characters at a time".into()); }
            run_ok(vec!["cliclick".into(), format!("t:{t}")]).await
        }
        "key" => {
            let t = a.get("text").and_then(Value::as_str).unwrap_or("");
            let rep = a.get("repeat").and_then(Value::as_u64).unwrap_or(1).clamp(1, 100);
            let k = match xdotool_key(t) { Ok(k) => k, Err(e) => return Ok(format!("[error] {e}")) };
            let mut argv = vec!["cliclick".into()];
            for _ in 0..rep { argv.push(format!("kp:{}", k.to_lowercase())); }
            run_ok(argv).await
        }
        _ => return Ok(format!("[error] action {action:?} is not supported on macOS cliclick backend")),
    };
    match res {
        Ok(_) => Ok(format!("OK: {title}")),
        Err(e) => Ok(format!("[error] {title} failed: {e}")),
    }
}

fn run_computer<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        if !desktop_available(&ctx.settings) {
            return Ok("[error] computer use requires Windows, Linux X11 (DISPLAY + xdotool + scrot/import), or macOS (screencapture + cliclick).".into());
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
        #[cfg(target_os = "linux")]
        {
            return run_computer_linux(ctx, &action, &title, &a).await;
        }
        #[cfg(target_os = "macos")]
        {
            return run_computer_macos(ctx, &action, &title, &a).await;
        }
        #[cfg(windows)]
        {
            let body = match action_script(&action, &a) {
                Ok(b) => b,
                Err(e) => return Ok(format!("[error] {e}")),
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
            if last == "PASSWORD" {
                return Ok("[refused] The focused field is a password field. Never type passwords: ask the user to type it themselves, \
                           then continue.".into());
            }
            return Ok(format!("OK: {title}"));
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            Ok("[error] computer use is not supported on this platform.".into())
        }
    })
}

// ------------------------------------------------------------------ R14 browser

const BROWSER_ACTIONS: [&str; 16] = ["navigate", "back", "forward", "reload", "screenshot", "click", "type", "key", "scroll",
    "read_page", "find", "get_text", "tabs_list", "tab_new", "tab_select", "tab_close"];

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

/// Validate a URL requested by `browser(action="navigate" | "tab_new")` before forwarding to the broker:
/// - Only http/https (or about:blank) schemes are allowed.
/// - Cloud metadata and link-local hosts (169.254.0.0/16, fe80::/10, fd00:ec2::254, metadata.google.internal) are always blocked.
/// - Loopback and private/internal addresses (localhost, 127.x, ::1, RFC1918, etc.) are allowed only when explicitly
///   named by the user in this conversation (matching `web_fetch`'s user_named model, preventing prompt-injected SSRF).
pub fn check_browser_url(raw_url: &str, user_texts: Option<&[String]>) -> Result<(), String> {
    let s = raw_url.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("about:blank") {
        return Ok(());
    }
    let has_scheme = s.split_once(':').is_some_and(|(sch, rest)| {
        !sch.is_empty()
            && sch.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            && !(rest.chars().next().is_some_and(|c| c.is_ascii_digit()) && !rest.starts_with("//"))
    });
    let norm = if has_scheme { s.to_string() } else { format!("https://{s}") };
    let sp = crate::pyurl::urlsplit(&norm);
    let scheme = sp.scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(format!("[not allowed] browser: only http and https URLs are allowed (got scheme '{scheme}')."));
    }
    let host = sp.hostname().unwrap_or_default().trim_matches(|c| c == '[' || c == ']').trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return Err("[error] browser: URL is missing a hostname.".into());
    }
    let lk = crate::netguard::local_kind(&host);
    let is_metadata = matches!(host.as_str(), "metadata.google.internal" | "metadata.goog" | "169.254.169.254" | "fd00:ec2::254")
        || lk.contains("cloud metadata")
        || lk.contains("link-local");
    if is_metadata {
        return Err(format!("[not allowed] browser: {host} is a link-local or cloud metadata address and is blocked."));
    }
    let is_local_or_private = matches!(host.as_str(), "localhost" | "ip6-localhost" | "ip6-loopback")
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || crate::netguard::private_or_local(&host);
    if is_local_or_private {
        let user_ok = user_texts.is_some_and(|texts| super::web::user_named(texts, &host));
        if !user_ok {
            return Err(format!(
                "[not allowed] browser: {host} is a local or private address and was not requested by the user. \
                 Ask the user to explicitly provide the local URL if they want you to open it."
            ));
        }
    }
    Ok(())
}

fn run_browser<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let (target_opt, web_on, plan_mode, user_texts) = {
            let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (st.browser_target.clone(), st.web, st.plan_mode, st.user_texts.clone())
        };
        let Some(target) = target_opt else {
            return Ok("[error] The browser is off for this message.".into());
        };
        if web_on != Some(true) {
            return Ok("[error] Web is off for this message, so the browser cannot load pages (the app stays offline). Ask the \
                       user to turn Web on.".into());
        }
        let action = a.get("action").and_then(Value::as_str).unwrap_or("").to_string();
        if !BROWSER_ACTIONS.contains(&action.as_str()) {
            return Ok(format!("[error] action must be one of: {}", BROWSER_ACTIONS.join(", ")));
        }
        // plan mode changes nothing (permission-modes.md:293): reading and looking only
        if plan_mode
            && !["screenshot", "read_page", "find", "get_text", "tabs_list", "navigate", "back", "forward", "reload", "scroll"].contains(&action.as_str()) {
            return Ok(super::claude::PLAN_MODE_REFUSED.into());
        }
        if matches!(action.as_str(), "navigate" | "tab_new") {
            if let Some(u) = a.get("url").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                if let Err(msg) = check_browser_url(u, user_texts.as_deref()) {
                    return Ok(msg);
                }
            }
        }
        let Some((port, token)) = broker_of(&ctx.settings) else { return Ok(NOT_OPEN.into()) };
        let mut body = a.clone();
        body.insert("target".into(), json!(target));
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

pub fn tools() -> Vec<Tool> {
    vec![
        Tool { name: "computer", description: "See and control this computer's screen with the mouse and keyboard, for \
            work in desktop apps that no other tool can do. Start with action screenshot; coordinates are pixels of the \
            last full screenshot. Use zoom on a region to read small text. After an action, take a screenshot to check \
            what happened. Never type passwords or payment details: ask the user to do that. The first action asks the \
            user for permission.".into(),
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
            run: run_computer, read_only: false, schema_fn: None, available: Some(desktop_available) },
        Tool { name: "browser", description: "Use the Arcnave app's browser (the built-in browser pane, or the user's Chrome \
            through the Arcnave extension) to open pages, read them and click, type or scroll like a person. Start with \
            navigate or read_page; read_page returns the page text and its interactive elements with ref ids for click \
            {ref}. screenshot returns an image. The user approves each new site. Never type passwords or payment details. \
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
                "id": {"type": "integer", "description": "tab_select, tab_close: the tab id"}},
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
    fn unix_keys_and_screenshot_scaling() {
        assert_eq!(xdotool_key("Return").unwrap(), "Return");
        assert_eq!(xdotool_key("ctrl+s").unwrap(), "ctrl+s");
        assert_eq!(xdotool_key("alt+Tab").unwrap(), "alt+Tab");
        assert_eq!(xdotool_key("super+F4").unwrap(), "Super_L+F4");
        assert!(xdotool_key("").is_err());
        assert!(xdotool_key("ctrl+boguskey").is_err());

        // 2560x1440 screenshot downscales to 1280x720, and zoom maps screenshot coords back to native pixels.
        let mut raw = std::io::Cursor::new(vec![]);
        image::RgbImage::new(2560, 1440).write_to(&mut raw, image::ImageFormat::Png).unwrap();
        let raw = raw.into_inner();
        let (png, w, h, ow, oh) = scale_shot_png(&raw, None).unwrap();
        assert_eq!((w, h, ow, oh), (1280, 720, 2560, 1440));
        assert_eq!(crate::tools::docs::image_size(&png), (1280, 720));

        let (_zpng, zw, zh, _, _) = scale_shot_png(&raw, Some([100.0, 50.0, 300.0, 200.0])).unwrap();
        // 200x150 in screenshot coords = 400x300 in native 2560x1440 pixels
        assert_eq!((zw, zh), (400, 300));
        assert!(scale_shot_png(&raw, Some([300.0, 50.0, 100.0, 200.0])).is_err());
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
