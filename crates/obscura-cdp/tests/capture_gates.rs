//! Regression coverage for the Phase 1 gates.
//!
//! Render-resource warmups are gated on `Page::render_intent`, which DOM/text
//! callers leave off. CDP is a browser protocol: a page navigated and then
//! captured must already own its images, exactly as Chromium does. These tests
//! fail if capture becomes an empty observation of a page whose resources were
//! never fetched.
//!
//! The response-body gate keeps a bounded resident cache. These tests also pin
//! that `Network.getResponseBody` still resolves the bodies that fit, and fails
//! cleanly (rather than returning a mismatched body) for evicted ones.
#![cfg(feature = "render")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use obscura_cdp::dispatch::{dispatch, CdpContext};
use obscura_cdp::types::CdpRequest;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const SESSION: &str = "capture-gates";
const RED_PNG_BASE64: &str = "iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAY0lEQVR42u3QMREAAAgAoe9fWnN4MlCApuazBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAgPsBC0OI4dLW/6NFAAAAAElFTkSuQmCC";

struct EnvGuard {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &str) -> Self {
        let previous = std::env::var_os(key);
        std::env::set_var(key, value);
        Self { key, previous }
    }

    fn remove(key: &'static str) -> Self {
        let previous = std::env::var_os(key);
        std::env::remove_var(key);
        Self { key, previous }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.previous {
            Some(value) => std::env::set_var(self.key, value),
            None => std::env::remove_var(self.key),
        }
    }
}

struct Fixture {
    base: String,
    image_requests: Arc<AtomicUsize>,
}

/// Serves a page with one deliberately slow image, plus six CSS files that
/// together exceed the tiny response-body budget used below.
async fn serve_fixture() -> Fixture {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let image_requests = Arc::new(AtomicUsize::new(0));
    let served_images = image_requests.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let served_images = served_images.clone();
            tokio::spawn(async move {
                let mut buffer = [0u8; 4096];
                let read = socket.read(&mut buffer).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]);
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_ascii_whitespace().nth(1))
                    .unwrap_or("/");
                let (status, content_type, body): (&str, &str, Vec<u8>) = match path {
                    "/page.html" => (
                        "200 OK",
                        "text/html",
                        b"<!doctype html><html style='margin:0;background:#fff'>\
                          <body style='margin:0;background:#fff'>\
                          <img src='/slow.png' style='display:block;width:64px;height:64px'>\
                          </body></html>"
                            .to_vec(),
                    ),
                    "/slow.png" => {
                        served_images.fetch_add(1, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        (
                            "200 OK",
                            "image/png",
                            base64::engine::general_purpose::STANDARD
                                .decode(RED_PNG_BASE64)
                                .expect("fixture PNG"),
                        )
                    }
                    "/budget.html" => (
                        "200 OK",
                        "text/html",
                        b"<!doctype html><html><head>\
                          <link rel='stylesheet' href='/budget-0.css'>\
                          <link rel='stylesheet' href='/budget-1.css'>\
                          <link rel='stylesheet' href='/budget-2.css'>\
                          <link rel='stylesheet' href='/budget-3.css'>\
                          <link rel='stylesheet' href='/budget-4.css'>\
                          <link rel='stylesheet' href='/budget-5.css'>\
                          </head><body>budget</body></html>"
                            .to_vec(),
                    ),
                    path if path.starts_with("/budget-") && path.ends_with(".css") => (
                        "200 OK",
                        "text/css",
                        budget_css(path).into_bytes(),
                    ),
                    _ => ("404 Not Found", "text/plain", b"missing".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
            });
        }
    });
    Fixture {
        base: format!("http://{address}"),
        image_requests,
    }
}

fn budget_css(path: &str) -> String {
    format!("/*{path}*/{}", "a".repeat(1024))
}

