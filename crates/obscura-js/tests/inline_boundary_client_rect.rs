//! A flattened inline wrapper still has a CSSOM border box. Beside an atomic
//! inline (input/button/replaced), its `getBoundingClientRect()` must describe
//! its rendered text rather than 0x0 (#722).

#[cfg(feature = "render")]
#[test]
fn flattened_inline_wrapper_has_client_geometry_beside_an_atomic_inline() {
    use obscura_js::runtime::ObscuraJsRuntime;

    let mut rt = ObscuraJsRuntime::new();
    rt.set_viewport(800.0, 600.0);
    rt.set_dom(obscura_dom::parse_html(
        "<!doctype html><div><label id=l>toggle</label><input type=checkbox></div>\
         <div><span id=s>standalone</span></div>",
    ));
    rt.run_page_init();

    let result = rt
        .evaluate(
            r#"
            const label = document.getElementById('l').getBoundingClientRect();
            const span = document.getElementById('s').getBoundingClientRect();
            return [
                label.width > 30, label.height > 10,
                span.width > 30, span.height > 10,
            ];
            "#,
        )
        .unwrap();

    assert_eq!(
        result,
        serde_json::json!([true, true, true, true]),
        "flattened inline wrappers must report their rendered box, not 0x0"
    );
}
