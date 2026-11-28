//! `Fetch.continueRequest` must apply the client's url, method, header and
//! postData overrides to an intercepted navigation (#569).

use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

async fn pick_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().port()
}

async fn next_json(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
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

/// Serves the start page and echoes the overridden request so the test can
/// verify every override reached the network.
async fn serve_fixture(listener: TcpListener) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        tokio::task::spawn_local(async move {
            let mut buf = vec![0u8; 8192];
            let read = stream.read(&mut buf).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..read]).to_string();
            let body = if request.starts_with("POST /echo ") {
                let method = request.split_whitespace().next().unwrap_or("");
                let lower = request.to_ascii_lowercase();
                let override_header = lower.contains("x-override: yes");
                let sent_body = request
                    .split_once("\r\n\r\n")
                    .map(|(_, body)| body)
                    .unwrap_or("");
                format!(
                    "<body>method={method};override={override_header};body={sent_body}</body>"
                )
            } else {
                "<body>start</body>".to_string()
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes()).await;
        });
    }
}

#[tokio::test(flavor = "current_thread")]
async fn continue_request_applies_navigation_overrides() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let fixture = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fixture_port = fixture.local_addr().unwrap().port();
    let start_url = format!("http://127.0.0.1:{fixture_port}/start");
    let echo_url = format!("http://127.0.0.1:{fixture_port}/echo");
    let cdp_port = pick_port().await;

    let local = tokio::task::LocalSet::new();
    local
        .run_until(async move {
            tokio::task::spawn_local(async move {
                let _ = obscura_cdp::server::start(cdp_port).await;
            });
            tokio::task::spawn_local(serve_fixture(fixture));
            tokio::time::sleep(Duration::from_millis(250)).await;

            let (mut ws, _) = connect_async(format!(
                "ws://127.0.0.1:{cdp_port}/devtools/browser"
            ))
            .await
            .unwrap();
            ws.send(Message::Text(
                json!({"id": 1, "method": "Target.createTarget", "params": {"url": "about:blank"}})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();

            let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
            let mut session_id = None;
            while session_id.is_none() {
                let msg = next_json(&mut ws, deadline).await.expect("createTarget timed out");
                session_id = msg["params"]["sessionId"].as_str().map(str::to_string);
            }
            let session = session_id.unwrap();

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
                        Some("method=POST;override=true;body=hello=world"),
                        "every continueRequest override must reach the network: {msg}"
                    );
                    evaluated = true;
                    continue;
                }
                if msg["method"].as_str() == Some("Fetch.requestPaused") {
                    let request_id = msg["params"]["requestId"].as_str().unwrap();
                    command_id += 1;
                    let post_data = BASE64.encode("hello=world");
                    ws.send(Message::Text(
                        json!({"id": command_id, "method": "Fetch.continueRequest",
                            "sessionId": session,
                            "params": {
                                "requestId": request_id,
                                "url": echo_url,
                                "method": "POST",
                                "postData": post_data,
                                "headers": [{"name": "X-Override", "value": "yes"}],
                            }})
                        .to_string()
                        .into(),
                    ))
                    .await
                    .unwrap();
                }
            }
        })
        .await;
}
