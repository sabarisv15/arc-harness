//! Port of harness/parsers.py: pluggable page parsers for ingest. ingest.parser_backend "off" keeps the pdftotext +
//! vision route. qwen_self (the harness model with ParseBench's layout prompt) is ported; nemotron and paddleocr_vl are
//! clients of Python packages (nemotron_parse, paddleocr) and report that they need the Python harness, so every page
//! falls back to the default route, as in Python when a page cannot be parsed.

use crate::config::IngestConfig;
use crate::llm::{LlmClient, RequestOpts, StreamEvent};
use crate::pytext::py;
use crate::repetition::RepetitionDetector;
use serde_json::{json, Value};

#[derive(Debug, Clone, Default)]
pub struct PageParse {
    pub markdown: String,
    /// {"cls", "bbox": [x0, y0, x1, y1] in 0..1, "text"}
    pub blocks: Vec<Value>,
    pub backend: String,
    pub raw: String,
}

pub fn layout_prompt(cfg: &IngestConfig) -> String {
    let mut p = if cfg.parser_prompt_c2 { py("parsers.QWEN_LAYOUT_PROMPT_C2") } else { py("parsers.QWEN_LAYOUT_PROMPT") }.to_string();
    if cfg.parser_format_lines {
        p += py("parsers.QWEN_FORMAT_LINES");
    }
    p
}

fn num(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| "ValueError: bad number".into()),
        Value::String(s) => s.trim().parse().map_err(|_| format!("ValueError: could not convert string to float: {}", crate::pystr::repr(s))),
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        other => Err(format!("TypeError: float() argument must be a string or a real number, not {other}")),
    }
}

/// Qwen layout JSON array -> PageParse (markdown = element texts in order; bbox 0-1000 -> 0..1).
pub fn layout_json_to_parse(text: &str, name: &str) -> Result<PageParse, String> {
    let t = regex::Regex::new(r"^```(?:json)?\s*|\s*```\s*$").unwrap().replace_all(crate::pystr::strip(text), "").into_owned();
    let items: Vec<Value> = match (t.find('['), t.rfind(']')) {
        (Some(i), Some(j)) if j > i => match serde_json::from_str::<Value>(&t[i..=j]) {
            Ok(Value::Array(a)) => a,
            Ok(_) => vec![],
            Err(e) => return Err(format!("JSONDecodeError: {e}")),
        },
        _ => vec![],
    };
    let (mut blocks, mut parts) = (vec![], vec![]);
    for it in items.iter().filter_map(Value::as_object) {
        let falsy = |v: Option<&Value>| crate::llm::is_falsy(v);
        let bb = [it.get("bbox"), it.get("bbox_2d")].into_iter().find(|v| !falsy(*v)).flatten().cloned().unwrap_or(json!([0, 0, 0, 0]));
        let cls = [it.get("category"), it.get("label")].into_iter().find(|v| !falsy(*v)).flatten()
            .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).unwrap_or_else(|| "Text".into());
        let txt = match it.get("text") { Some(Value::String(s)) => s.clone(), None | Some(Value::Null) => String::new(),
                                         Some(v) if falsy(Some(v)) => String::new(), Some(v) => crate::llm::py_dumps(v) };
        let bbox: Vec<f64> = bb.as_array().map(|a| a.iter().take(4).map(num).collect::<Result<Vec<_>, _>>()).unwrap_or(Ok(vec![]))?
            .into_iter().map(|v| v / 1000.0).collect();
        blocks.push(json!({"cls": cls, "bbox": bbox, "text": txt}));
        if !txt.is_empty() {
            parts.push(match cls.as_str() { "Title" => format!("# {txt}"), "Section-header" => format!("## {txt}"), _ => txt.clone() });
        }
    }
    if blocks.is_empty() {
        return Err("ValueError: no layout elements in model output".into());
    }
    Ok(PageParse { markdown: parts.join("\n\n"), blocks, backend: name.into(), raw: text.into() })
}

