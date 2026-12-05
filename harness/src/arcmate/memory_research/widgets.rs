//! Item 37: inline visual widgets from data (bar, line, pie, table, kpi) rendered to self-contained SVG/HTML
//! (no scripts, no external assets), with data validation, an accessible data table, cited sources in the footer,
//! and a sanitizer for model-written widget HTML (scripts, event handlers, external loads removed).
//! The runtime shows the file inline through the core artifact + `widget` post.

use serde_json::{json, Value};

pub const PALETTE: [&str; 8] = ["#2563eb", "#dc2626", "#16a34a", "#d97706", "#7c3aed", "#0891b2", "#db2777", "#4b5563"];
const W: f64 = 640.0;
const H: f64 = 360.0;
const PAD_L: f64 = 56.0;
const PAD_R: f64 = 16.0;
const PAD_T: f64 = 40.0;
const PAD_B: f64 = 56.0;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub kind: String,
    pub title: String,
    pub labels: Vec<String>,
    pub series: Vec<(String, Vec<f64>)>,
    pub x_label: String,
    pub y_label: String,
    pub sources: Vec<(String, String)>,
    pub unit: String,
}

pub fn parse(v: &Value) -> Result<Spec, String> {
    let kind = v["type"].as_str().unwrap_or("bar").to_string();
    if !["bar", "line", "pie", "table", "kpi"].contains(&kind.as_str()) {
        return Err(format!("type must be bar|line|pie|table|kpi, got {kind}"));
    }
    let labels: Vec<String> = v["labels"].as_array().map(|a| a.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect()).unwrap_or_default();
    let mut series = vec![];
    for (k, s) in v["series"].as_array().into_iter().flatten().enumerate() {
        let name = s["name"].as_str().map(String::from).unwrap_or_else(|| format!("series {}", k + 1));
        let mut vals = vec![];
        for (j, x) in s["values"].as_array().into_iter().flatten().enumerate() {
            let f = x.as_f64().or_else(|| x.as_str().and_then(|t| t.replace([',', '%', '$'], "").trim().parse().ok()))
                .ok_or_else(|| format!("series '{name}' value {} is not a number: {x}", j + 1))?;
            if !f.is_finite() {
                return Err(format!("series '{name}' value {} is not finite", j + 1));
            }
            vals.push(f);
        }
        if kind != "kpi" && vals.len() != labels.len() {
            return Err(format!("series '{name}' has {} values for {} labels", vals.len(), labels.len()));
        }
        series.push((name, vals));
    }
    if series.is_empty() {
        return Err("give at least one series {name, values}".into());
    }
    if labels.len() > 60 && kind != "table" {
        return Err("more than 60 points: aggregate first or use type=table".into());
    }
    if kind == "pie" && series[0].1.iter().any(|x| *x < 0.0) {
        return Err("pie values must be non-negative".into());
    }
    let sources = v["sources"].as_array().into_iter().flatten().filter_map(|s| {
        let u = s["url"].as_str()?.to_string();
        u.starts_with("http").then(|| (s["title"].as_str().unwrap_or(&u).to_string(), u))
    }).collect();
    Ok(Spec { kind, title: v["title"].as_str().unwrap_or("").into(), labels, series, x_label: v["x_label"].as_str().unwrap_or("").into(),
              y_label: v["y_label"].as_str().unwrap_or("").into(), sources, unit: v["unit"].as_str().unwrap_or("").into() })
}

fn nice_max(m: f64) -> f64 {
    if m <= 0.0 {
        return 1.0;
    }
    let p = 10f64.powf(m.log10().floor());
    for k in [1.0, 2.0, 2.5, 5.0, 10.0] {
        if k * p >= m {
            return k * p;
        }
    }
    10.0 * p
}

