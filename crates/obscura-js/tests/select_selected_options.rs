use obscura_js::runtime::ObscuraJsRuntime;
use serde_json::json;

fn selected_values(select_id: &str) -> serde_json::Value {
    let mut rt = ObscuraJsRuntime::new();
    rt.set_dom(obscura_dom::parse_html(&format!(
        "<select id='single'><option value='a'>A</option><option value='b' selected>B</option></select>\
         <select id='implicit'><option value='c'>C</option><option value='d'>D</option></select>\
         <select id='multi' multiple><option value='e' selected>E</option><option value='f'>F</option><option value='g' selected>G</option></select>"
    )));
    rt.run_page_init();
    rt.evaluate(&format!(
        "(() => {{ const s = document.getElementById('{select_id}'); \
         return [s.selectedOptions.length, Array.from(s.selectedOptions).map(o => o.value)]; }})()"
    ))
    .unwrap()
}

#[test]
fn selected_options_exposes_explicit_selection() {
    assert_eq!(selected_values("single"), json!([1, ["b"]]));
}

#[test]
fn selected_options_applies_single_select_first_option_default() {
    assert_eq!(selected_values("implicit"), json!([1, ["c"]]));
}

#[test]
fn selected_options_exposes_every_selected_multiple_option() {
    assert_eq!(selected_values("multi"), json!([2, ["e", "g"]]));
}
