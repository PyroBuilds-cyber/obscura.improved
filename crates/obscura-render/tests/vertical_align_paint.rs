#![cfg(feature = "paint")]

use obscura_dom::parse_html;
use obscura_render::paint_dom;

fn first_ink_row(align: &str) -> usize {
    let tree = parse_html(&format!(
        "<style>html,body{{margin:0}}#t{{font:40px/48px monospace;color:black}}</style>\
         <div id=t><span style=\"vertical-align:{align}\">X</span></div>"
    ));
    let pixmap = paint_dom(&tree, (120.0, 120.0), None).unwrap();
    pixmap
        .pixels()
        .chunks(pixmap.width() as usize)
        .position(|row| {
            row.iter()
                .any(|pixel| pixel.alpha() > 0 && pixel.red() < 100 && pixel.green() < 100)
        })
        .expect("glyph ink")
}

#[test]
fn super_and_sub_offsets_move_painted_glyphs() {
    let baseline = first_ink_row("baseline");
    let super_row = first_ink_row("super");
    let sub_row = first_ink_row("sub");
    let positive_length = first_ink_row("10px");
    let negative_length = first_ink_row("-10px");
    assert!(
        super_row + 5 < baseline,
        "super glyph did not rise: baseline={baseline} super={super_row}"
    );
    assert!(
        sub_row > baseline + 4,
        "sub glyph did not descend: baseline={baseline} sub={sub_row}"
    );
    assert!(
        positive_length + 5 < baseline,
        "positive length did not rise: baseline={baseline} length={positive_length}"
    );
    assert!(
        negative_length > baseline + 4,
        "negative length did not descend: baseline={baseline} length={negative_length}"
    );
}