fn fmt(x: f64) -> String {
    if x.abs() >= 1e9 { format!("{:.1}B", x / 1e9) } else if x.abs() >= 1e6 { format!("{:.1}M", x / 1e6) }
    else if x.abs() >= 1e4 { format!("{:.1}k", x / 1e3) } else if x.fract() == 0.0 { format!("{x:.0}") } else { format!("{x:.2}") }
}

fn axes(s: &Spec, lo: f64, hi: f64) -> String {
    let mut o = String::new();
    let ph = H - PAD_T - PAD_B;
    for k in 0..=4 {
        let v = lo + (hi - lo) * k as f64 / 4.0;
        let y = H - PAD_B - ph * k as f64 / 4.0;
        o += &format!("<line x1=\"{PAD_L}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" stroke=\"#e5e7eb\"/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11\" text-anchor=\"end\" fill=\"#374151\">{}</text>",
                      W - PAD_R, PAD_L - 6.0, y + 4.0, esc(&fmt(v)));
    }
    if !s.y_label.is_empty() {
        o += &format!("<text x=\"14\" y=\"{:.1}\" font-size=\"11\" fill=\"#374151\" transform=\"rotate(-90 14 {:.1})\" text-anchor=\"middle\">{}</text>", H / 2.0, H / 2.0, esc(&s.y_label));
    }
    if !s.x_label.is_empty() {
        o += &format!("<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11\" fill=\"#374151\" text-anchor=\"middle\">{}</text>", W / 2.0, H - 8.0, esc(&s.x_label));
    }
    o
}

fn xlabels(s: &Spec, xs: &[f64]) -> String {
    let step = (s.labels.len() as f64 / 12.0).ceil().max(1.0) as usize;
    s.labels.iter().zip(xs).enumerate().filter(|(k, _)| k % step == 0).map(|(_, (l, x))| {
        format!("<text x=\"{x:.1}\" y=\"{:.1}\" font-size=\"11\" fill=\"#374151\" text-anchor=\"middle\">{}</text>", H - PAD_B + 16.0, esc(&super::clip(l, 14)))
    }).collect()
}

fn legend(s: &Spec) -> String {
    if s.series.len() < 2 && s.kind != "pie" {
        return String::new();
    }
    let names: Vec<String> = if s.kind == "pie" { s.labels.clone() } else { s.series.iter().map(|x| x.0.clone()).collect() };
    names.iter().enumerate().take(8).map(|(k, n)| {
        let x = PAD_L + k as f64 * 140.0 % (W - PAD_L - 120.0);
        let y = 14.0 + (k as f64 * 140.0 / (W - PAD_L - 120.0)).floor() * 14.0 + 12.0;
        format!("<rect x=\"{x:.1}\" y=\"{:.1}\" width=\"10\" height=\"10\" fill=\"{}\"/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11\" fill=\"#111827\">{}</text>",
                y - 9.0, PALETTE[k % 8], x + 14.0, y, esc(&super::clip(n, 18)))
    }).collect()
}

