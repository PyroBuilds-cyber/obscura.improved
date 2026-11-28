//! getComputedStyle must answer with CSS initial values instead of an empty
//! string, and internal table layout must not leak into CSSOM (#771).

#[cfg(feature = "render")]
#[test]
fn computed_style_returns_initial_values_and_hides_table_internals() {
    use obscura_js::runtime::ObscuraJsRuntime;
    use serde_json::json;

    let mut rt = ObscuraJsRuntime::new();
    rt.set_viewport(800.0, 600.0);
    rt.set_dom(obscura_dom::parse_html(
        "<!doctype html><table><tr><td>cell</td></tr></table><div id=d>plain</div>",
    ));
    rt.run_page_init();

    let result = rt
        .evaluate(
            r#"
            const d = getComputedStyle(document.getElementById('d'));
            const table = getComputedStyle(document.querySelector('table'));
            const cell = getComputedStyle(document.querySelector('td'));
            return [
                d.backgroundImage, d.backgroundSize, d.backgroundPosition, d.backgroundRepeat,
                d.fontStyle, d.wordSpacing, d.textDecoration, d.textDecorationLine, d.textIndent,
                d.listStylePosition, d.borderSpacing, d.captionSide, d.alignSelf,
                d.flexGrow, d.flexShrink, d.flexBasis, d.gridColumn, d.gridRow,
                d.transitionProperty, d.transitionDuration, d.animationName, d.animationDuration,
                d.animationIterationCount, d.animationTimingFunction, d.userSelect, d.boxShadow,
                d.textShadow, d.content, d.order, d.objectFit, d.resize, d.appearance, d.filter,
                d.mixBlendMode, d.direction, d.unicodeBidi, d.isolation, d.contain,
                d.aspectRatio, d.zoom,
                table.display, table.flexDirection, table.alignItems,
                cell.display, cell.flexDirection, cell.alignItems,
                d.minHeight, d.outlineWidth
            ];
            "#,
        )
        .unwrap();

    assert_eq!(
        result,
        json!([
            "none", "auto", "0% 0%", "repeat",
            "normal", "0px", "none", "none", "0px",
            "outside", "0px", "top", "auto",
            "0", "1", "auto", "auto", "auto",
            "all", "0s", "none", "0s",
            "1", "ease", "auto", "none",
            "none", "normal", "0", "fill", "none", "none", "none",
            "normal", "ltr", "isolate", "auto", "none",
            "auto", "1",
            "table", "row", "normal",
            "table-cell", "row", "normal",
            "0px", "3px"
        ])
    );
}
