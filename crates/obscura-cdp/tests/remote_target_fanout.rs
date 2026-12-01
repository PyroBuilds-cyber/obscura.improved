//! Two Playwright-style browser connections must each see every page.
//!
//! Playwright's `browser.pages()` is populated from `Target.attachedToTarget`
//! events. The browser-level `Target.setAutoAttach` call has to announce pages
//! owned by another connection, and pages created later have to be fanned out
//! to the other connection with a session that routes back to the owner.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

struct Ws {
    inner: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    replies: HashMap<u64, Value>,
    events: VecDeque<Value>,
}

impl Ws {
    fn new(
        inner: tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    ) -> Self {
        Self {
            inner,
            replies: HashMap::new(),
            events: VecDeque::new(),
        }
    }
}

async fn start_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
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

async fn connect_browser(port: u16) -> Ws {
    let (inner, _) = connect_async(format!("ws://127.0.0.1:{port}/devtools/browser"))
        .await
        .unwrap();
    Ws::new(inner)
}

async fn send(ws: &mut Ws, message: Value) {
    ws.inner
        .send(Message::Text(message.to_string().into()))
        .await
        .unwrap();
}

/// Read until the reply for `id`, buffering target events for later assertions.
async fn response(ws: &mut Ws, id: u64, within: Duration) -> Value {
    if let Some(reply) = ws.replies.remove(&id) {
        return reply;
    }
    let deadline = tokio::time::Instant::now() + within;
    loop {
        let frame = tokio::time::timeout_at(deadline, ws.inner.next())
            .await
            .unwrap_or_else(|_| panic!("no response to command {id} within {within:?}"))
            .expect("connection closed")
            .expect("CDP WebSocket read");
        let Message::Text(text) = frame else { continue };
        let value: Value = serde_json::from_str(&text).unwrap();
        if value["id"].as_u64() == Some(id) {
            return value;
        }
        if value.get("method").is_some() {
            ws.events.push_back(value);
        }
    }
}

async fn command(ws: &mut Ws, id: u64, method: &str, params: Value) -> Value {
    send(ws, json!({ "id": id, "method": method, "params": params })).await;
    let reply = response(ws, id, Duration::from_secs(10)).await;
    assert!(
        reply.get("error").is_none(),
        "{method} failed: {}",
        reply["error"]
    );
    reply["result"].clone()
}

async fn wait_for_target_url(
    ws: &mut Ws,
    target_id: &str,
    needle: &str,
    within: Duration,
) -> Value {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        if let Some(index) = ws.events.iter().position(|event| {
            event["method"] == "Target.targetInfoChanged"
                && event["params"]["targetInfo"]["targetId"] == target_id
                && event["params"]["targetInfo"]["url"]
                    .as_str()
                    .is_some_and(|url| url.contains(needle))
        }) {
            return ws.events.remove(index).unwrap();
        }
        let frame = tokio::time::timeout_at(deadline, ws.inner.next())
            .await
            .unwrap_or_else(|_| panic!("no targetInfoChanged for {target_id} containing {needle}"))
            .expect("connection closed")
            .expect("CDP WebSocket read");
        if let Message::Text(text) = frame {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value.get("method").is_some() {
                ws.events.push_back(value);
            } else if let Some(id) = value["id"].as_u64() {
                ws.replies.insert(id, value);
            }
        }
    }
}

async fn command_session(
    ws: &mut Ws,
    id: u64,
    session: &str,
    method: &str,
    params: Value,
) -> Value {
    send(ws, json!({
        "id": id,
        "sessionId": session,
        "method": method,
        "params": params,
    }))
    .await;
    let reply = response(ws, id, Duration::from_secs(10)).await;
    assert!(
        reply.get("error").is_none(),
        "{method} failed: {}",
        reply["error"]
    );
    reply["result"].clone()
}

async fn create_page(ws: &mut Ws, id: u64) -> String {
    let created = command(
        ws,
        id,
        "Target.createTarget",
        json!({ "url": "about:blank" }),
    )
    .await;
    created["targetId"].as_str().unwrap().to_string()
}

/// Wait for an attachedToTarget event naming `target_id`, return its session.
async fn attached_session(ws: &mut Ws, target_id: &str, within: Duration) -> String {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        if let Some(index) = ws.events.iter().position(|event| {
            event["method"] == "Target.attachedToTarget"
                && event["params"]["targetInfo"]["targetId"] == target_id
        }) {
            let event = ws.events.remove(index).unwrap();
            return event["params"]["sessionId"].as_str().unwrap().to_string();
        }
        let frame = tokio::time::timeout_at(deadline, ws.inner.next())
            .await
            .unwrap_or_else(|_| {
                panic!("no attachedToTarget for {target_id} within {within:?}")
            })
            .expect("connection closed")
            .expect("CDP WebSocket read");
        if let Message::Text(text) = frame {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value.get("method").is_some() {
                ws.events.push_back(value);
            } else if let Some(id) = value["id"].as_u64() {
                ws.replies.insert(id, value);
            }
        }
    }
}