pub fn svg(s: &Spec) -> String {
    let mut body = String::new();
    let pw = W - PAD_L - PAD_R;
    let ph = H - PAD_T - PAD_B;
    match s.kind.as_str() {
        "bar" | "line" => {
            let all: Vec<f64> = s.series.iter().flat_map(|x| x.1.iter().cloned()).collect();
            let lo = all.iter().cloned().fold(0.0, f64::min).min(0.0);
            let hi = nice_max(all.iter().cloned().fold(0.0, f64::max));
            let lo = if lo < 0.0 { -nice_max(-lo) } else { 0.0 };
            let y = |v: f64| H - PAD_B - (v - lo) / (hi - lo) * ph;
            body += &axes(s, lo, hi);
            let n = s.labels.len().max(1) as f64;
            let slot = pw / n;
            let xs: Vec<f64> = (0..s.labels.len()).map(|k| PAD_L + slot * (k as f64 + 0.5)).collect();
            if s.kind == "bar" {
                let bw = (slot * 0.8 / s.series.len() as f64).max(1.0);
                for (j, (name, vals)) in s.series.iter().enumerate() {
                    for (k, v) in vals.iter().enumerate() {
                        let x0 = xs[k] - slot * 0.4 + bw * j as f64;
                        let (ya, yb) = (y(*v).min(y(0.0)), y(*v).max(y(0.0)));
                        body += &format!("<rect x=\"{x0:.1}\" y=\"{ya:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{}\"><title>{}: {} {}</title></rect>",
                                         bw - 1.0, (yb - ya).max(0.5), PALETTE[j % 8], esc(name), esc(&s.labels[k]), esc(&fmt(*v)));
                    }
                }
            } else {
                for (j, (name, vals)) in s.series.iter().enumerate() {
                    let pts: Vec<String> = vals.iter().enumerate().map(|(k, v)| format!("{:.1},{:.1}", xs[k], y(*v))).collect();
                    body += &format!("<polyline fill=\"none\" stroke=\"{}\" stroke-width=\"2\" points=\"{}\"><title>{}</title></polyline>", PALETTE[j % 8], pts.join(" "), esc(name));
                    for (k, v) in vals.iter().enumerate() {
                        body += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"{}\"><title>{}: {}</title></circle>", xs[k], y(*v), PALETTE[j % 8], esc(&s.labels[k]), esc(&fmt(*v)));
                    }
                }
            }
            body += &xlabels(s, &xs);
            body += &format!("<line x1=\"{PAD_L}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#9ca3af\"/>", y(0.0), W - PAD_R, y(0.0));
        }
        "pie" => {
            let vals = &s.series[0].1;
            let tot: f64 = vals.iter().sum::<f64>().max(1e-9);
            let (cx, cy, r) = (W / 2.0, PAD_T + ph / 2.0 + 8.0, ph / 2.0);
            let mut a0 = -std::f64::consts::FRAC_PI_2;
            for (k, v) in vals.iter().enumerate() {
                let a1 = a0 + v / tot * std::f64::consts::TAU;
                let large = if a1 - a0 > std::f64::consts::PI { 1 } else { 0 };
                let (x0, y0, x1, y1) = (cx + r * a0.cos(), cy + r * a0.sin(), cx + r * a1.cos(), cy + r * a1.sin());
                let d = if (v / tot) >= 0.9999 { format!("M {cx} {} A {r} {r} 0 1 1 {cx} {} A {r} {r} 0 1 1 {cx} {} Z", cy - r, cy + r, cy - r) }
                        else { format!("M {cx:.1} {cy:.1} L {x0:.1} {y0:.1} A {r:.1} {r:.1} 0 {large} 1 {x1:.1} {y1:.1} Z") };
                body += &format!("<path d=\"{d}\" fill=\"{}\" stroke=\"#fff\"><title>{}: {} ({:.1}%)</title></path>", PALETTE[k % 8], esc(&s.labels[k]), esc(&fmt(*v)), v / tot * 100.0);
                a0 = a1;
            }
        }
        _ => {}
    }
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {W} {H}\" width=\"100%\" role=\"img\" aria-label=\"{}\" font-family=\"system-ui,sans-serif\">\
             <rect width=\"{W}\" height=\"{H}\" fill=\"#ffffff\"/>{}{body}</svg>", esc(&s.title), legend(s))
}

fn table(s: &Spec) -> String {
    let mut t = String::from("<table><thead><tr><th></th>");
    for (n, _) in &s.series {
        t += &format!("<th>{}</th>", esc(n));
    }
    t += "</tr></thead><tbody>";
    let rows = if s.kind == "kpi" { s.series.iter().map(|x| x.1.len()).max().unwrap_or(0) } else { s.labels.len() };
    for k in 0..rows {
        t += &format!("<tr><th>{}</th>", esc(s.labels.get(k).map(String::as_str).unwrap_or("")));
        for (_, v) in &s.series {
            t += &format!("<td>{}{}</td>", v.get(k).map(|x| fmt(*x)).unwrap_or_default(), esc(&s.unit));
        }
        t += "</tr>";
    }
    t + "</tbody></table>"
}

