#![cfg(feature = "render")]

//! A press on a control inside an open shadow root must reach that control
//! (issue #1662). Document.elementFromPoint keeps returning the host, while
//! ShadowRoot.elementFromPoint returns the inner element and Input dispatch
//! uses the deepest flat-tree target.

use obscura_cdp::dispatch::{dispatch, CdpContext};
use obscura_cdp::types::CdpRequest;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn serve_fixture() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 2048];
        let _ = socket.read(&mut buf).await.unwrap();
        let body = r##"<!doctype html><title>shadow click</title><body>
            <x-panel></x-panel>
            <script>
              customElements.define('x-panel', class extends HTMLElement {
                constructor() { super(); this.attachShadow({ mode: 'open' }).innerHTML =
                  '<button id="apply" style="width:120px;height:40px">Apply</button>'; }
              });
              window.log = [];
              const host = document.querySelector('x-panel');
              host.shadowRoot.getElementById('apply').addEventListener('click', () => log.push('button listener ran'));
              host.addEventListener('click', (e) => log.push('host saw click from ' + (e.composedPath()[0].id || e.composedPath()[0].nodeName)));
            </script>
        </body>"##;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = socket.write_all(response.as_bytes()).await;
    });
    format!("http://{addr}/")
}

async fn cdp(
    ctx: &mut CdpContext,
    id: u64,
    method: &str,
    params: Value,
    session_id: &str,
) -> Value {
    let response = dispatch(
        &CdpRequest {
            id,
            method: method.to_string(),
            params,
            session_id: Some(session_id.to_string()),
        },
        ctx,
    )
    .await;
    assert!(response.error.is_none(), "CDP {method} failed: {:?}", response.error);
    response.result.unwrap_or_else(|| json!({}))
}

async fn evaluate(ctx: &mut CdpContext, id: u64, expression: &str, session_id: &str) -> Value {
    cdp(
        ctx,
        id,
        "Runtime.evaluate",
        json!({"expression": expression, "returnByValue": true, "awaitPromise": true}),
        session_id,
    )
    .await
}

async fn setup() -> (CdpContext, String) {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let url = serve_fixture().await;
    let mut ctx = CdpContext::new();
    let page_id = ctx.create_page();
    let session_id = "shadow-hit-session";
    ctx.sessions.insert(session_id.to_string(), page_id);
    cdp(
        &mut ctx,
        1,
        "Page.navigate",
        json!({"url": url, "waitUntil": "load"}),
        session_id,
    )
    .await;
    (ctx, session_id.to_string())
}

#[tokio::test(flavor = "current_thread")]
async fn mouse_press_reaches_a_button_inside_an_open_shadow_root() {
    let (mut ctx, sid) = setup().await;

    let probe = evaluate(
        &mut ctx,
        2,
        r#"(() => {
            const host = document.querySelector('x-panel');
            const button = host.shadowRoot.getElementById('apply');
            const rect = button.getBoundingClientRect();
            const cx = rect.x + rect.width / 2;
            const cy = rect.y + rect.height / 2;
            return JSON.stringify({
                cx, cy,
                documentHit: document.elementFromPoint(cx, cy)?.nodeName || null,
                shadowHit: host.shadowRoot.elementFromPoint(cx, cy)?.id || null,
                miss: host.shadowRoot.elementFromPoint(500, 500),
            });
        })()"#,
        &sid,
    )
    .await;
    let probe: Value =
        serde_json::from_str(probe["result"]["value"].as_str().unwrap()).unwrap();
    assert_eq!(probe["documentHit"], json!("X-PANEL"), "document hit must retarget to the host");
    assert_eq!(probe["shadowHit"], json!("apply"), "shadow hit must reach the inner button");
    assert_eq!(probe["miss"], Value::Null);
    let cx = probe["cx"].as_f64().unwrap();
    let cy = probe["cy"].as_f64().unwrap();

    for (id, event_type, button, count) in [
        (3, "mouseMoved", "none", 0),
        (4, "mousePressed", "left", 1),
        (5, "mouseReleased", "left", 1),
    ] {
        cdp(
            &mut ctx,
            id,
            "Input.dispatchMouseEvent",
            json!({"type": event_type, "x": cx, "y": cy, "button": button, "clickCount": count}),
            &sid,
        )
        .await;
    }

    let log = evaluate(&mut ctx, 6, "JSON.stringify(log)", &sid).await;
    let log: Value = serde_json::from_str(log["result"]["value"].as_str().unwrap()).unwrap();
    assert_eq!(
        log,
        json!(["button listener ran", "host saw click from apply"]),
        "the press must click the button and bubble through the shadow boundary"
    );
}
