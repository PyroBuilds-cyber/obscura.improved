//! `<iframe src="javascript:...">` must run in the frame and replace its
//! document with a string completion value (#1245). The frame used to stay on
//! about:blank and the URL was rejected by the network layer.

use obscura_cdp::dispatch::{dispatch, CdpContext};
use obscura_cdp::types::CdpRequest;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let page = r#"<!doctype html><html><body>
<script>
window.__callback = "not called";
window.__cb = function (frameWindow) {
  window.__callback = frameWindow && frameWindow.document
    ? "called with the frame window" : String(frameWindow);
};
window.__result = new Promise(function (resolve) {
  var a = document.createElement("iframe");
  a.src = 'javascript:"<p id=x>hello</p>"';
  var b = document.createElement("iframe");
  b.src = "javascript:(parent.__cb(window), '')";
  document.body.append(a, b);
  setTimeout(function () {
    resolve([
      a.contentDocument && a.contentDocument.body ? a.contentDocument.body.innerHTML : null,
      window.__callback
    ]);
  }, 300);
});
</script>
</body></html>"#;
    tokio::spawn(async move {
        for _ in 0..3 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let page = page.to_string();
            tokio::spawn(async move {
                let mut buffer = [0u8; 2048];
                let _ = socket.read(&mut buffer).await.unwrap();
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                    page.len()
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
            session_id: Some("iframe-session".into()),
        },
        ctx,
    )
    .await;
    assert!(response.error.is_none(), "CDP {method} failed: {:?}", response.error);
    response.result.unwrap_or_else(|| json!({}))
}

#[tokio::test(flavor = "current_thread")]
async fn javascript_iframe_runs_and_replaces_its_document() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let url = serve().await;
    let mut ctx = CdpContext::new();
    let page = ctx.create_page();
    ctx.sessions.insert("iframe-session".into(), page);

    cdp(&mut ctx, 1, "Page.navigate", json!({"url": url, "waitUntil": "load"})).await;
    let evaluated = cdp(
        &mut ctx,
        2,
        "Runtime.evaluate",
        json!({
            "expression": "window.__result",
            "awaitPromise": true,
            "returnByValue": true,
        }),
    )
    .await;
    assert_eq!(
        evaluated["result"]["value"],
        json!(["<p id=\"x\">hello</p>", "called with the frame window"]),
        "javascript: iframe did not run: {evaluated}"
    );
}