/// Full self-contained HTML widget.
pub fn html(s: &Spec) -> String {
    let visual = match s.kind.as_str() {
        "table" => String::new(),
        "kpi" => s.series.iter().map(|(n, v)| {
            let cur = v.last().cloned().unwrap_or(0.0);
            let delta = if v.len() >= 2 && v[v.len() - 2] != 0.0 { format!("<div class=\"d\">{:+.1}% vs previous</div>", (cur / v[v.len() - 2] - 1.0) * 100.0) } else { String::new() };
            format!("<div class=\"kpi\"><div class=\"n\">{}</div><div class=\"v\">{}{}</div>{delta}</div>", esc(n), esc(&fmt(cur)), esc(&s.unit))
        }).collect(),
        _ => svg(s),
    };
    let details = if s.kind == "table" { table(s) } else { format!("<details><summary>Data</summary>{}</details>", table(s)) };
    let src = if s.sources.is_empty() { String::new() } else {
        format!("<footer>Sources: {}</footer>", s.sources.iter().map(|(t, u)| format!("<a href=\"{}\" rel=\"noopener\" target=\"_blank\">{}</a>", esc(u), esc(t))).collect::<Vec<_>>().join(" · "))
    };
    format!("<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{t}</title><style>\
             body{{font-family:system-ui,sans-serif;color:#111827;background:#fff;margin:12px}}h3{{margin:0 0 8px;font-size:16px}}\
             table{{border-collapse:collapse;font-size:12px;margin-top:8px}}td,th{{border:1px solid #e5e7eb;padding:3px 8px;text-align:right}}\
             th:first-child{{text-align:left}}.kpi{{display:inline-block;margin:6px 18px 6px 0}}.kpi .n{{font-size:12px;color:#4b5563}}\
             .kpi .v{{font-size:28px;font-weight:600}}.kpi .d{{font-size:12px;color:#374151}}footer{{margin-top:8px;font-size:11px;color:#374151}}a{{color:#1d4ed8}}\
             </style></head><body><h3>{t}</h3>{visual}{details}{src}</body></html>", t = esc(&s.title))
}

/// Strip active content from model-written widget HTML/SVG.
pub fn sanitize(h: &str) -> (String, Vec<String>) {
    let mut notes = vec![];
    let mut out = h.to_string();
    let rules: [(&str, &str); 5] = [
        (r"(?is)<script\b.*?</script\s*>", "script blocks"),
        (r#"(?i)\son[a-z]+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#, "inline event handlers"),
        (r#"(?i)(href|src|xlink:href)\s*=\s*("|')\s*javascript:[^"']*("|')"#, "javascript: URLs"),
        (r"(?is)<(iframe|object|embed)\b.*?(</(iframe|object|embed)\s*>|/>)", "embedded frames/objects"),
        (r#"(?i)<link\b[^>]*>|@import[^;]*;"#, "external stylesheets"),
    ];
    for (re, what) in rules {
        let r = regex::Regex::new(re).unwrap();
        if r.is_match(&out) {
            notes.push(format!("removed {what}"));
            out = r.replace_all(&out, "").to_string();
        }
    }
    let ext = regex::Regex::new(r#"(?i)\ssrc\s*=\s*("|')https?://[^"']*("|')"#).unwrap();
    if ext.is_match(&out) {
        notes.push("removed external src loads".into());
        out = ext.replace_all(&out, "").to_string();
    }
    (out, notes)
}

pub fn summary(s: &Spec) -> Value {
    json!({"type": s.kind, "title": s.title, "points": s.labels.len(), "series": s.series.iter().map(|x| &x.0).collect::<Vec<_>>(), "sources": s.sources.len()})
}
