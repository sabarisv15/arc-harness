//! Tiny hyper helpers shared by the model gateway, the search shim and the ArcMate API server.

use bytes::Bytes;
use http_body_util::{combinators::BoxBody, BodyExt, Full, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::{Request, Response};
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub type Body = BoxBody<Bytes, Infallible>;
pub type Handler = Arc<dyn Fn(Request<Incoming>) -> Pin<Box<dyn Future<Output = Response<Body>> + Send>> + Send + Sync>;

pub fn full(b: impl Into<Bytes>) -> Body {
    Full::new(b.into()).boxed()
}

pub fn json(status: u16, v: &serde_json::Value) -> Response<Body> {
    Response::builder().status(status).header("content-type", "application/json").body(full(v.to_string())).unwrap()
}

pub fn text(status: u16, ctype: &str, t: impl Into<Bytes>) -> Response<Body> {
    Response::builder().status(status).header("content-type", ctype).body(full(t)).unwrap()
}

pub fn sse(rx: tokio::sync::mpsc::Receiver<String>) -> Response<Body> {
    let stream = futures_util::StreamExt::map(tokio_stream_from(rx), |s| Ok::<_, Infallible>(Frame::data(Bytes::from(s))));
    Response::builder().status(200).header("content-type", "text/event-stream; charset=utf-8").header("cache-control", "no-cache")
        .body(StreamBody::new(stream).boxed()).unwrap()
}

fn tokio_stream_from(mut rx: tokio::sync::mpsc::Receiver<String>) -> impl futures_util::Stream<Item = String> {
    futures_util::stream::poll_fn(move |cx| rx.poll_recv(cx))
}

pub async fn body_bytes(req: Request<Incoming>, limit: usize) -> Result<(hyper::http::request::Parts, Bytes), String> {
    let (parts, body) = req.into_parts();
    let b = http_body_util::Limited::new(body, limit).collect().await.map_err(|e| format!("body: {e}"))?.to_bytes();
    Ok((parts, b))
}

pub async fn bind(addr: &str) -> Result<tokio::net::TcpListener, String> {
    tokio::net::TcpListener::bind(addr).await.map_err(|e| format!("cannot listen on {addr}: {e}"))
}

pub fn serve(listener: tokio::net::TcpListener, h: Handler) {
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else { continue };
            let h = h.clone();
            tokio::spawn(async move {
                let io = hyper_util::rt::TokioIo::new(stream);
                let svc = hyper::service::service_fn(move |req| {
                    let h = h.clone();
                    async move { Ok::<_, Infallible>(h(req).await) }
                });
                let _ = hyper::server::conn::http1::Builder::new().serve_connection(io, svc).await;
            });
        }
    });
}

pub fn query_param(q: &str, key: &str) -> Option<String> {
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (k == key).then(|| urldecode(v))
    })
}

pub fn urldecode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn urlencode(s: &str) -> String {
    s.bytes().map(|c| match c {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (c as char).to_string(),
        b' ' => "+".into(),
        _ => format!("%{c:02X}"),
    }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn url_codec() {
        assert_eq!(super::urldecode("a+b%20c%2Fd"), "a b c/d");
        assert_eq!(super::urlencode("a b/c"), "a+b%2Fc");
        assert_eq!(super::query_param("q=x+y&format=json", "q").as_deref(), Some("x y"));
    }
}
