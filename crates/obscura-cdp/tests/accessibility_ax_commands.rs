// Issue #1663: getRootAXNode, getChildAXNodes and queryAXTree answered `{}`
// while getFullAXTree worked, so a client that walks the tree node by node saw
// an empty page.

use obscura_cdp::dispatch::{dispatch, CdpContext};
use obscura_cdp::types::CdpRequest;
use serde_json::{json, Value};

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
