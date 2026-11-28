//! Regressions for the 40-issue batch: geolocation permission (#1207), file
//! input value (#1416), FormData Request bodies (#1555), sendBeacon (#1581)
//! and rendered RTL layout (#1625).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

fn data_url(html: &str) -> String {
    let mut url = String::from("data:text/html,");
    for byte in html.bytes() {
        if byte.is_ascii_alphanumeric() {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

fn fetch_eval(html: &str, expression: &str) -> Output {
    let url = data_url(html);
    Command::new(env!("CARGO_BIN_EXE_obscura"))
        .args([
            "fetch",
            url.as_str(),
            "--eval",
            expression,
            "--quiet",
            "--timeout",
            "10",
            "--allow-private-network",
        ])
        .output()
        .expect("run obscura fetch")
}

fn eval_stdout(html: &str, expression: &str) -> String {
    let output = fetch_eval(html, expression);
    assert!(
        output.status.success(),
        "fetch failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn number_field(json: &str, key: &str) -> f64 {
    let needle = format!("\"{key}\":");
    let start = json.find(&needle).unwrap_or_else(|| panic!("missing {key}: {json}")) + needle.len();
    let rest = &json[start..];
    let end = rest.find(|c: char| c == ',' || c == '}').unwrap_or(rest.len());
    rest[..end].trim().parse().unwrap_or_else(|_| panic!("bad {key}: {json}"))
}

#[test]
fn geolocation_permission_matches_the_position_result() {
    let value = eval_stdout(
        "<p>geo</p>",
        "(async()=>{const p=await navigator.permissions.query({name:'geolocation'});return p.state})()",
    );
    assert_eq!(value, "granted");
}

#[test]
fn file_input_rejects_nonempty_value_and_reads_the_file_list() {
    let value = eval_stdout(
        "<input id=f type=file>",
        "(function(){var f=document.getElementById('f');var r='';try{f.value='abc'}catch(e){r=e.name}return JSON.stringify({r:r,v:f.value,n:f.files.length})})()",
    );
    assert!(value.contains("\"r\":\"InvalidStateError\""), "{value}");
    assert!(value.contains("\"v\":\"\""), "{value}");
    assert!(value.contains("\"n\":0"), "{value}");
}

#[test]
fn request_serializes_a_formdata_body_with_its_boundary() {
    let value = eval_stdout(
        "<p>formdata</p>",
        "(async()=>{var f=new FormData();f.append('k','v');var r=new Request('http://example.test/x',{method:'POST',body:f});var b=await r.text();var pr=await new Request('http://example.test/x',{method:'POST',body:f}).formData();var p=[...pr.entries()].map(e=>e[0]+'='+e[1]).join(',');var ur=await new Request('http://example.test/x',{method:'POST',body:new URLSearchParams('a=1')}).formData();var u=[...ur.entries()].map(e=>e[0]+'='+e[1]).join(',');return JSON.stringify({b:b.indexOf('name=\"k\"')>=0,t:r.headers.get('content-type'),p:p,u:u})})()",
    );
    assert!(value.contains("\"b\":true"), "{value}");
    assert!(value.contains("multipart/form-data; boundary="), "{value}");
    assert!(value.contains("\"p\":\"k=v\""), "{value}");
    assert!(value.contains("\"u\":\"a=1\""), "{value}");
}

fn capture_beacon(expression: impl FnOnce(std::net::SocketAddr) -> String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind beacon listener");
    listener.set_nonblocking(true).expect("nonblocking listener");
    let address = listener.local_addr().expect("listener address");
    let receiver = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
                    std::thread::sleep(Duration::from_millis(100));
                    let mut buffer = [0u8; 4096];
                    let read = stream.read(&mut buffer).unwrap_or(0);
                    let request = String::from_utf8_lossy(&buffer[..read]).to_string();
                    stream
                        .write_all(
                            b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        )
                        .ok();
                    return request;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "beacon never arrived");
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("beacon accept failed: {error}"),
            }
        }
    });

    let expression = expression(address);
    let value = eval_stdout("<p>beacon</p>", &expression);
    assert_eq!(value, "sent");
    receiver.join().expect("beacon thread")
}