async fn wait_for_event(
    ws: &mut Ws,
    method: &str,
    target_id: &str,
    within: Duration,
) -> Value {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        if let Some(index) = ws.events.iter().position(|event| {
            event["method"] == method
                && (event["params"]["targetInfo"]["targetId"] == target_id
                    || event["params"]["frame"]["id"] == target_id
                    || event["params"]["targetId"] == target_id)
        }) {
            return ws.events.remove(index).unwrap();
        }
        let frame = tokio::time::timeout_at(deadline, ws.inner.next())
            .await
            .unwrap_or_else(|_| panic!("no {method} for {target_id}"))
            .expect("connection closed")
            .expect("CDP WebSocket read");
        if let Message::Text(text) = frame {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value.get("method").is_some() {
                ws.events.push_back(value);
            } else if let Some(id) = value["id"].as_u64() {
                ws.replies.insert(id, value);
            }
        }
    }
}

async fn wait_for_event_count(
    ws: &mut Ws,
    method: &str,
    target_id: Option<&str>,
    at_least: usize,
    within: Duration,
) {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        let count = ws
            .events
            .iter()
            .filter(|event| {
                event["method"] == method
                    && target_id.is_none_or(|id| event["params"]["frame"]["id"] == id)
            })
            .count();
        if count >= at_least {
            return;
        }
        let frame = tokio::time::timeout_at(deadline, ws.inner.next())
            .await
            .unwrap_or_else(|_| panic!("no {method} count {at_least} within {within:?}"))
            .expect("connection closed")
            .expect("CDP WebSocket read");
        if let Message::Text(text) = frame {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value.get("method").is_some() {
                ws.events.push_back(value);
            } else if let Some(id) = value["id"].as_u64() {
                ws.replies.insert(id, value);
            }
        }
    }
}

fn count_frames(ws: &Ws, target_id: &str) -> usize {
    ws.events
        .iter()
        .filter(|event| {
            event["method"] == "Page.frameNavigated"
                && event["params"]["frame"]["id"] == target_id
        })
        .count()
}

fn count_events(ws: &Ws, method: &str) -> usize {
    ws.events.iter().filter(|event| event["method"] == method).count()
}

async fn evaluate(ws: &mut Ws, id: u64, session: &str, expression: &str) -> Value {
    send(
        ws,
        json!({
            "id": id,
            "sessionId": session,
            "method": "Runtime.evaluate",
            "params": { "expression": expression, "returnByValue": true },
        }),
    )
    .await;
    let reply = response(ws, id, Duration::from_secs(10)).await;
    assert!(reply.get("error").is_none(), "evaluate failed: {reply}");
    reply["result"].clone()
}

