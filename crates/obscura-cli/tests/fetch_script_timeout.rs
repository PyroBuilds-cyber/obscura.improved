use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::time::{Duration, Instant};

fn spawn_blocking_page() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind blocking fixture");
    let address = listener.local_addr().expect("fixture address").to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = [0_u8; 4096];
            let _ = stream.read(&mut request);
            let body = "<!doctype html><title>spin</title><script>while(true){}</script>";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    format!("http://{address}")
}

/// #1696: `--timeout` must bound script execution, not only the network. A
/// blocking inline script used to run into the process hard backstop (about
/// `--timeout` + `--wait` + 10s). It must now be terminated at the navigation
/// deadline and exit with the documented timeout code.
#[test]
fn fetch_timeout_terminates_a_blocking_script() {
    let url = spawn_blocking_page();
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_obscura"))
        .args([
            "fetch",
            "--allow-private-network",
            "--timeout",
            "2",
            &url,
        ])
        .output()
        .expect("run obscura fetch");
    let elapsed = started.elapsed();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        output.status.code(),
        Some(124),
        "expected the timeout exit code, stderr: {stderr}"
    );
    assert!(
        stderr.contains("timeout after 2s; script execution terminated"),
        "stderr: {stderr}"
    );
    assert!(
        elapsed < Duration::from_secs(15),
        "blocking script outlived --timeout: {elapsed:?}; stderr: {stderr}"
    );
}
