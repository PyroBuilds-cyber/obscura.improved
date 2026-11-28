use obscura_js::runtime::ObscuraJsRuntime;
use serde_json::json;

#[test]
fn svg_owner_and_viewport_links_expose_the_nearest_svg_ancestor() {
    let mut rt = ObscuraJsRuntime::new();
    rt.set_dom(obscura_dom::parse_html(
        "<svg id='root'><g id='group'><path id='path' d='M0 0 L1 1'></path></g></svg>",
    ));
    rt.run_page_init();
    assert_eq!(
        rt.evaluate(
            "(() => { const p = document.getElementById('path'); \
             return [p.ownerSVGElement && p.ownerSVGElement.id, \
                     p.viewportElement && p.viewportElement.id, \
                     document.getElementById('root').ownerSVGElement]; })()"
        )
        .unwrap(),
        json!(["root", "root", null])
    );
}
