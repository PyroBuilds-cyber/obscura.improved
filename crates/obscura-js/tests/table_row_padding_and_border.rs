//! Table row heights must include each cell's block-end padding and border,
//! and must measure mixed inline/block content to its deepest child (#1448).

#[cfg(feature = "render")]
#[test]
fn table_rows_include_cell_padding_border_and_mixed_content() {
    use obscura_js::runtime::ObscuraJsRuntime;

    let mut rt = ObscuraJsRuntime::new();
    rt.set_viewport(800.0, 600.0);
    rt.set_dom(obscura_dom::parse_html(
        "<!doctype html><style>\
         table{border-spacing:0;font:14px Arial;line-height:16px}\
         td{padding:8px}\
         .small{font-size:10px;line-height:11px}</style>\
         <table id=bordered>\
         <tr><td style=\"border-bottom:1px solid #ccc\">A</td></tr>\
         <tr><td style=\"border-bottom:1px solid #ccc\">B</td></tr>\
         </table>\
         <table id=mixed><tr><td><span>A</span><div class=small>small</div></td></tr></table>\
         <table id=blocks><tr><td><div>A</div><div class=small>small</div></td></tr></table>",
    ));
    rt.run_page_init();

    let result = rt
        .evaluate(
            r#"
            const heights = id => Array.from(
                document.querySelectorAll('#' + id + ' tr'),
                row => row.getBoundingClientRect().height,
            );
            return [heights('bordered'), heights('mixed'), heights('blocks')];
            "#,
        )
        .unwrap();

    assert_eq!(
        result,
        serde_json::json!([[33, 33], [43], [43]]),
        "rows must include bottom padding/border and mixed content depth"
    );
}
