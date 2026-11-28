//! A `display:none` floated sibling generates no box and must not contribute
//! its content width to an auto-width float that contains atomic inlines
//! (#764).

#[cfg(feature = "render")]
#[test]
fn hidden_float_does_not_widen_an_atomic_inline_float() {
    use obscura_js::runtime::ObscuraJsRuntime;

    let mut rt = ObscuraJsRuntime::new();
    rt.set_viewport(800.0, 600.0);
    rt.set_dom(obscura_dom::parse_html(
        "<!doctype html><style>body{margin:0;font:14px Arial,sans-serif}\
         .ib{display:inline-block;width:20px}</style>\
         <div id=t style=\"float:left\">\
         <a href=\"#\"><i class=ib></i>CMS<i class=ib></i></a>\
         <div style=\"display:none;float:left\">A much longer hidden string</div>\
         </div>",
    ));
    rt.run_page_init();

    let result = rt
        .evaluate(
            r#"
            const width = document.getElementById('t').getBoundingClientRect().width;
            return [width > 70 && width < 72, Math.round(width * 10) / 10];
            "#,
        )
        .unwrap();

    assert_eq!(
        result,
        serde_json::json!([true, 71]),
        "the hidden float must not add its text width to the visible float"
    );
}
