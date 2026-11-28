//! The built-in UA stylesheet must cover HTML's text-level elements, not only
//! headings, paragraphs and links (#936).

#[cfg(feature = "render")]
#[test]
fn ua_stylesheet_covers_text_level_elements() {
    use obscura_js::runtime::ObscuraJsRuntime;

    let mut rt = ObscuraJsRuntime::new();
    rt.set_viewport(800.0, 600.0);
    rt.set_dom(obscura_dom::parse_html(
        "<!doctype html><body><div id=w>\
         <small id=small>s</small><big id=big>b</big>\
         <pre id=pre>p</pre>\
         <mark id=mark>m</mark>\
         <u id=u>u</u><ins id=ins>i</ins><s id=s>s</s><del id=del>d</del>\
         <blockquote id=quote>q</blockquote><figure id=figure>f</figure>\
         </div></body>",
    ));
    rt.run_page_init();

    let result = rt
        .evaluate(
            r#"
            const cs = id => getComputedStyle(document.getElementById(id));
            const px = id => Math.round(parseFloat(cs(id).fontSize) * 100) / 100;
            const isYellow = value => value === 'rgb(255, 255, 0)' || value === '#ffff00'
                || value === 'yellow';
            const isBlack = value => value === 'rgb(0, 0, 0)' || value === '#000000'
                || value === 'black';
            return [
                px('small'), px('big'),
                cs('pre').fontFamily.toLowerCase().includes('monospace'),
                isYellow(cs('mark').backgroundColor), isBlack(cs('mark').color),
                cs('u').textDecorationLine.includes('underline'),
                cs('ins').textDecorationLine.includes('underline'),
                cs('s').textDecorationLine.includes('line-through'),
                cs('del').textDecorationLine.includes('line-through'),
                parseFloat(cs('quote').marginLeft), parseFloat(cs('quote').marginTop),
                parseFloat(cs('figure').marginLeft), parseFloat(cs('figure').marginTop),
            ];
            "#,
        )
        .unwrap();

    assert_eq!(
        result,
        serde_json::json!([
            13.33, 19.2, true, true, true, true, true, true, true, 40, 16, 40, 16
        ])
    );
}
