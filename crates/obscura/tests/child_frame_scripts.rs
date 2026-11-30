//! Regression test for issue #600: a child iframe's document was fetched and
//! parsed, but the frame never got a scripting context, so a `<script>` inside
//! it stayed an inert node. This is the reporter's loopback repro, reduced to
//! the part that needs no network: two documents on one local server.

use std::io::{Read, Write};

use obscura::Browser;

const PARENT_HTML: &str = r#"<!doctype html><html><head><title>parent</title></head><body>
<script>
  var f = document.createElement('iframe');
  f.src = '/child.html';
  document.body.appendChild(f);
</script>
</body></html>"#;

const ATTRIBUTE_PARENT_HTML: &str = r#"<!doctype html><html><head><title>parent</title></head><body>
<script>
  var f = document.createElement('iframe');
  f.setAttribute('src', '/child.html');
  document.body.appendChild(f);
</script>
</body></html>"#;

const SHADOW_PARENT_HTML: &str = r#"<!doctype html><html><head><title>parent</title></head><body>
<script>
  var host = document.createElement('div');
  var root = host.attachShadow({mode: 'open'});
  var f = document.createElement('iframe');
  f.setAttribute('src', '/child.html');
  root.appendChild(f);
  document.body.appendChild(host);
</script>
</body></html>"#;

const RESET_PARENT_HTML: &str = r#"<!doctype html><html><head><title>parent</title></head><body>
<script>
  var f = document.createElement('iframe');
  f.src = '/child.html';
  document.body.appendChild(f);
  setTimeout(function () { f.src = 'about:blank'; }, 150);
</script>
</body></html>"#;

const STATIC_PARENT_HTML: &str = r#"<!doctype html><html><head><title>parent</title></head><body>
<iframe src="/child.html"></iframe>
</body></html>"#;

const CHILD_HTML: &str = r#"<!doctype html><html><head><title>BEFORE</title></head><body>
<p>child</p>
<script>
  window.__ran = "YES";
  document.title = "RAN-IN-CHILD";
</script>
</body></html>"#;

/// Issue #1714: a child on the same origin must reach the real parent window,
/// including the iframe element that owns it.
const SAME_ORIGIN_PARENT_HTML: &str = r#"<!doctype html><html><head><title>Parent page</title></head><body>
<iframe id="child" src="/parent-window.html"></iframe>
</body></html>"#;

const SAME_ORIGIN_CHILD_HTML: &str = r#"<!doctype html><html><body>
<script>
  window.__read = (() => { try {
    return [parent.document.title,
      parent.navigator.userAgent === navigator.userAgent,
      top === parent, window.frameElement && window.frameElement.id];
  } catch (e) { return [e.name + ': ' + e.message]; } })();
</script>
</body></html>"#;

/// Issue #1714, remaining case: the middle frame and its child share an origin,
/// but the top page is served from a different origin.
const NESTED_MIDDLE_HTML: &str = r#"<!doctype html><html><head><title>Middle frame</title></head><body>
<iframe id="child" src="/child.html"></iframe>
</body></html>"#;

const NESTED_CHILD_HTML: &str = r#"<!doctype html><html><body>
<script>
  window.__read = (() => { try {
    const title = parent.document.title;
    const agent = parent.navigator.userAgent === navigator.userAgent;
    let topBlocked = false;
    try { top.document.title; } catch (e) { topBlocked = e.name === 'SecurityError'; }
    return [title, agent, topBlocked, top !== parent, parent.parent === top,
      window.frameElement && window.frameElement.id];
  } catch (e) { return [e.name + ': ' + e.message]; } })();
</script>
</body></html>"#;

/// The reporter's original pair: the child reports to its parent over
/// postMessage, which is how every embedded widget returns a result.
const MESSAGING_PARENT_HTML: &str = r#"<!doctype html><html><head><title>parent</title></head><body>
<script>
  window.__res = {parentGot: [], trusted: [], fromChildWindow: []};
  window.addEventListener('message', function (e) {
    window.__res.parentGot.push(String(e.data));
    window.__res.trusted.push(e.isTrusted === true);
    window.__res.fromChildWindow.push(e.source === document.querySelector('iframe').contentWindow);
  });
  var f = document.createElement('iframe');
  f.src = '/child-messaging.html';
  document.body.appendChild(f);