/// PaddleOCRVL result (.json, .markdown) -> PageParse; pixel boxes normalised by the page size.
pub fn paddle_result_to_parse(res_json: &Value, res_md: &Value, name: &str) -> PageParse {
    let r = res_json.get("res").unwrap_or(res_json);
    let f = |k: &str| r.get(k).and_then(Value::as_f64).filter(|x| *x != 0.0);
    let (w, h) = (f("width"), f("height"));
    let list = r.get("parsing_res_list").and_then(Value::as_array).cloned().unwrap_or_default();
    let blocks = list.iter().map(|b| {
        let mut bb: Vec<f64> = b.get("block_bbox").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default();
        bb.extend([0.0; 4]);
        let bbox = match (w, h) { (Some(w), Some(h)) => vec![bb[0] / w, bb[1] / h, bb[2] / w, bb[3] / h], _ => bb[..4].to_vec() };
        json!({"cls": b.get("block_label").cloned().unwrap_or(json!("")), "bbox": bbox,
               "text": b.get("block_content").filter(|v| !crate::llm::is_falsy(Some(v))).cloned().unwrap_or(json!(""))})
    }).collect();
    let md = match res_md {
        Value::Object(o) => o.get("markdown_texts").and_then(Value::as_str).unwrap_or("").to_string(),
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    PageParse { markdown: md, blocks, backend: name.into(), raw: crate::llm::py_dumps(&Value::Array(list)) }
}

pub fn backend_name(cfg: &IngestConfig) -> Option<String> {
    let v = cfg.parser_backend.trim().to_lowercase();
    (!["", "off", "none", "false", "0"].contains(&v.as_str())).then_some(v)
}

#[allow(clippy::large_enum_variant)]
pub enum Backend {
    QwenSelf { cfg: IngestConfig, llm: LlmClient },
    /// a Python-only client: every page falls back to the default route
    PythonOnly(String),
}

pub const BACKENDS: [&str; 3] = ["nemotron", "paddleocr_vl", "qwen_self"];

pub fn get_backend(cfg: &IngestConfig, llm: &LlmClient) -> Result<Option<Backend>, String> {
    let Some(name) = backend_name(cfg) else { return Ok(None) };
    match name.as_str() {
        "qwen_self" => Ok(Some(Backend::QwenSelf { cfg: cfg.clone(), llm: llm.clone() })),
        "nemotron" | "paddleocr_vl" => Ok(Some(Backend::PythonOnly(name))),
        _ => Err(format!("ValueError: unknown ingest.parser_backend {}; expected off or one of {:?}", crate::pystr::repr(&name), BACKENDS)),
    }
}

impl Backend {
    pub fn name(&self) -> &str {
        match self {
            Backend::QwenSelf { .. } => "qwen_self",
            Backend::PythonOnly(n) => n,
        }
    }

    pub async fn parse(&self, image: &[u8], page: usize) -> Result<PageParse, String> {
        let (cfg, llm) = match self {
            Backend::PythonOnly(n) => return Err(format!("ModuleNotFoundError: the {n} parser is a Python client package; run ingest in the \
                                                           Python harness or set ingest.parser_backend to off or qwen_self")),
            Backend::QwenSelf { cfg, llm } => (cfg, llm),
        };
        let mut content = crate::tools::docs::image_content_parts(&[image.to_vec()], "image/png");
        content.push(json!({"type": "text", "text": layout_prompt(cfg)}));
        let msgs = vec![json!({"role": "user", "content": content})];
        if !cfg.parser_runaway_guard {
            let o = RequestOpts { enable_thinking: Some(false), max_tokens: Some(8000), reasoning_effort: Some("low".into()), ..Default::default() };
            let r = llm.chat(&msgs, &o).await.map_err(|e| e.0)?;
            return layout_json_to_parse(&r.content, "qwen_self");
        }
        // fixes-v1 J: per-page cap, repetition detector on the page stream, one retry without thinking
        let mut thinking = cfg.parser_thinking;
        loop {
            let (det_r, det_c) = (std::sync::Mutex::new(RepetitionDetector::new()), std::sync::Mutex::new(RepetitionDetector::new()));
            let stop = std::sync::atomic::AtomicBool::new(false);
            let o = RequestOpts { enable_thinking: Some(thinking), max_tokens: Some(cfg.parser_max_tokens), reasoning_effort: Some("low".into()),
                                  ..Default::default() };
            let mut on = |ev: StreamEvent| match ev {
                StreamEvent::Reasoning(t) if det_r.lock().unwrap_or_else(std::sync::PoisonError::into_inner).feed(&t) => stop.store(true, std::sync::atomic::Ordering::SeqCst),
                StreamEvent::Content(t) if det_c.lock().unwrap_or_else(std::sync::PoisonError::into_inner).feed(&t) => stop.store(true, std::sync::atomic::Ordering::SeqCst),
                _ => {}
            };
            let should = || stop.load(std::sync::atomic::Ordering::SeqCst);
            let res = llm.stream(&msgs, &o, &should, &mut on).await.map_err(|e| format!("RuntimeError: {}", e.0))?;
            let runaway = stop.load(std::sync::atomic::Ordering::SeqCst) || res.finish_reason == "length";
            if !runaway {
                return layout_json_to_parse(&res.content, "qwen_self");
            }
            if !thinking {
                let why = if res.finish_reason.is_empty() { "repetition".to_string() } else { res.finish_reason.clone() };
                return Err(format!("RuntimeError: page {page}: runaway output ({why})"));
            }
            thinking = false;
        }
    }
}
