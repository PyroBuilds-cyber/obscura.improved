// Issue #1663: getRootAXNode, getChildAXNodes and queryAXTree answered `{}`
// while getFullAXTree worked, so a client that walks the tree node by node saw
// an empty page.

use obscura_cdp::dispatch::{dispatch, CdpContext};
use obscura_cdp::types::CdpRequest;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn cdp(ctx: &mut CdpContext, method: &str, params: Value) -> Value {
    let response = dispatch(
        &CdpRequest {
            id: 1,
            method: method.to_string(),
            params,
            session_id: Some("ax-session".to_string()),
        },
        ctx,
    )
    .await;
    assert!(response.error.is_none(), "{method}: {:?}", response.error);
    response.result.unwrap()
}

async fn cdp_error(ctx: &mut CdpContext, method: &str, params: Value) -> String {
    let response = dispatch(
        &CdpRequest {
            id: 1,
            method: method.to_string(),
            params,
            session_id: Some("ax-session".to_string()),
        },
        ctx,
    )
    .await;
    response.error.expect("request should fail").message
}

async fn setup(html: &str) -> CdpContext {
    let mut ctx = CdpContext::new();
    let page = ctx.create_page();
    ctx.sessions.insert("ax-session".to_string(), page);
    cdp(&mut ctx, "Page.navigate", json!({"url": "about:blank"})).await;
    cdp(
        &mut ctx,
        "Runtime.evaluate",
        json!({
            "expression": format!("document.body.innerHTML = {}", serde_json::to_string(html).unwrap()),
            "returnByValue": true
        }),
    )
    .await;
    ctx
}

#[tokio::test(flavor = "current_thread")]
async fn ax_lookup_commands_answer_from_the_live_tree() {
    let mut ctx = setup("<h1>Orders</h1><button>Apply</button>").await;
    let full = cdp(&mut ctx, "Accessibility.getFullAXTree", json!({})).await;
    let nodes = full["nodes"].as_array().unwrap();

    let root = cdp(&mut ctx, "Accessibility.getRootAXNode", json!({})).await;
    let root = &root["node"];
    assert_eq!(root["role"]["value"], "RootWebArea", "{root}");
    assert_eq!(root["nodeId"], nodes[0]["nodeId"]);

    let children = cdp(
        &mut ctx,
        "Accessibility.getChildAXNodes",
        json!({"id": root["nodeId"]}),
    )
    .await;
    let children = children["nodes"].as_array().unwrap();
    assert!(!children.is_empty(), "root has no child nodes");
    assert!(children
        .iter()
        .all(|child| child["parentId"] == root["nodeId"]));

    let document = cdp(&mut ctx, "DOM.getDocument", json!({})).await;
    let found = cdp(
        &mut ctx,
        "Accessibility.queryAXTree",
        json!({"nodeId": document["root"]["nodeId"], "accessibleName": "Apply"}),
    )
    .await;
    let found = found["nodes"].as_array().unwrap();
    assert!(found
        .iter()
        .any(|node| node["role"]["value"] == "button" && node["name"]["value"] == "Apply"),
        "{found:?}");

    let headings = cdp(
        &mut ctx,
        "Accessibility.queryAXTree",
        json!({"role": "heading"}),
    )
    .await;
    let headings = headings["nodes"].as_array().unwrap();
    assert_eq!(headings.len(), 1, "{headings:?}");
    assert_eq!(headings[0]["name"]["value"], "Orders");

    let missing = cdp_error(
        &mut ctx,
        "Accessibility.getChildAXNodes",
        json!({"id": "999"}),
    )
    .await;
    assert!(missing.contains("999"), "{missing}");

    let unsupported = cdp_error(&mut ctx, "Accessibility.getPartialAXTree", json!({})).await;
    assert!(unsupported.contains("not supported"), "{unsupported}");
}

async fn setup_url(url: &str) -> CdpContext {
    let mut ctx = CdpContext::new();
    let page = ctx.create_page();
    ctx.sessions.insert("ax-session".to_string(), page);
    cdp(
        &mut ctx,
        "Page.navigate",
        json!({"url": url, "waitUntil": "load"}),
    )
    .await;
    cdp(&mut ctx, "Runtime.evaluate", json!({"expression": "1"})).await;
    ctx
}

async fn serve_widget() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buffer = [0u8; 2048];
                let read = socket.read(&mut buffer).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]);
                let body = if request.starts_with("GET /widget ") {
                    "<!doctype html><label for=message>Message</label><input id=message><button>Send request</button>"
                } else {
                    "<!doctype html><h1>Support</h1><iframe title=\"Support request form\" src=\"/widget\"></iframe>"
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    format!("http://{address}/")
}