</script>
</body></html>"#;

const MESSAGING_CHILD_HTML: &str = r#"<!doctype html><html><body>
<script>
  try { parent.postMessage("FROM-CHILD", "*"); }
  catch (e) { document.title = "POST-THREW:" + e.message; }
  window.addEventListener('message', function (e) {
    window.__heard = String(e.data) + ':' + (e.isTrusted === true);
  });
</script>
</body></html>"#;

/// Minimal HTTP/1.1 server serving the parent document at `/` and the child at
/// `/child.html`.
fn spawn_server(parent_html: &'static str) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for incoming in listener.incoming() {
            let mut stream = match incoming {
                Ok(stream) => stream,
                Err(_) => continue,
            };
            let mut buf = [0u8; 2048];
            let read = stream.read(&mut buf).unwrap_or(0);
            let body = if buf[..read].starts_with(b"GET /child.html ") {
                CHILD_HTML
            } else if buf[..read].starts_with(b"GET /child-messaging.html ") {
                MESSAGING_CHILD_HTML
            } else if buf[..read].starts_with(b"GET /parent-window.html ") {
                SAME_ORIGIN_CHILD_HTML
            } else {
                parent_html
            };
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(headers.as_bytes());
            let _ = stream.write_all(body.as_bytes());
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    });
    format!("http://{addr}")
}

/// Serves each path from its own loopback origin. The default response is an
/// empty document, which is enough for a frame the test only navigates to.
fn spawn_pages(routes: Vec<(&'static str, String)>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for incoming in listener.incoming() {
            let mut stream = match incoming {
                Ok(stream) => stream,
                Err(_) => continue,
            };
            let mut buf = [0u8; 2048];
            let read = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..read]);
            let path = request
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .unwrap_or("/");
            let body = routes
                .iter()
                .find(|(route, _)| *route == path)
                .map(|(_, body)| body.as_str())
                .unwrap_or("<!doctype html><html><body></body></html>");
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(headers.as_bytes());
            let _ = stream.write_all(body.as_bytes());
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn a_child_frame_runs_its_own_script() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;

    assert_eq!(
        page.frame_urls(),
        vec![format!("{base}/child.html")],
        "the child document never became a frame"
    );
    assert_eq!(
        page.evaluate_in_frame(0, "window.__ran").unwrap(),
        serde_json::json!("YES"),
        "the child frame's script did not run"
    );
    // The child's own script wrote this over the static <title>, so it proves
    // the script ran against the frame's document rather than anywhere else.
    assert_eq!(
        page.evaluate_in_frame(0, "document.title").unwrap(),
        serde_json::json!("RAN-IN-CHILD"),
    );
    // The frame's writes must not reach the parent's document.
    assert_eq!(
        page.evaluate("document.title").as_str().unwrap_or(""),
        "parent",
    );
    assert_eq!(page.evaluate("window.__ran"), serde_json::Value::Null);
}

#[tokio::test]
async fn a_same_origin_child_frame_reads_its_parent_window() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(SAME_ORIGIN_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;

    assert_eq!(
        page.evaluate_in_frame(0, "window.__read").unwrap(),
        serde_json::json!(["Parent page", true, true, "child"]),
        "a same-origin frame must see the real parent document, navigator and frame element"
    );
}

/// The remaining #1714 case: the child and its direct parent share a server,
/// but the top page comes from a different origin. The real parent must be
/// readable; the top must remain a cross-origin window.
#[tokio::test]
async fn a_same_origin_child_under_a_cross_origin_top_reads_its_parent() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let middle = spawn_pages(vec![
        ("/middle.html", NESTED_MIDDLE_HTML.to_string()),
        ("/child.html", NESTED_CHILD_HTML.to_string()),
    ]);
    let top = spawn_pages(vec![(
        "/",
        format!(
            "<!doctype html><html><head><title>Top page</title></head><body>\
             <iframe id=\"middle\" src=\"{middle}/middle.html\"></iframe></body></html>"
        ),
    )]);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&top).await.unwrap();
    page.settle(3000).await;

    let urls = page.frame_urls();
    let child = urls
        .iter()
        .position(|url| url == &format!("{middle}/child.html"))
        .unwrap_or_else(|| panic!("child frame missing: {urls:?}"));
    assert_eq!(
        page.evaluate_in_frame(child, "window.__read").unwrap(),
        serde_json::json!(["Middle frame", true, true, true, true, "child"]),
        "the child must read its same-origin parent without reaching the cross-origin top"
    );
}

