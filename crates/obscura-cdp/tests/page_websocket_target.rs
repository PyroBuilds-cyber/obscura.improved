//! A `/devtools/page/{id}` WebSocket must address the target its path names.
//! Commands sent without a sessionId used to answer `No page` (#680, #1562).

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

type Ws = tokio_tungstenite::WebSocketStream<
    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
>;

async fn reply(ws: &mut Ws, id: u64) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let frame = tokio::time::timeout_at(deadline, ws.next())
            .await
            .expect("timed out waiting for a CDP reply")
            .expect("connection closed")
            .expect("CDP WebSocket read");
        let Message::Text(text) = frame else { continue };
        let response: Value = serde_json::from_str(&text).unwrap();
        if response["id"].as_u64() == Some(id) {
            return response;
        }
    }
}

async fn command(ws: &mut Ws, id: u64, method: &str, params: Value) -> Value {
    ws.send(Message::Text(
        json!({"id": id, "method": method, "params": params}).to_string().into(),
    ))
    .await
    .unwrap();
    let response = reply(ws, id).await;
    assert!(
        response.get("error").is_none(),
        "{method} failed: {}",
        response["error"]
    );
    response["result"].clone()
}

#[tokio::test(flavor = "current_thread")]
async fn page_websocket_commands_without_a_session_reach_the_named_target() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    tokio::task::LocalSet::new()
        .run_until(async move {
            let server = tokio::task::spawn_local(async move {
                obscura_cdp::server::start_with_full_serve_options(
                    port, "127.0.0.1", None, false, None, false, None, true,
                )
                .await
                .unwrap();
            });

            let endpoint = format!("ws://127.0.0.1:{port}/devtools/page/page-1");
            let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
            let (mut ws, _) = loop {
                match connect_async(&endpoint).await {
                    Ok(connection) => break connection,
                    Err(error) => {
                        assert!(
                            tokio::time::Instant::now() < deadline,
                            "server did not start: {error}"
                        );
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                }
            };

            let targets = command(&mut ws, 1, "Target.getTargets", json!({})).await;
            assert_eq!(targets["targetInfos"][0]["targetId"], json!("page-1"));

            command(&mut ws, 2, "Runtime.enable", json!({})).await;
            command(
                &mut ws,
                3,
                "Page.navigate",
                json!({"url": "data:text/html,<p>page socket</p>"}),
            )
            .await;

            let evaluated = command(
                &mut ws,
                4,
                "Runtime.evaluate",
                json!({"expression": "1+1", "returnByValue": true}),
            )
            .await;
            assert_eq!(evaluated["result"]["value"].as_f64(), Some(2.0));
            let text = command(
                &mut ws,
                5,
                "Runtime.evaluate",
                json!({"expression": "document.body.textContent", "returnByValue": true}),
            )
            .await;
            assert_eq!(text["result"]["value"], json!("page socket"));

            ws.close(None).await.unwrap();
            server.abort();
        })
        .await;
}
