//! A floated percentage-width column with a percentage or pixel margin must
//! resolve both against the containing block, and a clearfix must contain the
//! float's height (#757).

#[cfg(feature = "render")]
#[test]
fn floated_percentage_width_and_margin_resolve_against_the_containing_block() {
    use obscura_js::runtime::ObscuraJsRuntime;

    let mut rt = ObscuraJsRuntime::new();
    rt.set_viewport(1700.0, 600.0);
    rt.set_dom(obscura_dom::parse_html(
        "<!doctype html><style>body{margin:0}\
         .row{width:1200px}\
         .row:after{content:\"\";display:table;clear:both}\
         .c1{float:left;width:83.33333333%}\
         .c2{float:left;width:83.33333333%;margin-left:8.33333333%}</style>\
         <div class=row><div class=c1><div style=\"width:370px\">1</div></div></div>\
         <div class=row><div class=c2><div style=\"width:370px\">2</div></div></div>",
    ));
    rt.run_page_init();

    let result = rt
        .evaluate(
            r#"
            const widths = [...document.querySelectorAll('.c1,.c2')].map(element =>
                Math.round(element.getBoundingClientRect().width));
            const heights = [...document.querySelectorAll('.row')].map(row =>
                row.getBoundingClientRect().height);
            return [widths, heights[0] > 0, heights[1] > 0];
            "#,
        )
        .unwrap();

    assert_eq!(
        result,
        serde_json::json!([[1000, 1000], true, true]),
        "both columns must be 83.333% of the 1200px row and both rows must contain the float"
    );
}