#[tokio::test(flavor = "current_thread")]
async fn playwright_two_browsers_see_each_others_pages() {
    tokio::task::LocalSet::new()
        .run_until(async {
            let port = start_server().await;
            let mut first = connect_browser(port).await;
            let first_page = create_page(&mut first, 1).await;

            let mut second = connect_browser(port).await;
            let second_page = create_page(&mut second, 1).await;

            // Playwright's TargetManager order: discover, then auto-attach.
            command(&mut second, 2, "Target.setDiscoverTargets", json!({ "discover": true }))
                .await;
            command(
                &mut second,
                3,
                "Target.setAutoAttach",
                json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true }),
            )
            .await;

            let remote_session = attached_session(&mut second, &first_page, Duration::from_secs(10)).await;
            let evaluated = evaluate(&mut second, 4, &remote_session, "40 + 2").await;
            assert_eq!(
                evaluated["result"]["value"].as_f64(),
                Some(42.0),
                "remote auto-attach session must route commands to the owner: {evaluated}"
            );

            let later_page = create_page(&mut first, 2).await;
            wait_for_event(
                &mut second,
                "Target.targetCreated",
                &later_page,
                Duration::from_secs(10),
            )
            .await;
            let later_session = attached_session(&mut second, &later_page, Duration::from_secs(10)).await;
            let evaluated = evaluate(&mut second, 5, &later_session, "'later page'").await;
            assert_eq!(
                evaluated["result"]["value"],
                json!("later page"),
                "a page created after auto-attach must be fanned out: {evaluated}"
            );

            // A navigation on the owner must update the observer's frame URL,
            // which is where Playwright's page.url() reads it.
            send(&mut second, json!({
                "id": 6,
                "sessionId": later_session,
                "method": "Page.navigate",
                "params": { "url": "data:text/html,<title>later</title>moved" },
            }))
            .await;
            let navigated = response(&mut second, 6, Duration::from_secs(10)).await;
            assert!(navigated.get("error").is_none(), "remote navigate failed: {navigated}");
            let changed = wait_for_event(
                &mut second,
                "Target.targetInfoChanged",
                &later_page,
                Duration::from_secs(10),
            )
            .await;
            assert!(
                changed["params"]["targetInfo"]["url"]
                    .as_str()
                    .is_some_and(|url| url.contains("moved")),
                "navigation did not fan out: {changed}"
            );
            let frame_events = second
                .events
                .iter()
                .filter(|event| {
                    event["method"] == "Page.frameNavigated"
                        && event["params"]["frame"]["id"] == later_page
                })
                .count();
            assert_eq!(
                frame_events, 1,
                "remote navigation must not synthesize a duplicate frame event"
            );

            // History traversal and same-document navigation also emit real
            // page events from the owner; the observer must not duplicate them.
            command_session(&mut second, 7, &later_session, "Page.enable", json!({})).await;
            let frames_before = count_frames(&second, &later_page);
            command_session(
                &mut second,
                8,
                &later_session,
                "Page.navigate",
                json!({ "url": "data:text/html,<title>third</title>third" }),
            )
            .await;
            wait_for_target_url(&mut second, &later_page, "third", Duration::from_secs(10)).await;
            wait_for_event_count(
                &mut second,
                "Page.frameNavigated",
                Some(&later_page),
                frames_before + 1,
                Duration::from_secs(10),
            )
            .await;
            let frames_after_navigate = count_frames(&second, &later_page);
            assert_eq!(
                frames_after_navigate - frames_before,
                1,
                "remote navigation must deliver exactly one frame event"
            );

            command_session(
                &mut second,
                9,
                &later_session,
                "Page.navigateToHistoryEntry",
                json!({ "entryId": 1 }),
            )
            .await;
            let changed =
                wait_for_target_url(&mut second, &later_page, "moved", Duration::from_secs(10)).await;
            assert!(
                changed["params"]["targetInfo"]["url"]
                    .as_str()
                    .is_some_and(|url| url.contains("moved")),
                "history navigation did not fan out: {changed}"
            );
            wait_for_event_count(
                &mut second,
                "Page.frameNavigated",
                Some(&later_page),
                frames_after_navigate + 1,
                Duration::from_secs(10),
            )
            .await;
            assert_eq!(
                count_frames(&second, &later_page) - frames_after_navigate,
                1,
                "history navigation must deliver exactly one frame event"
            );

            let within_before = count_events(&second, "Page.navigatedWithinDocument");
            command_session(
                &mut second,
                10,
                &later_session,
                "Runtime.evaluate",
                json!({ "expression": "history.pushState({}, '', '#pushed')" }),
            )
            .await;
            let changed = wait_for_target_url(
                &mut second,
                &later_page,
                "#pushed",
                Duration::from_secs(10),
            )
            .await;
            assert!(
                changed["params"]["targetInfo"]["url"]
                    .as_str()
                    .is_some_and(|url| url.contains("#pushed")),
                "pushState did not fan out: {changed}"
            );
            wait_for_event_count(
                &mut second,
                "Page.navigatedWithinDocument",
                None,
                within_before + 1,
                Duration::from_secs(10),
            )
            .await;
            assert_eq!(
                count_events(&second, "Page.navigatedWithinDocument"),
                within_before + 1,
                "same-document navigation must report navigatedWithinDocument"
            );
            assert_eq!(
                count_frames(&second, &later_page),
                frames_after_navigate + 1,
                "same-document navigation must not report frameNavigated"
            );

            // A reload keeps the target URL, so it must fan out from the
            // loader change rather than from target metadata.
            let mut third = connect_browser(port).await;
            command(&mut third, 1, "Target.setDiscoverTargets", json!({ "discover": true })).await;
            command(
                &mut third,
                2,
                "Target.setAutoAttach",
                json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true }),
            )
            .await;
            let third_session = attached_session(&mut third, &later_page, Duration::from_secs(10)).await;
            command_session(&mut third, 3, &third_session, "Page.enable", json!({})).await;
            third.events.clear();
            let frames_before_reload = count_frames(&second, &later_page);
            command_session(&mut second, 12, &later_session, "Page.reload", json!({})).await;
            wait_for_event_count(
                &mut third,
                "Page.frameNavigated",
                Some(&later_page),
                1,
                Duration::from_secs(10),
            )
            .await;
            wait_for_event_count(
                &mut second,
                "Page.frameNavigated",
                Some(&later_page),
                frames_before_reload + 1,
                Duration::from_secs(10),
            )
            .await;
            assert_eq!(
                count_frames(&third, &later_page),
                1,
                "a third observer must receive exactly one frame for a reload"
            );
            assert_eq!(
                count_frames(&second, &later_page),
                frames_before_reload + 1,
                "the remote caller must not receive a duplicate reload frame"
            );

            let targets = command(&mut second, 11, "Target.getTargets", json!({})).await;
            let ids: Vec<&str> = targets["targetInfos"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|target| target["targetId"].as_str())
                .collect();
            for target in [&first_page, &second_page, &later_page] {
                assert!(ids.contains(&target.as_str()), "missing {target} in {ids:?}");
            }

            // Losing the owning connection must retract its pages from every
            // observer, not leave a page whose commands have nowhere to go.
            first.inner.close(None).await.unwrap();
            drop(first);
            wait_for_event(
                &mut second,
                "Target.targetDestroyed",
                &first_page,
                Duration::from_secs(30),
            )
            .await;
        })
        .await;
}
