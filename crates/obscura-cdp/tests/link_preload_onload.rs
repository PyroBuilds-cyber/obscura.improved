//! `<link rel="preload">` must fetch and fire `load` (#1244). It is not applied
//! to the cascade, but frameworks wait on the event before revealing a chunk.

use obscura_cdp::dispatch::{dispatch, CdpContext};
use obscura_cdp::types::CdpRequest;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        for _ in 0..4 {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut buffer = [0u8; 2048];
                let _ = socket.read(&mut buffer).await.unwrap();
                let request = String::from_utf8_lossy(&buffer[..]);
                let (content_type, body) = if request.starts_with("GET /preload.css") {
                    ("text/css", "body { color: red; }".to_string())
                } else {
                    (
                        "text/html",
                        r#"<html><body>
<script>
window.__preload = new Promise(function (resolve) {
  var link = document.createElement("link");
  link.rel = "preload";
  link.as = "style";
  link.href = "/preload.css";
  link.onload = function () { resolve("load"); };
  link.onerror = function () { resolve("error"); };
  document.head.appendChild(link);
  setTimeout(function () { resolve("pending"); }, 1500);
});
</script>
</body></html>"#
                            .to_string(),
                    )
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    format!("http://{address}/")
}

async fn cdp(ctx: &mut CdpContext, id: u64, method: &str, params: Value) -> Value {
    let response = dispatch(
        &CdpRequest {
            id,
            method: method.to_string(),
            params,
            session_id: Some("preload-session".into()),
        },
        ctx,
    )
    .await;
    assert!(response.error.is_none(), "CDP {method} failed: {:?}", response.error);
    response.result.unwrap_or_else(|| json!({}))
}

#[tokio::test(flavor = "current_thread")]
async fn preload_link_fetches_and_fires_load() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let url = serve().await;
    let mut ctx = CdpContext::new();
    let page = ctx.create_page();
    ctx.sessions.insert("preload-session".into(), page);

    cdp(&mut ctx, 1, "Page.navigate", json!({"url": url, "waitUntil": "load"})).await;
    let evaluated = cdp(
        &mut ctx,
        2,
        "Runtime.evaluate",
        json!({
            "expression": "window.__preload",
            "awaitPromise": true,
            "returnByValue": true,
        }),
    )
    .await;
    assert_eq!(
        evaluated["result"]["value"], "load",
        "rel=preload must fire load, got {evaluated}"
    );
}