async fn command(ctx: &mut CdpContext, id: u64, method: &str, params: Value) -> Value {
    let response = dispatch(
        &CdpRequest {
            id,
            method: method.to_string(),
            params,
            session_id: Some(SESSION.to_string()),
        },
        ctx,
    )
    .await;
    assert!(
        response.error.is_none(),
        "CDP {method} failed: {:?}",
        response.error
    );
    response.result.unwrap_or_else(|| json!({}))
}

async fn navigate(fixture: &Fixture, path: &str) -> CdpContext {
    let mut ctx = CdpContext::new();
    let page = ctx.create_page();
    ctx.sessions.insert(SESSION.to_string(), page);
    command(
        &mut ctx,
        1,
        "Emulation.setDeviceMetricsOverride",
        json!({"width": 64, "height": 64, "deviceScaleFactor": 1, "mobile": false}),
    )
    .await;
    command(
        &mut ctx,
        2,
        "Page.navigate",
        json!({"url": format!("{}{path}", fixture.base), "waitUntil": "load"}),
    )
    .await;
    ctx
}

fn assert_red_pixel(png: &[u8], context: &str) {
    let image = image::load_from_memory(png)
        .unwrap_or_else(|error| panic!("{context}: invalid PNG: {error}"))
        .to_rgba8();
    assert!(
        image.width() > 8 && image.height() > 8,
        "{context}: unexpected capture size {:?}",
        image.dimensions()
    );
    let pixel = image.get_pixel(8, 8).0;
    assert!(
        pixel[0] > 200 && pixel[1] < 60 && pixel[2] < 60,
        "{context}: the slow navigation image must be painted, got {pixel:?}"
    );
}

fn decode_base64(data: &str) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .expect("valid base64 payload")
}