/// The inverse of the #1714 case: the child shares the page's origin while its
/// direct parent is cross-origin. The real top must be readable; the parent
/// must stay opaque, and `parent.parent` must still resolve to that same top.
const INVERSE_CHILD_HTML: &str = r#"<!doctype html><html><body>
<script>
  window.__read = (() => { try {
    let parentBlocked = null;
    try { parent.document; } catch (e) { parentBlocked = e.name; }
    return [top.document.title, parentBlocked, top !== parent,
      parent.parent === top, parent.top === top];
  } catch (e) { return [e.name + ': ' + e.message]; } })();
</script>
</body></html>"#;

/// The middle document gets its child URL through the fragment, which keeps
/// the static test server's route matching unchanged.
const INVERSE_MIDDLE_HTML: &str = r#"<!doctype html><html><head><title>Middle frame</title></head><body>
<script>
  var f = document.createElement('iframe');
  f.id = 'child';
  f.src = new URLSearchParams(location.hash.slice(1)).get('child');
  document.body.appendChild(f);
</script>
</body></html>"#;

#[tokio::test]
async fn a_same_top_child_under_a_cross_origin_parent_reads_only_the_top() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let middle = spawn_pages(vec![("/middle.html", INVERSE_MIDDLE_HTML.to_string())]);
    let top_html = format!(
        "<!doctype html><html><head><title>Top page</title></head><body>\
         <iframe id=\"middle\"></iframe>\
         <script>document.getElementById('middle').src = '{middle}/middle.html#child=' +\
           encodeURIComponent(location.origin + '/child.html');</script>\
         </body></html>"
    );
    // The top and the child share this origin; the middle frame does not.
    let top = spawn_pages(vec![
        ("/", top_html),
        ("/child.html", INVERSE_CHILD_HTML.to_string()),
    ]);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&top).await.unwrap();
    page.settle(3000).await;

    let urls = page.frame_urls();
    let child = urls
        .iter()
        .position(|url| url == &format!("{top}/child.html"))
        .unwrap_or_else(|| panic!("child frame missing: {urls:?}"));
    assert_eq!(
        page.evaluate_in_frame(child, "window.__read").unwrap(),
        serde_json::json!(["Top page", "SecurityError", true, true, true]),
        "the child must read its same-origin top without reaching the cross-origin parent"
    );
}

#[tokio::test]
async fn a_child_frame_set_by_attribute_runs_its_own_script() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(ATTRIBUTE_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;

    assert_eq!(
        page.frame_urls(),
        vec![format!("{base}/child.html")],
        "setAttribute('src') did not start the child document"
    );
    assert_eq!(
        page.evaluate_in_frame(0, "window.__ran").unwrap(),
        serde_json::json!("YES"),
    );
}

#[tokio::test]
async fn a_shadow_dom_child_frame_stays_alive_and_runs_its_script() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(SHADOW_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;

    assert_eq!(
        page.frame_urls(),
        vec![format!("{base}/child.html")],
        "a shadow-root iframe realm was released as detached"
    );
    assert_eq!(
        page.evaluate_in_frame(0, "window.__ran").unwrap(),
        serde_json::json!("YES"),
    );
}

/// The whole point of a child frame having a scripting context: it can report
/// its result back out. This is the reporter's `parentGot` assertion.
#[tokio::test]
async fn a_child_frame_reaches_its_parent_with_post_message() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(MESSAGING_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;

    assert_eq!(
        page.evaluate("window.__res.parentGot"),
        serde_json::json!(["FROM-CHILD"]),
        "the child's message never reached the parent"
    );
    // A widget gates on isTrusted and drops anything else without a word.
    assert_eq!(
        page.evaluate("window.__res.trusted"),
        serde_json::json!([true]),
    );
    // And it replies through event.source, so that has to be the frame's window.
    assert_eq!(
        page.evaluate("window.__res.fromChildWindow"),
        serde_json::json!([true]),
    );
}

