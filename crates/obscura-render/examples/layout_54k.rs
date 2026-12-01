//! Reproducible #1433 large-document layout probe: 54,000 styled elements
//! (81,000 DOM nodes including text runs) under 1,213 class rules.
//!
//! Run with phase timings:
//! `cargo run --release -p obscura-render --features paint --example layout_54k`

use std::time::Instant;

use obscura_dom::tree_sink::parse_html;
use obscura_render::layout_dom;

fn main() {
    let mut html = String::with_capacity(4 << 20);
    html.push_str("<style>");
    for rule in 0..1213 {
        html.push_str(&format!(
            ".c{rule}{{color:#{:02x}{:02x}{:02x};padding:1px;margin:0 0 1px;line-height:1.2}}",
            rule % 256,
            (rule * 7) % 256,
            (rule * 13) % 256,
        ));
    }
    html.push_str("body{margin:8px} .row{display:block} span{display:inline}</style><body>");
    for row in 0..27_000 {
        html.push_str(&format!(
            "<div class=\"c{} row\"><span class=\"c{}\">row {row}</span></div>",
            row % 1213,
            (row * 17) % 1213,
        ));
    }
    html.push_str("</body>");

    let parse_started = Instant::now();
    let tree = parse_html(&html);
    eprintln!("parsed {} nodes in {:?}", tree.len(), parse_started.elapsed());

    for pass in 0..3 {
        let started = Instant::now();
        let layout = layout_dom(&tree, (1280.0, 720.0));
        eprintln!(
            "layout {pass}: {} rects in {:?}",
            layout.rects.len(),
            started.elapsed()
        );
        assert!(
            layout.rects.len() > 50_000,
            "layout {pass} produced only {} rects",
            layout.rects.len()
        );
    }
}
