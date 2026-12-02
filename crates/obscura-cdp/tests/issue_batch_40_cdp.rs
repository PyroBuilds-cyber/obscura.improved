//! Regressions for the 40-issue batch: NodeList subtype (#1539),
//! throwOnSideEffect (#1666), Profiler errors (#1527) and the /json/protocol
//! domain list (#1664), plus render-dependent input coverage (touch, range,
//! dialog and hit testing).

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

type Ws = tokio_tungstenite::WebSocketStream<
    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
>;

async fn call(ws: &mut Ws, id: u64, method: &str, params: Value,
    session: Option<&str>) -> Value {
    let mut command = json!({"id":id, "method":method, "params":params});
    if let Some(session) = session { command["sessionId"] = json!(session); }
    ws.send(Message::Text(command.to_string().into())).await.unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        let frame = tokio::time::timeout_at(deadline, ws.next()).await
            .unwrap_or_else(|_| panic!("timeout waiting for {method}"))
            .expect("connection closed").unwrap();
        let Message::Text(text) = frame else { continue };
        let reply: Value = serde_json::from_str(&text).unwrap();
        if reply["id"].as_u64() == Some(id) { return reply; }
    }
}

async fn evaluate(ws: &mut Ws, id: u64, expression: &str, session: &str,
    extra: Value) -> Value {
    let mut params = json!({"expression":expression, "returnByValue":true});
    if let Value::Object(extra) = extra {
        for (key, value) in extra { params[key.as_str()] = value; }
    }
    call(ws, id, "Runtime.evaluate", params, Some(session)).await
}

