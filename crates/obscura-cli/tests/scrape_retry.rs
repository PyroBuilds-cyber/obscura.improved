#![cfg(feature = "test-fault-injection")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

struct PageServer {
    address: String,
    stop: Arc<AtomicBool>,
    task: Option<thread::JoinHandle<()>>,
}

impl PageServer {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let task = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                if stopped.load(Ordering::Relaxed) || Instant::now() >= deadline {
                    return;
                }
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        let mut request = Vec::new();
                        let mut buffer = [0u8; 1024];
                        while !request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
                            let Ok(count) = stream.read(&mut buffer) else {
                                return;
                            };
                            if count == 0 {
                                return;
                            }
                            request.extend_from_slice(&buffer[..count]);
                        }
                        let body = b"<title>RetrySuccess</title><p>fresh worker</p>";
                        let response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(response.as_bytes());
                        let _ = stream.write_all(body);
                        return;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(error) => panic!("fixture accept failed: {error}"),
                }
            }
        });
        Self {
            address,
            stop,
            task: Some(task),
        }
    }

    fn url(&self) -> String {
        format!("http://{}/retry", self.address)
    }
}

impl Drop for PageServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(task) = self.task.take() {
            task.join().unwrap();
        }
    }
}

#[test]
fn transport_failure_retries_once_on_a_fresh_worker() {
    let server = PageServer::new();
    let marker = std::env::temp_dir().join(format!(
        "obscura-scrape-retry-{}-{}.marker",
        std::process::id(),
        server.address.replace(':', "-")
    ));
    let _ = std::fs::remove_file(&marker);

    let output = Command::new(env!("CARGO_BIN_EXE_obscura"))
        .args([
            "scrape",
            &server.url(),
            "--allow-private-network",
            "--concurrency",
            "1",
            "--timeout",
            "10",
            "--format",
            "json",
            "--quiet",
        ])
        .env("OBSCURA_ALLOW_PRIVATE_NETWORK", "1")
        .env("OBSCURA_WORKER_FAULT_TRANSPORT_ONCE", &marker)
        .env_remove("OBSCURA_PROXY")
        .output()
        .unwrap();

    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "scrape did not return JSON ({error}); status={:?}; stdout={}; stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    assert!(
        output.status.success(),
        "scrape failed; status={:?}; stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        marker.exists(),
        "the test fault did not run in the first worker"
    );
    assert_eq!(report["results"].as_array().unwrap().len(), 1);
    assert_eq!(report["results"][0]["title"], "RetrySuccess", "{report}");
    assert!(
        report["results"][0].get("error").is_none(),
        "retry returned an error: {report}"
    );

    let _ = std::fs::remove_file(marker);
}
