//! scrollWidth/scrollHeight must include overflowing inline line boxes (#1521).

#[cfg(feature = "render")]
#[test]
fn scroll_size_counts_inline_content_overflow() {
    use obscura_js::runtime::ObscuraJsRuntime;
    use serde_json::json;

    let mut rt = ObscuraJsRuntime::new();
    rt.set_viewport(800.0, 600.0);
    rt.set_dom(obscura_dom::parse_html(
        r#"<!doctype html><style>
            body{margin:0;font:14px sans-serif}
            #a{width:100px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
            #b{width:100px;white-space:nowrap;overflow:hidden}
            #c{width:100px;white-space:nowrap}
            #v{height:40px;overflow:auto}
            #h{width:200px;overflow-x:auto}#h>div{width:500px;height:20px}
        </style>
        <div id="a">This text is far too long to fit</div>
        <div id="b">This text is far too long to fit</div>
        <div id="c">This text is far too long to fit</div>
        <div id="v">1<br>2<br>3<br>4<br>5<br>6</div>
        <div id="h"><div></div></div>"#,
    ));
    rt.run_page_init();

    let metrics = rt
        .evaluate(
            r#"
            const out = {};
            for (const id of ['a', 'b', 'c', 'v', 'h']) {
                const el = document.getElementById(id);
                out[id] = [el.scrollWidth, el.clientWidth, el.scrollHeight, el.clientHeight];
            }
            return out;
            "#,
        )
        .unwrap();

    let a = metrics["a"].as_array().unwrap();
    let b = metrics["b"].as_array().unwrap();
    let c = metrics["c"].as_array().unwrap();
    let v = metrics["v"].as_array().unwrap();
    assert!(a[0].as_f64().unwrap() > a[1].as_f64().unwrap(), "nowrap hidden: {a:?}");
    assert!(b[0].as_f64().unwrap() > b[1].as_f64().unwrap(), "nowrap hidden: {b:?}");
    assert!(c[0].as_f64().unwrap() > c[1].as_f64().unwrap(), "nowrap visible: {c:?}");
    assert!(v[2].as_f64().unwrap() > v[3].as_f64().unwrap(), "six lines: {v:?}");
    assert_eq!(metrics["h"], json!([500, 200, 20, 20]));
}