/// The other direction: a page talking into its frame.
#[tokio::test]
async fn a_parent_reaches_its_child_with_post_message() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(MESSAGING_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;

    page.evaluate("document.querySelector('iframe').contentWindow.postMessage('TO-CHILD', '*')");
    page.settle(1000).await;

    assert_eq!(
        page.evaluate_in_frame(0, "window.__heard").unwrap(),
        serde_json::json!("TO-CHILD:true"),
        "the parent's message never reached the child"
    );
}

/// `window.postMessage(x, '*')` targets the same window, and its listener has
/// to hear it. This was a no-op stub, so a page posting to itself waited
/// forever.
#[tokio::test]
async fn window_post_message_delivers_to_the_same_window() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(
        r#"<!doctype html><html><body><script>
  window.__got = [];
  window.addEventListener('message', (e) => window.__got.push([String(e.data), e.isTrusted === true]));
  window.postMessage('SELF', '*');
  window.__syncGot = window.__got.length;
</script></body></html>"#,
    );

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(1000).await;

    assert_eq!(
        page.evaluate("window.__got"),
        serde_json::json!([["SELF", true]]),
    );
    // postMessage never delivers synchronously.
    assert_eq!(page.evaluate("window.__syncGot").as_f64(), Some(0.0));
}

/// SEC-001 / #704 — a self-post must honour targetOrigin: a message restricted
/// to a different origin is dropped, while the page's own origin and "/" are
/// delivered.
#[tokio::test]
async fn window_post_message_honours_target_origin() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(
        r#"<!doctype html><html><body><script>
  window.__got = [];
  window.addEventListener('message', (e) => window.__got.push(String(e.data)));
  window.postMessage('LEAK', 'https://other.example');   // mismatched -> dropped
  window.postMessage('OK', window.location.origin);      // exact origin -> delivered
  window.postMessage('SLASH', '/');                      // same-origin as sender -> delivered
</script></body></html>"#,
    );

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(1000).await;

    assert_eq!(
        page.evaluate("window.__got"),
        serde_json::json!(["OK", "SLASH"]),
        "a self-post with a non-matching targetOrigin must be dropped; matching ones delivered",
    );
}

/// A parser-created `<iframe src>` never goes through the `src` setter, so
/// nothing used to start its load at all.
#[tokio::test]
async fn a_static_child_frame_runs_its_own_script() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(STATIC_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;

    assert_eq!(
        page.frame_urls(),
        vec![format!("{base}/child.html")],
        "a static iframe never started loading"
    );
    assert_eq!(
        page.evaluate_in_frame(0, "window.__ran").unwrap(),
        serde_json::json!("YES"),
    );
}

#[tokio::test]
async fn a_rejected_child_frame_does_not_leave_js_references() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    std::env::set_var("OBSCURA_MAX_LIVE_FRAMES", "0");
    let base = spawn_server(STATIC_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;

    assert!(page.frame_urls().is_empty(), "the frame cap was not applied");
    for registry in [
        "__obscura_frameObjects",
        "__obscura_frameWindows",
        "__obscura_frameElements",
    ] {
        assert_eq!(
            page.evaluate(&format!("Object.keys(globalThis.{registry}).length"))
                .as_f64(),
            Some(0.0),
            "rejected frame stayed in {registry}",
        );
    }
}

#[tokio::test]
async fn navigating_blank_releases_child_realms() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(STATIC_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(2000).await;
    assert_eq!(page.frame_urls().len(), 1);

    page.goto("about:blank").await.unwrap();
    assert!(page.frame_urls().is_empty(), "old frame realm survived navigation");
}

#[tokio::test]
async fn changing_iframe_src_releases_the_previous_realm() {
    std::env::set_var("OBSCURA_ALLOW_PRIVATE_NETWORK", "1");
    let base = spawn_server(RESET_PARENT_HTML);

    let browser = Browser::new().unwrap();
    let mut page = browser.new_page().await.unwrap();
    page.goto(&base).await.unwrap();
    page.settle(1000).await;

    assert!(page.frame_urls().is_empty(), "old src realm survived replacement");
    for registry in ["__obscura_frameWindows", "__obscura_frameElements"] {
        assert_eq!(
            page.evaluate(&format!("Object.keys(globalThis.{registry}).length"))
                .as_f64(),
            Some(0.0),
            "old iframe stayed in {registry}",
        );
    }
}