/// Start the CDP server on a free port, connect a browser-level socket and
/// create one about:blank target with its session id.
///
/// Must run inside a `LocalSet`: the server is spawned as a local task and
/// lives until the caller's `run_until` future completes.
async fn start_server() -> (Ws, u16, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    tokio::task::spawn_local(async move {
        obscura_cdp::server::start_with_host_and_security(
            port, "127.0.0.1", None, false, None, false, None).await.unwrap();
    });
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let (mut ws, _) = loop {
        match connect_async(format!("ws://127.0.0.1:{port}/devtools/browser")).await {
            Ok(connection) => break connection,
            Err(error) => {
                assert!(tokio::time::Instant::now() < deadline, "server did not start: {error}");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
    };
    let created = call(&mut ws, 1, "Target.createTarget", json!({"url":"about:blank"}), None).await;
    let target = created["result"]["targetId"].as_str().unwrap();
    let session = format!("{target}-session");
    (ws, port, session)
}

#[tokio::test(flavor = "current_thread")]
async fn issue_batch_40_cdp_regressions() {
    tokio::task::LocalSet::new().run_until(async {
        let (mut ws, port, session) = start_server().await;

        let list = evaluate(&mut ws, 2,
            "document.body.innerHTML='<a>one</a><a>two</a>'; document.querySelectorAll('a')",
            &session, json!({"returnByValue":false})).await;
        assert_eq!(list["result"]["result"]["subtype"], "array", "{list}");

        let side_effect = evaluate(&mut ws, 3,
            "globalThis.__sideEffectRan = 1; 42", &session,
            json!({"throwOnSideEffect":true})).await;
        assert!(side_effect.get("error").is_some(), "{side_effect}");
        let ran = evaluate(&mut ws, 4,
            "typeof globalThis.__sideEffectRan", &session, json!({})).await;
        assert_eq!(ran["result"]["result"]["value"], "undefined", "{ran}");

        let profiler = call(&mut ws, 5, "Profiler.start", json!({}), Some(&session)).await;
        assert!(profiler.get("error").is_some(), "{profiler}");

        let mut http = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let request = format!(
            "GET /json/protocol HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        );
        http.write_all(request.as_bytes()).await.unwrap();
        // The control plane closes a `Connection: close` response abruptly on
        // Windows; keep the bytes read before the reset.
        let mut response = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            match http.read(&mut buffer).await {
                Ok(0) => break,
                Ok(read) => response.extend_from_slice(&buffer[..read]),
                Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => break,
                Err(error) => panic!("protocol read failed: {error}"),
            }
        }
        let response = String::from_utf8_lossy(&response);
        assert!(response.contains("\"domains\""), "{response}");
        assert!(response.contains("\"Runtime\""), "{response}");
    }).await;
}

// The coverage below dispatches input into a rendered page and reads the
// resulting layout (dialog state, touch hit testing, a range thumb and
// z-ordered hit testing), so it needs the render feature.
#[cfg(feature = "render")]
#[tokio::test(flavor = "current_thread")]
async fn issue_batch_40_cdp_render_interactions() {
    tokio::task::LocalSet::new().run_until(async {
        let (mut ws, _, session) = start_server().await;

        let opened = evaluate(&mut ws, 6,
            "document.body.innerHTML='<dialog id=d>hi</dialog>';document.getElementById('d').showModal();JSON.stringify([document.getElementById('d').open,document.getElementById('d').matches(':modal')])",
            &session, json!({})).await;
        assert_eq!(opened["result"]["result"]["value"], "[true,true]", "{opened}");
        let escaped = call(&mut ws, 7, "Input.dispatchKeyEvent", json!({
            "type":"keyDown","key":"Escape","code":"Escape",
            "windowsVirtualKeyCode":27,"nativeVirtualKeyCode":27
        }), Some(&session)).await;
        assert!(escaped.get("error").is_none(), "{escaped}");
        let closed = evaluate(&mut ws, 8,
            "document.getElementById('d').open", &session, json!({})).await;
        assert_eq!(closed["result"]["result"]["value"], false, "{closed}");

        let touch_on = call(&mut ws, 9, "Emulation.setTouchEmulationEnabled",
            json!({"enabled":true,"maxTouchPoints":5}), Some(&session)).await;
        assert!(touch_on.get("error").is_none(), "{touch_on}");
        let coarse = evaluate(&mut ws, 10,
            "[matchMedia('(pointer:coarse)').matches,matchMedia('(any-pointer:coarse)').matches,matchMedia('(hover:none)').matches,matchMedia('(any-hover:none)').matches,navigator.maxTouchPoints].join(',')",
            &session, json!({})).await;
        assert_eq!(coarse["result"]["result"]["value"], "true,true,true,true,5", "{coarse}");
        let touch_off = call(&mut ws, 11, "Emulation.setTouchEmulationEnabled",
            json!({"enabled":false}), Some(&session)).await;
        assert!(touch_off.get("error").is_none(), "{touch_off}");
        let fine = evaluate(&mut ws, 12,
            "[matchMedia('(pointer:coarse)').matches,matchMedia('(hover:none)').matches,navigator.maxTouchPoints].join(',')",
            &session, json!({})).await;
        assert_eq!(fine["result"]["result"]["value"], "false,false,0", "{fine}");

        let ready = evaluate(&mut ws, 13,
            "document.body.innerHTML='<div id=t style=\"position:absolute;left:0;top:0;width:100px;height:100px\"></div>';window.__touchLog=[];['touchstart','touchmove','touchend'].forEach(function(t){document.getElementById('t').addEventListener(t,function(e){window.__touchLog.push([t,e.touches.length,e.changedTouches.length,e.changedTouches[0]&&e.changedTouches[0].clientX,e.changedTouches[0]&&e.changedTouches[0].clientY])})});'ok'",
            &session, json!({})).await;
        assert_eq!(ready["result"]["result"]["value"], "ok", "{ready}");
        let start = call(&mut ws, 14, "Input.dispatchTouchEvent", json!({
            "type":"touchStart","touchPoints":[{"x":10,"y":10,"id":1}]
        }), Some(&session)).await;
        assert!(start.get("error").is_none(), "{start}");
        let started = evaluate(&mut ws, 15,
            "JSON.stringify(window.__touchLog)", &session, json!({})).await;
        assert_eq!(started["result"]["result"]["value"],
            "[[\"touchstart\",1,1,10,10]]", "{started}");
        let end = call(&mut ws, 16, "Input.dispatchTouchEvent", json!({
            "type":"touchEnd","touchPoints":[{"x":10,"y":10,"id":1}]
        }), Some(&session)).await;
        assert!(end.get("error").is_none(), "{end}");
        let ended = evaluate(&mut ws, 17,
            "JSON.stringify(window.__touchLog)", &session, json!({})).await;
        assert_eq!(ended["result"]["result"]["value"],
            "[[\"touchstart\",1,1,10,10],[\"touchend\",0,1,10,10]]", "{ended}");

        let range = evaluate(&mut ws, 18,
            "document.body.innerHTML='<input id=r type=range min=0 max=100 value=50 style=\"position:absolute;left:0;top:0;width:200px;height:20px\">';window.__rangeEvents=0;var r=document.getElementById('r');r.addEventListener('input',function(){window.__rangeEvents++});r.addEventListener('change',function(){window.__rangeEvents++});'ok'",
            &session, json!({})).await;
        assert_eq!(range["result"]["result"]["value"], "ok", "{range}");
        let press = call(&mut ws, 19, "Input.dispatchMouseEvent", json!({
            "type":"mousePressed","x":150,"y":10,"button":"left","clickCount":1
        }), Some(&session)).await;
        assert!(press.get("error").is_none(), "{press}");
        let release = call(&mut ws, 20, "Input.dispatchMouseEvent", json!({
            "type":"mouseReleased","x":150,"y":10,"button":"left","clickCount":1
        }), Some(&session)).await;
        assert!(release.get("error").is_none(), "{release}");
        let changed = evaluate(&mut ws, 21,
            "document.getElementById('r').value + ',' + window.__rangeEvents",
            &session, json!({})).await;
        assert_eq!(changed["result"]["result"]["value"], "76,2", "{changed}");

        let z = evaluate(&mut ws, 22,
            "document.body.innerHTML='<div id=high style=\"position:absolute;left:0;top:0;width:50px;height:50px;z-index:10\"></div><div id=low style=\"position:absolute;left:0;top:0;width:50px;height:50px;z-index:1\"></div>';document.elementFromPoint(10,10).id",
            &session, json!({})).await;
        assert_eq!(z["result"]["result"]["value"], "high", "{z}");
    }).await;
}
