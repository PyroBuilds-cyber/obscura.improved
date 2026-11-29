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
