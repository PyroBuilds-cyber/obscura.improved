//! `obscura fetch --user-agent` must override the browser UA on the wire.
//! Issue #993: sites such as Craigslist serve a non-hydrating JS shell to a
//! browser UA; callers need a supported way to request the server-rendered
//! document without abandoning the renderer.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

#[test]
fn fetch_sends_the_user_agent_override_to_the_origin() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture server");
    let address = listener.local_addr().unwrap();
    let (request_tx, request_rx) = std::sync::mpsc::channel();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept fetch request");
        let mut buffer = [0u8; 4096];
        let read = stream.read(&mut buffer).expect("read request");
        request_tx
            .send(String::from_utf8_lossy(&buffer[..read]).into_owned())
            .unwrap();
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 21\r\nConnection: close\r\n\r\n<p>user agent test</p>\n",
            )
            .expect("write response");
    });

    let output = Command::new(env!("CARGO_BIN_EXE_obscura"))
        .args([
            "fetch",
            &format!("http://{address}/"),
            "--user-agent",
            "obscura-test-agent/1.0",
            "--allow-private-network",
            "--quiet",
            "--timeout",
            "5",
        ])
        .output()
        .expect("run obscura fetch");
    assert!(
        output.status.success(),
        "fetch failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let request = request_rx.recv().expect("origin request");
    assert!(
        request
            .to_ascii_lowercase()
            .contains("user-agent: obscura-test-agent/1.0"),
        "origin did not receive the override: {request}"
    );
    server.join().unwrap();
}
