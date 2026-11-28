//! `obscura fetch --eval` must adopt a returned promise, not serialize the
//! pending Promise. Issue #1627: the one-shot fetch path used the synchronous
//! evaluator, so `--eval "Promise.resolve(42)"` printed `{}` even though the
//! worker path had been fixed by #697.

use std::process::Command;

fn fetch_eval(expression: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_obscura"))
        .args([
            "fetch",
            "data:text/html,<p>promise</p>",
            "--eval",
            expression,
            "--quiet",
            "--timeout",
            "5",
        ])
        .output()
        .expect("run obscura fetch")
}

#[test]
fn fetch_eval_awaits_a_returned_promise() {
    let output = fetch_eval("Promise.resolve(42)");
    assert!(
        output.status.success(),
        "fetch failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        printed.trim().parse::<f64>().ok(),
        Some(42.0),
        "a resolved promise must be printed after it settles, not as {{}}: {printed:?}"
    );
}

#[test]
fn fetch_eval_awaits_an_async_iife() {
    let output = fetch_eval("(async () => await Promise.resolve('settled'))()");
    assert!(
        output.status.success(),
        "fetch failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "settled",
        "async work must finish before the eval value is serialized"
    );
}
