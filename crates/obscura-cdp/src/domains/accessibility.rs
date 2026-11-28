#[cfg(not(feature = "render"))]
use std::collections::HashMap;

use obscura_browser::accessibility::build_ax_nodes_with_styles;
use serde_json::{json, Value};

use crate::dispatch::CdpContext;

pub async fn handle(
    method: &str,
    params: &Value,
    ctx: &mut CdpContext,
    session_id: &Option<String>,
) -> Result<Value, String> {
    match method {
        "enable" | "disable" => Ok(json!({})),
        "getFullAXTree" => {
            let nodes = frame_ax_nodes(ctx, session_id, params)?;
            Ok(json!({"nodes": nodes}))
        }
        "getRootAXNode" => {
            let nodes = frame_ax_nodes(ctx, session_id, params)?;
            let node = nodes
                .iter()
                .find(|node| node.get("parentId").is_none())
                .cloned()
                .ok_or("No accessibility root node")?;
            Ok(json!({"node": node}))
        }
        "getChildAXNodes" => {
            let id = param_id(params).ok_or("id required")?;
            let nodes = frame_ax_nodes(ctx, session_id, params)?;
            if !nodes.iter().any(|node| node["nodeId"] == id) {
                return Err(format!("No accessibility node with id {id}"));
            }
            let children = nodes
                .iter()
                .filter(|node| node["parentId"] == id)
                .cloned()
                .collect::<Vec<_>>();
            Ok(json!({"nodes": children}))
        }
        "queryAXTree" => {
            let nodes = frame_ax_nodes(ctx, session_id, params)?;
            Ok(json!({"nodes": query_ax_tree(&nodes, params)}))
        }
        _ => Err(format!(
            "{method} is not supported by Obscura's Accessibility domain"
        )),
    }
}

fn frame_ax_nodes(
    ctx: &CdpContext,
    session_id: &Option<String>,
    _params: &Value,
) -> Result<Vec<Value>, String> {
    let page = ctx.get_session_page(session_id).ok_or("No page")?;
    #[cfg(feature = "render")]
    let styles = page.js.as_ref().map(|js| js.accessibility_styles()).unwrap_or_default();
    #[cfg(not(feature = "render"))]
    let styles = HashMap::new();
    Ok(page
        .with_dom(|dom| build_ax_nodes_with_styles(dom, &styles))
        .unwrap_or_default())
}

fn param_id(params: &Value) -> Option<String> {
    match params.get("id")? {
        Value::String(id) => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    }
}

/// The AX node for `nodeId`/`backendNodeId` and its descendants, or only the
/// nodes the caller asked for. Node ids are rebuilt per request, which is
/// stable while the document is unchanged.
fn query_ax_tree<'a>(nodes: &'a [Value], params: &Value) -> Vec<Value> {
    let root = params
        .get("nodeId")
        .or_else(|| params.get("backendNodeId"))
        .and_then(Value::as_u64);
    let scoped: Vec<&Value> = match root {
        Some(root) => {
            let Some(root_id) = nodes
                .iter()
                .find(|node| node["backendDOMNodeId"].as_u64() == Some(root))
                .and_then(|node| node["nodeId"].as_str())
            else {
                return Vec::new();
            };
            ax_subtree(nodes, root_id)
        }
        None => nodes.iter().collect(),
    };
    let name = params
        .get("accessibleName")
        .and_then(Value::as_str)
        .map(flat_whitespace);
    let role = params.get("role").and_then(Value::as_str);
    scoped
        .into_iter()
        .filter(|node| role.is_none_or(|role| node["role"]["value"] == role))
        .filter(|node| {
            name.as_deref().is_none_or(|name| {
                node["name"]["value"]
                    .as_str()
                    .is_some_and(|value| flat_whitespace(value) == name)
            })
        })
        .cloned()
        .collect()
}

fn ax_subtree<'a>(nodes: &'a [Value], root_id: &str) -> Vec<&'a Value> {
    let mut allowed = std::collections::HashSet::new();
    let mut pending = vec![root_id.to_string()];
    while let Some(id) = pending.pop() {
        if !allowed.insert(id.clone()) {
            continue;
        }
        if let Some(node) = nodes.iter().find(|node| node["nodeId"] == id) {
            if let Some(children) = node["childIds"].as_array() {
                pending.extend(
                    children
                        .iter()
                        .filter_map(|child| child.as_str().map(str::to_string)),
                );
            }
        }
    }
    nodes
        .iter()
        .filter(|node| node["nodeId"].as_str().is_some_and(|id| allowed.contains(id)))
        .collect()
}

fn flat_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}
