//! `Fetch.requestPaused` must fire for the request after a redirect (#1540).
//!
//! Both HTTP transports follow redirects internally, so the layer that follows
//! a Location must offer the next hop to the page before it is sent.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{connect_async, tungstenite::Message};

async fn pick_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().port()
}

async fn next_json(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<TcpStream>,
    >,
    deadline: tokio::time::Instant,
) -> Option<Value> {
    loop {
        let remaining = deadline.checked_duration_since(tokio::time::Instant::now())?;
        let msg = match tokio::time::timeout(remaining, ws.next()).await {
            Ok(Some(Ok(msg))) => msg,
            _ => return None,
        };
        if let Message::Text(text) = msg {
            return serde_json::from_str(&text).ok();
        }
    }
}

async fn serve_fixture(listener: TcpListener) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        tokio::task::spawn_local(async move {
            let mut buf = vec![0u8; 8192];
            let read = stream.read(&mut buf).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..read]);
            let response = if request.starts_with("GET /redirect ") {
                "HTTP/1.1 302 Found\r\nLocation: /target\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_string()
            } else {
                let body = "<body>redirected</body>";
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                )
            };
            let _ = stream.write_all(response.as_bytes()).await;
        });
    }
}

#[tokio::test(flavor = "current_thread")]
async fn redirect_hop_pauses_on_the_fetch_channel() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let fixture = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fixture_port = fixture.local_addr().unwrap().port();
    let start_url = format!("http://127.0.0.1:{fixture_port}/redirect");
    let cdp_port = pick_port().await;

    let local = tokio::task::LocalSet::new();
    local
        .run_until(async move {
            tokio::task::spawn_local(async move {
                let _ = obscura_cdp::server::start(cdp_port).await;
            });
            tokio::task::spawn_local(serve_fixture(fixture));
            tokio::time::sleep(Duration::from_millis(250)).await;

            let (mut ws, _) =
                connect_async(format!("ws://127.0.0.1:{cdp_port}/devtools/browser"))
                    .await
                    .unwrap();
            ws.send(Message::Text(
                json!({"id": 1, "method": "Target.createTarget", "params": {"url": "about:blank"}})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();

            let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
            let mut session = None;
            while session.is_none() {
                let msg = next_json(&mut ws, deadline).await.expect("createTarget timed out");
                session = msg["params"]["sessionId"].as_str().map(str::to_string);
            }
            let session = session.unwrap();

            ws.send(Message::Text(
                json!({"id": 2, "method": "Fetch.enable", "sessionId": session,
                    "params": {"patterns": [{"urlPattern": "*"}]}})
                .to_string()
                .into(),
            ))
            .await
            .unwrap();
            loop {
                let msg = next_json(&mut ws, deadline).await.expect("Fetch.enable timed out");
                if msg["id"].as_u64() == Some(2) {
                    assert!(msg.get("error").is_none(), "Fetch.enable failed: {msg}");
                    break;
                }
            }

            ws.send(Message::Text(
                json!({"id": 3, "method": "Page.navigate", "sessionId": session,
                    "params": {"url": start_url, "waitUntil": "load"}})
                .to_string()
                .into(),
            ))
            .await
            .unwrap();

            let mut paused = Vec::new();
            let mut command_id = 100u64;
            let mut navigated = false;
            let mut evaluated = false;
            let eval_id = 4u64;
            while !evaluated {
                let msg = next_json(&mut ws, deadline).await.expect("navigation timed out");
                if msg["id"].as_u64() == Some(3) {
                    assert!(msg.get("error").is_none(), "Page.navigate failed: {msg}");
                    navigated = true;
                    ws.send(Message::Text(
                        json!({"id": eval_id, "method": "Runtime.evaluate", "sessionId": session,
                            "params": {"expression": "document.body.textContent", "returnByValue": true}})
                        .to_string()
                        .into(),
                    ))
                    .await
                    .unwrap();
                    continue;
                }
                if msg["id"].as_u64() == Some(eval_id) {
                    assert!(navigated);
                    assert_eq!(
                        msg["result"]["result"]["value"].as_str(),
                        Some("redirected"),
                        "the redirect target must be the loaded document: {msg}"
                    );
                    evaluated = true;
                    continue;
                }
                if msg["method"].as_str() == Some("Fetch.requestPaused") {
                    let url = msg["params"]["request"]["url"]
                        .as_str()
                        .expect("requestPaused URL")
                        .to_string();
                    paused.push(url);
                    let request_id = msg["params"]["requestId"].as_str().unwrap();
                    command_id += 1;
                    ws.send(Message::Text(
                        json!({"id": command_id, "method": "Fetch.continueRequest",
                            "sessionId": session,
                            "params": {"requestId": request_id}})
                        .to_string()
                        .into(),
                    ))
                    .await
                    .unwrap();
                }
            }

            assert!(
                paused.iter().any(|url| url.ends_with("/redirect")),
                "the original request must pause: {paused:?}"
            );
            assert!(
                paused.iter().any(|url| url.ends_with("/target")),
                "the redirected request must pause too: {paused:?}"
            );
        })
        .await;
}
