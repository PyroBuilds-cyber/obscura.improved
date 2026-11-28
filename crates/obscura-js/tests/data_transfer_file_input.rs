//! Playwright's in-memory setInputFiles builds a DataTransfer, adds a File and
//! assigns `input.files = dataTransfer.files` (#1406).

#[cfg(feature = "render")]
#[test]
fn data_transfer_populates_a_writable_file_input() {
    use obscura_js::runtime::ObscuraJsRuntime;

    let mut rt = ObscuraJsRuntime::new();
    rt.set_viewport(800.0, 600.0);
    rt.set_dom(obscura_dom::parse_html(
        "<!doctype html><input id=f type=file><input id=one type=file>",
    ));
    rt.run_page_init();

    let result = rt
        .evaluate(
            r#"
            const dt = new DataTransfer();
            dt.items.add(new File([new Uint8Array([1, 2, 3])], 'pixel.png', { type: 'image/png' }));
            dt.items.add('hello', 'text/plain');
            const input = document.getElementById('f');
            const one = document.getElementById('one');
            input.files = dt.files;
            one.files = dt.files;
            return [
                dt.items.length, dt.files.length,
                input.files.length, input.files[0].name, input.files[0].type,
                input.files[0].size, one.files.length,
                dt.getData('text/plain'), dt.types.includes('Files')
            ];
            "#,
        )
        .unwrap();

    assert_eq!(
        result,
        serde_json::json!([2, 1, 1, "pixel.png", "image/png", 3, 1, "hello", true]),
        "DataTransfer files must be assignable to a file input"
    );
}