#[tokio::test(flavor = "current_thread")]
async fn screenshot_observes_navigation_resources_under_the_render_intent_gate() {
    let _allow_private = EnvGuard::set("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let _no_capture_deadline = EnvGuard::remove("OBSCURA_RENDER_RESOURCE_DEADLINE_MS");
    let _no_intent_override = EnvGuard::remove("OBSCURA_RENDER_INTENT");
    let fixture = serve_fixture().await;

    let mut ctx = CdpContext::new();
    let page = ctx.create_page();
    ctx.sessions.insert(SESSION.to_string(), page);
    command(
        &mut ctx,
        1,
        "Emulation.setDeviceMetricsOverride",
        json!({"width": 64, "height": 64, "deviceScaleFactor": 1, "mobile": false}),
    )
    .await;
    command(
        &mut ctx,
        2,
        "Page.navigate",
        json!({"url": format!("{}/page.html", fixture.base), "waitUntil": "load"}),
    )
    .await;
    assert_eq!(
        fixture.image_requests.load(Ordering::SeqCst),
        1,
        "a CDP page must prefetch navigation render resources before the client captures it"
    );

    let capture = command(&mut ctx, 3, "Page.captureScreenshot", json!({"format": "png"})).await;
    assert_red_pixel(
        &decode_base64(capture["data"].as_str().expect("screenshot data")),
        "captureScreenshot",
    );
}

#[tokio::test(flavor = "current_thread")]
async fn pdf_observes_navigation_resources_under_the_render_intent_gate() {
    let _allow_private = EnvGuard::set("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let _no_capture_deadline = EnvGuard::remove("OBSCURA_RENDER_RESOURCE_DEADLINE_MS");
    let _no_intent_override = EnvGuard::remove("OBSCURA_RENDER_INTENT");
    let fixture = serve_fixture().await;
    let mut ctx = navigate(&fixture, "/page.html").await;
    assert_eq!(
        fixture.image_requests.load(Ordering::SeqCst),
        1,
        "printToPDF operates on the same retained page; its navigation must load images"
    );

    let pdf = command(
        &mut ctx,
        3,
        "Page.printToPDF",
        json!({"printBackground": true}),
    )
    .await;
    let bytes = decode_base64(pdf["data"].as_str().expect("PDF data"));
    assert!(
        bytes.starts_with(b"%PDF-"),
        "printToPDF must stay a valid PDF, got {} bytes",
        bytes.len()
    );
    assert!(
        bytes.len() > 500,
        "printToPDF must contain the rasterized page, got {} bytes",
        bytes.len()
    );
}

#[tokio::test(flavor = "current_thread")]
async fn screencast_initial_frame_observes_navigation_resources_under_the_gate() {
    let _allow_private = EnvGuard::set("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let _no_capture_deadline = EnvGuard::remove("OBSCURA_RENDER_RESOURCE_DEADLINE_MS");
    let _no_intent_override = EnvGuard::remove("OBSCURA_RENDER_INTENT");
    let fixture = serve_fixture().await;
    let mut ctx = navigate(&fixture, "/page.html").await;
    assert_eq!(
        fixture.image_requests.load(Ordering::SeqCst),
        1,
        "a screencast records the retained page, so navigation must have loaded its image"
    );

    command(
        &mut ctx,
        3,
        "Page.startScreencast",
        json!({"format": "png", "maxWidth": 64, "maxHeight": 64}),
    )
    .await;
    let frame = ctx
        .pending_events
        .iter()
        .find(|event| event.method == "Page.screencastFrame")
        .expect("initial screencast frame");
    assert_red_pixel(
        &decode_base64(frame.params["data"].as_str().expect("frame data")),
        "startScreencast",
    );
    command(&mut ctx, 4, "Page.stopScreencast", json!({})).await;
}

#[tokio::test(flavor = "current_thread")]
async fn network_get_response_body_respects_the_resident_budget_without_corruption() {
    let _allow_private = EnvGuard::set("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    // Six ~1 KiB stylesheets plus the document exceed 3 KiB, so oldest-first
    // eviction must drop some bodies. Each surviving body must still be the
    // exact response its requestId described.
    let _total = EnvGuard::set("OBSCURA_NETWORK_BODY_BUFFER_TOTAL_BYTES", "3072");
    let _per_body = EnvGuard::set("OBSCURA_NETWORK_BODY_BUFFER_BYTES", "2048");
    let _entries = EnvGuard::set("OBSCURA_NETWORK_BODY_BUFFER_ENTRIES", "128");
    let fixture = serve_fixture().await;
    let mut ctx = navigate(&fixture, "/budget.html").await;

    let responses: Vec<(String, String)> = ctx
        .pending_events
        .iter()
        .filter(|event| event.method == "Network.responseReceived")
        .filter_map(|event| {
            let url = event.params["response"]["url"].as_str()?.to_string();
            if url.ends_with(".css") {
                Some((
                    event.params["requestId"].as_str()?.to_string(),
                    url,
                ))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(responses.len(), 6, "all six stylesheets must be observed");

    let mut resolved = 0usize;
    let mut evicted = 0usize;
    for (index, (request_id, url)) in responses.iter().enumerate() {
        let response = dispatch(
            &CdpRequest {
                id: 10 + index as u64,
                method: "Network.getResponseBody".to_string(),
                params: json!({"requestId": request_id}),
                session_id: Some(SESSION.to_string()),
            },
            &mut ctx,
        )
        .await;
        if let Some(error) = response.error {
            assert!(
                error.message.contains("No response body found"),
                "an evicted body must fail cleanly, not with an unrelated error: {error:?}"
            );
            evicted += 1;
            continue;
        }
        let result = response.result.expect("body result");
        let path = url
            .strip_prefix(&fixture.base)
            .expect("fixture-origin URL");
        assert_eq!(
            result,
            json!({"body": budget_css(path), "base64Encoded": false}),
            "getResponseBody returned the wrong body for {url}"
        );
        resolved += 1;
    }
    assert!(
        resolved >= 1,
        "the newest retained body must remain readable under the budget"
    );
    assert!(
        evicted >= 1,
        "the fixture must exceed the 3 KiB resident budget to exercise eviction"
    );
}