// Issue #1667: the AX tree walked only light children, so an open shadow
// root's controls never appeared under their host.
#[tokio::test(flavor = "current_thread")]
async fn full_ax_tree_includes_open_shadow_roots() {
    let mut ctx = setup("<x-coupon id=coupon></x-coupon>").await;
    cdp(
        &mut ctx,
        "Runtime.evaluate",
        json!({
            "expression": r#"(() => {
                const host = document.getElementById('coupon');
                host.attachShadow({ mode: 'open' }).innerHTML =
                    '<label>Coupon code <input></label><button>Apply coupon</button>';
            })()"#,
        }),
    )
    .await;

    let tree = cdp(&mut ctx, "Accessibility.getFullAXTree", json!({})).await;
    let nodes = tree["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|node| node["role"]["value"] == "button"
        && node["name"]["value"] == "Apply coupon"), "{tree}");
    assert!(nodes.iter().any(|node| node["role"]["value"] == "textbox"
        && node["name"]["value"] == "Coupon code"), "{tree}");

    let document = cdp(&mut ctx, "DOM.getDocument", json!({})).await;
    let host = cdp(
        &mut ctx,
        "DOM.querySelector",
        json!({"nodeId": document["root"]["nodeId"], "selector": "x-coupon"}),
    )
    .await;
    let host_node = nodes
        .iter()
        .find(|node| node["backendDOMNodeId"] == host["nodeId"])
        .expect("shadow host is in the AX tree");
    let button = nodes
        .iter()
        .find(|node| {
            node["role"]["value"] == "button" && node["name"]["value"] == "Apply coupon"
        })
        .unwrap();
    assert_eq!(button["parentId"], host_node["nodeId"], "{tree}");

    let queried = cdp(
        &mut ctx,
        "Accessibility.queryAXTree",
        json!({"accessibleName": "Apply coupon"}),
    )
    .await;
    assert!(queried["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|node| node["role"]["value"] == "button"), "{queried}");
}

// Issue #1667: a frame's document is another DomTree and getFullAXTree never
// read frameId, so it returned the top document for every frame.
#[tokio::test(flavor = "current_thread")]
async fn full_ax_tree_honours_the_requested_frame() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let url = serve_widget().await;
    let mut ctx = setup_url(&url).await;
    let frames = cdp(&mut ctx, "Page.getFrameTree", json!({})).await;
    let child_id = frames["frameTree"]["childFrames"][0]["frame"]["id"]
        .as_str()
        .expect("no child frame")
        .to_string();

    let main = cdp(&mut ctx, "Accessibility.getFullAXTree", json!({})).await;
    let main_nodes = main["nodes"].as_array().unwrap();
    assert!(
        main_nodes.iter().any(|node| node["role"]["value"] == "Iframe"
            && node["name"]["value"] == "Support request form"),
        "{main}"
    );
    assert!(
        !main_nodes
            .iter()
            .any(|node| node["name"]["value"] == "Message"),
        "the top document tree must not include the child document: {main}"
    );

    let child = cdp(
        &mut ctx,
        "Accessibility.getFullAXTree",
        json!({"frameId": child_id.clone()}),
    )
    .await;
    let child_nodes = child["nodes"].as_array().unwrap();
    assert!(
        child_nodes.iter().any(|node| node["role"]["value"] == "textbox"
            && node["name"]["value"] == "Message"),
        "{child}"
    );
    assert!(
        child_nodes.iter().any(|node| node["role"]["value"] == "button"
            && node["name"]["value"] == "Send request"),
        "{child}"
    );
    assert!(child_nodes.iter().all(|node| node["frameId"] == child_id), "{child}");
    assert!(
        !child_nodes
            .iter()
            .any(|node| node["name"]["value"] == "Support"),
        "the child tree must be the frame's own document: {child}"
    );

    let root = cdp(
        &mut ctx,
        "Accessibility.getRootAXNode",
        json!({"frameId": child_id.clone()}),
    )
    .await;
    assert_eq!(root["node"]["role"]["value"], "RootWebArea");
    assert_eq!(root["node"]["frameId"], child_id);

    let unknown = cdp_error(
        &mut ctx,
        "Accessibility.getRootAXNode",
        json!({"frameId": "missing-frame"}),
    )
    .await;
    assert!(unknown.contains("No frame with given id"), "{unknown}");
}
