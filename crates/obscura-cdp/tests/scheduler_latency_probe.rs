//! A waiting CDP command must not sit behind an autonomous page task.
//!
//! The fixture schedules a four-second timer task, then sends a second
//! `Runtime.evaluate`. Without command priority the evaluate waits for the
//! whole task; the scheduler shortens the autonomous watchdog deadline once
//! the command is queued.

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

struct Ws {
    inner: WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>,
    replies: std::collections::HashMap<u64, Value>,
}

async fn pick_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().port()
}

async fn start_server() -> u16 {
    let port = pick_port().await;
    tokio::task::spawn_local(async move {
        let _ = obscura_cdp::server::start_with_full_serve_options(
            port, "127.0.0.1", None, false, None, false, None, true,
        )
        .await;
    });
    for _ in 0..100 {
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return port;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("CDP server did not start");
}

async fn send(ws: &mut Ws, message: Value) {
    ws.inner.send(Message::Text(message.to_string().into())).await.unwrap();
}

async fn response(ws: &mut Ws, id: u64, within: Duration) -> Value {
    if let Some(reply) = ws.replies.remove(&id) {
        return reply;
    }
    let deadline = Instant::now() + within;
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .unwrap_or_else(|| panic!("no response to command {id} within {within:?}"));
        let message = tokio::time::timeout(remaining, ws.inner.next())
            .await
            .unwrap_or_else(|_| panic!("no response to command {id} within {within:?}"))
            .unwrap()
            .unwrap();
        if let Message::Text(text) = message {
            let value: Value = serde_json::from_str(&text).unwrap();
            if let Some(reply_id) = value.get("id").and_then(Value::as_u64) {
                if reply_id == id {
                    return value;
                }
                ws.replies.insert(reply_id, value);
            }
        }
    }
}

async fn open_page(port: u16) -> (Ws, String) {
    let (inner, _) = connect_async(format!("ws://127.0.0.1:{port}/devtools/browser"))
        .await
        .unwrap();
    let mut ws = Ws { inner, replies: Default::default() };
    send(&mut ws, json!({"id": 1, "method": "Target.createTarget", "params": {"url": "about:blank"}})).await;
    let target = response(&mut ws, 1, Duration::from_secs(10)).await;
    let target_id = target["result"]["targetId"].as_str().unwrap().to_string();
    send(&mut ws, json!({"id": 2, "method": "Target.attachToTarget", "params": {"targetId": target_id, "flatten": true}})).await;
    let attached = response(&mut ws, 2, Duration::from_secs(10)).await;
    let session = attached["result"]["sessionId"].as_str().unwrap().to_string();
    (ws, session)
}

async fn evaluate(ws: &mut Ws, session: &str, id: u64, expression: &str) -> Value {
    send(ws, json!({"id": id, "sessionId": session, "method": "Runtime.evaluate",
        "params": {"expression": expression, "returnByValue": true}})).await;
    response(ws, id, Duration::from_secs(15)).await
}

#[tokio::test(flavor = "current_thread")]
async fn waiting_command_preempts_a_long_autonomous_task() {
    tokio::task::LocalSet::new()
        .run_until(async {
            let port = start_server().await;
            let (mut ws, session) = open_page(port).await;
            let scheduled = evaluate(
                &mut ws,
                &session,
                10,
                "window.__longStarted = false; setTimeout(() => { window.__longStarted = true; const end = Date.now() + 4000; while (Date.now() < end) {} }, 0); 'scheduled'",
            )
            .await;
            assert_eq!(scheduled["result"]["result"]["value"], "scheduled");
            tokio::time::sleep(Duration::from_millis(300)).await;

            // Without command priority this waits for the full four-second
            // timer task. The autonomous watchdog must shorten its deadline
            // once the command is queued.
            let begin = Instant::now();
            let marker = evaluate(&mut ws, &session, 11, "window.__marker = 1").await;
            let elapsed = begin.elapsed();
            eprintln!("marker evaluate {} ms", elapsed.as_millis());
            assert_eq!(marker["result"]["result"]["value"], 1.0);
            assert!(elapsed < Duration::from_millis(1500), "command waited {elapsed:?}");

            let state = evaluate(
                &mut ws,
                &session,
                12,
                "[window.__longStarted === true, window.__marker]",
            )
            .await;
            assert_eq!(state["result"]["result"]["value"], json!([true, 1]));
        })
        .await;
}
