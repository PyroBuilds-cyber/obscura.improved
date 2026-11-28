use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

fn spawn_rejecting_page() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind rejection fixture");
    let address = listener.local_addr().expect("fixture address").to_string();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut request = [0_u8; 2048];
            let _ = stream.read(&mut request);
            let body = "<!doctype html><title>reject</title><script>\
                        Promise.reject(new Error('controlled-unhandled-rejection'));\
                        </script>";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    format!("http://{address}")
}

/// #1655: `obscura fetch` used to exit successfully with no hint that the
/// page's async boot had thrown. The rejection must be on stderr, where the
/// existing console.error lines already go.
#[test]
fn fetch_reports_unhandled_rejection_on_stderr() {
    let url = spawn_rejecting_page();
    let output = Command::new(env!("CARGO_BIN_EXE_obscura"))
        .args([
            "fetch",
            "--allow-private-network",
            "--wait",
            "1",
            &url,
        ])
        .output()
        .expect("run obscura fetch");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stderr: {stderr}");
    assert!(
        stderr.contains("Uncaught (in promise) Error: controlled-unhandled-rejection"),
        "stderr: {stderr}"
    );
}
