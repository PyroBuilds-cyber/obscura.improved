use obscura_dom::tree_sink::parse_html;
use obscura_render::{layout_dom, VerticalAlign};

#[test]
fn inline_vertical_align_keywords_and_offsets_parse() {
    let tree = parse_html(
        r#"<style>html,body{margin:0}.box{display:inline-block;font:20px/24px monospace}</style>
        <div id="sub" class="box"><span style="vertical-align:sub">x</span></div>
        <div id="super" class="box"><span style="vertical-align:super">x</span></div>
        <div id="top" class="box"><span style="vertical-align:text-top">x</span></div>
        <div id="bottom" class="box"><span style="vertical-align:text-bottom">x</span></div>
        <div id="length" class="box"><span style="vertical-align:10px">x</span></div>
        <div id="percent" class="box"><span style="vertical-align:50%">x</span></div>"#,
    );
    let layout = layout_dom(&tree, (800.0, 300.0));
    let align = |id: &str| {
        let box_id = tree.get_element_by_id(id).unwrap();
        let span = tree.children(box_id).into_iter().next().expect("span child");
        layout.styles[&span].vertical_align
    };
    assert_eq!(align("sub"), Some(VerticalAlign::Sub));
    assert_eq!(align("super"), Some(VerticalAlign::Super));
    assert_eq!(align("top"), Some(VerticalAlign::TextTop));
    assert_eq!(align("bottom"), Some(VerticalAlign::TextBottom));
    assert_eq!(align("length"), Some(VerticalAlign::Length(10.0)));
    assert_eq!(align("percent"), Some(VerticalAlign::Percent(0.5)));
}

#[test]
fn mixed_text_and_atomic_line_reserves_the_strut_descent() {
    let tree = parse_html(
        r#"<style>html,body{margin:0;font-family:monospace;font-size:16px}</style>
        <div id="row">x<img width="40" height="40"></div>"#,
    );
    let layout = layout_dom(&tree, (800.0, 200.0));
    let row = layout.rects[&tree.get_element_by_id("row").unwrap()];
    assert!(
        row.height >= 44.0,
        "text plus a 40px image lost the text descent: {row:?}"
    );
}

#[test]
fn atomic_images_apply_vertical_align_offsets() {
    let tree = parse_html(
        r#"<style>html,body{margin:0;font-family:monospace;font-size:16px}</style>
        <div id="base"><img id="base-i" width="10" height="10"><img width="40" height="40"></div>
        <div id="super"><img id="super-i" width="10" height="10" style="vertical-align:super"><img width="40" height="40"></div>
        <div id="sub"><img id="sub-i" width="10" height="10" style="vertical-align:sub"><img width="40" height="40"></div>
        <div id="len"><img id="len-i" width="10" height="10" style="vertical-align:10px"><img width="40" height="40"></div>
        <div id="neglen"><img id="neglen-i" width="10" height="10" style="vertical-align:-10px"><img width="40" height="40"></div>
        <div id="pct"><img id="pct-i" width="10" height="10" style="vertical-align:50%"><img width="40" height="40"></div>
        <div id="top"><img id="top-i" width="10" height="10" style="vertical-align:top"><img width="40" height="40"></div>
        <div id="bottom"><img id="bottom-i" width="10" height="10" style="vertical-align:bottom"><img width="40" height="40"></div>
        <div id="middle"><img id="middle-i" width="10" height="10" style="vertical-align:middle"><img width="40" height="40"></div>
        <div id="texttop"><img id="texttop-i" width="10" height="10" style="vertical-align:text-top"><img width="40" height="40"></div>
        <div id="textbottom"><img id="textbottom-i" width="10" height="10" style="vertical-align:text-bottom"><img width="40" height="40"></div>"#,
    );
    let layout = layout_dom(&tree, (800.0, 600.0));
    let probe = |row: &str, image: &str| {
        let row = layout.rects[&tree.get_element_by_id(row).unwrap()];
        let image = layout.rects[&tree.get_element_by_id(image).unwrap()];
        ((image.y - row.y).round(), row.height.round())
    };
    assert_eq!(probe("base", "base-i"), (30.0, 40.0));
    assert_eq!(probe("super", "super-i"), (24.0, 40.0));
    assert_eq!(probe("sub", "sub-i"), (34.0, 44.0));
    assert_eq!(probe("len", "len-i"), (20.0, 40.0));
    assert_eq!(probe("neglen", "neglen-i"), (40.0, 50.0));
    assert_eq!(probe("pct", "pct-i"), (21.0, 40.0));
    assert_eq!(probe("top", "top-i"), (0.0, 40.0));
    assert_eq!(probe("bottom", "bottom-i"), (30.0, 40.0));
    assert_eq!(probe("middle", "middle-i"), (31.0, 41.0));
    let (text_top, text_top_h) = probe("texttop", "texttop-i");
    assert!(text_top < 30.0 && text_top > 20.0, "text-top y={text_top}");
    assert_eq!(text_top_h, 40.0);
    let (text_bottom, text_bottom_h) = probe("textbottom", "textbottom-i");
    assert!(text_bottom > 30.0, "text-bottom y={text_bottom}");
    assert!(text_bottom_h >= 44.0, "text-bottom line={text_bottom_h}");
}

#[test]
fn shifted_text_grows_the_inline_block_line_box() {
    let tree = parse_html(
        r#"<style>html,body{margin:0}.box{display:inline-block;font:20px/24px monospace}</style>
        <div id="plain" class="box"><span>x</span><span>y</span></div>
        <div id="super" class="box"><span>x</span><span style="vertical-align:super">y</span></div>
        <div id="sub" class="box"><span>x</span><span style="vertical-align:sub">y</span></div>
        <div id="length" class="box"><span>x</span><span style="vertical-align:-10px">y</span></div>
        <div id="percent" class="box"><span>x</span><span style="vertical-align:50%">y</span></div>
        <div id="ua-super" class="box"><span>x</span><sup>y</sup></div>
        <div id="ua-sub" class="box"><span>x</span><sub>y</sub></div>"#,
    );
    let layout = layout_dom(&tree, (800.0, 300.0));
    let height = |id: &str| layout.rects[&tree.get_element_by_id(id).unwrap()].height;
    let plain = height("plain");
    assert!(
        height("super") > plain + 4.0,
        "super text did not grow its line box: plain={plain} super={}",
        height("super")
    );
    assert!(
        height("sub") > plain + 2.0,
        "sub text did not grow its line box: plain={plain} sub={}",
        height("sub")
    );
    assert!(
        height("length") > plain + 4.0,
        "negative length did not grow its line box: plain={plain} length={}",
        height("length")
    );
    assert!(
        height("percent") > plain + 4.0,
        "percentage did not grow its line box: plain={plain} percent={}",
        height("percent")
    );
    assert!(
        height("ua-super") > plain + 3.0,
        "UA sup did not grow its line box: plain={plain} sup={}",
        height("ua-super")
    );
    assert!(
        height("ua-sub") > plain + 2.0,
        "UA sub did not grow its line box: plain={plain} sub={}",
        height("ua-sub")
    );
}