#[test]
fn send_beacon_posts_the_payload() {
    let request = capture_beacon(|address| format!(
        "(async()=>{{navigator.sendBeacon('http://{address}/collect', new URLSearchParams('k=v'));await new Promise(r=>setTimeout(r,400));return 'sent'}})()"
    ));
    assert!(request.starts_with("POST /collect"), "{request}");
    assert!(
        request.to_ascii_lowercase().contains("application/x-www-form-urlencoded"),
        "{request}"
    );
    assert!(request.contains("k=v"), "{request}");
}

#[test]
fn send_beacon_posts_a_multipart_formdata_body() {
    let request = capture_beacon(|address| format!(
        "(async()=>{{var f=new FormData();f.append('k','v');navigator.sendBeacon('http://{address}/collect', f);await new Promise(r=>setTimeout(r,400));return 'sent'}})()"
    ));
    assert!(request.starts_with("POST /collect"), "{request}");
    assert!(
        request.to_ascii_lowercase().contains("multipart/form-data; boundary="),
        "{request}"
    );
    assert!(request.contains("name=\"k\""), "{request}");
    assert!(request.contains("v"), "{request}");
}

#[test]
fn document_dir_reflects_auto_and_direction_follows_the_cascade() {
    let html = "<html dir=rtl><body style='margin:0'><div id=a style='direction:ltr'>hello</div><div id=b dir=auto>hello</div><div id=c dir=auto>אב</div></body></html>";
    let value = eval_stdout(
        html,
        "(function(){var a=getComputedStyle(document.getElementById('a')).direction;var b=getComputedStyle(document.getElementById('b')).direction;var c=getComputedStyle(document.getElementById('c')).direction;document.dir='auto';var auto=document.dir;var autoAttr=document.documentElement.getAttribute('dir');document.dir='bogus';var invalid=document.dir;var invalidAttr=document.documentElement.getAttribute('dir');return JSON.stringify({a:a,b:b,c:c,auto:auto,autoAttr:autoAttr,invalid:invalid,invalidAttr:invalidAttr})})()",
    );
    assert!(value.contains("\"a\":\"ltr\""), "{value}");
    assert!(value.contains("\"b\":\"ltr\""), "{value}");
    assert!(value.contains("\"c\":\"rtl\""), "{value}");
    assert!(value.contains("\"auto\":\"auto\""), "{value}");
    assert!(value.contains("\"autoAttr\":\"auto\""), "{value}");
    assert!(value.contains("\"invalid\":\"\""), "{value}");
    assert!(value.contains("\"invalidAttr\":\"bogus\""), "{value}");
}

#[test]
fn click_in_progress_flag_stops_recursive_click_activation() {
    let value = eval_stdout(
        "<button id=b>click</button>",
        "(function(){var b=document.getElementById('b');var n=0;b.addEventListener('click',function(){n++;b.click()});b.click();return String(n)})()",
    );
    assert_eq!(value, "1");
}

#[test]
fn rtl_document_renders_inline_content_on_the_right() {
    let html = "<html dir=rtl><body style='margin:0'><div style='width:300px'><span id=s>hello</span></div><div dir=ltr><span id=l>hello</span></div></body></html>";
    let value = eval_stdout(
        html,
        "(function(){var r=document.getElementById('s').getBoundingClientRect();var l=document.getElementById('l').getBoundingClientRect();return JSON.stringify({d:document.dir,c:getComputedStyle(document.body).direction,x:r.x,lx:l.x})})()",
    );
    assert!(value.contains("\"d\":\"rtl\""), "{value}");
    assert!(value.contains("\"c\":\"rtl\""), "{value}");
    let rtl_x = number_field(&value, "x");
    let ltr_x = number_field(&value, "lx");
    assert!(rtl_x > 500.0, "RTL span is not right-aligned: {value}");
    assert!(ltr_x < 100.0, "LTR span is not left-aligned: {value}");
}
