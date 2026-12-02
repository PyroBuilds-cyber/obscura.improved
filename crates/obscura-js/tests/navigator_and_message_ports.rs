use obscura_js::runtime::ObscuraJsRuntime;
use serde_json::json;

fn runtime() -> ObscuraJsRuntime {
    let mut rt = ObscuraJsRuntime::new();
    rt.set_dom(obscura_dom::parse_html("<body></body>"));
    rt.run_page_init();
    rt
}

#[test]
fn navigator_has_no_own_properties_and_builtins_are_named() {
    let mut rt = runtime();
    let value = rt
        .evaluate(
            r#"(() => {
        const nav = navigator;
        const names = ['CustomEvent', 'MouseEvent', 'KeyboardEvent', 'HashChangeEvent',
            'MessageEvent', 'ClipboardEvent', 'SubmitEvent', 'ProgressEvent',
            'ServiceWorkerContainer', 'addEventListener', 'removeEventListener',
            'dispatchEvent', 'scrollTo', 'postMessage', 'createImageBitmap',
            'setTimeout', 'clearTimeout', 'setInterval', 'requestAnimationFrame', 'fetch',
            'getComputedStyle', 'queueMicrotask'];
        const spoofProto = Object.getPrototypeOf(nav);
        return {
            own: Object.getOwnPropertyNames(nav),
            keys: Object.keys(nav),
            protoOwnsBeacon: Object.prototype.hasOwnProperty.call(spoofProto, 'sendBeacon'),
            names: names.map(name => globalThis[name].name),
            beacon: typeof nav.sendBeacon,
            stable: nav.userAgentData === nav.userAgentData
                && nav.connection === nav.connection
                && nav.geolocation === nav.geolocation
                && nav.permissions === nav.permissions,
            ua: nav.userAgent.length > 0,
            touch: nav.maxTouchPoints,
            constructorName: nav.constructor.name,
            spoofLayer: Object.getPrototypeOf(spoofProto) === Navigator.prototype,
        };
    })()"#,
        )
        .unwrap();
    assert_eq!(
        value,
        json!({
            "own": [],
            "keys": [],
            "protoOwnsBeacon": true,
            "names": ["CustomEvent", "MouseEvent", "KeyboardEvent", "HashChangeEvent",
                "MessageEvent", "ClipboardEvent", "SubmitEvent", "ProgressEvent",
                "ServiceWorkerContainer", "addEventListener", "removeEventListener",
                "dispatchEvent", "scrollTo", "postMessage", "createImageBitmap",
                "setTimeout", "clearTimeout", "setInterval", "requestAnimationFrame", "fetch",
                "getComputedStyle", "queueMicrotask"],
            "beacon": "function",
            "stable": true,
            "ua": true,
            "touch": 0,
            "constructorName": "Navigator",
            "spoofLayer": true,
        })
    );
}

#[test]
fn touch_emulation_updates_the_prototype_accessor() {
    let mut rt = runtime();
    rt.evaluate("__obscura_set_touch_emulation(true, 5)")
        .unwrap();
    assert_eq!(rt.evaluate("navigator.maxTouchPoints").unwrap(), json!(5.0));
    assert_eq!(
        rt.evaluate("Object.getOwnPropertyNames(navigator)").unwrap(),
        json!([])
    );
    rt.evaluate("__obscura_set_touch_emulation(false, 0)")
        .unwrap();
    assert_eq!(rt.evaluate("navigator.maxTouchPoints").unwrap(), json!(0.0));
}

#[tokio::test(flavor = "current_thread")]
async fn window_post_message_transfers_a_message_port() {
    let mut rt = runtime();
    rt.evaluate(
        r#"(() => {
        globalThis.events = [];
        const channel = new MessageChannel();
        window.addEventListener('message', event => {
            events.push(['window', event.data, event.ports.length,
                event.ports[0] instanceof MessagePort,
                event.ports[0] !== channel.port2]);
            if (event.ports[0]) event.ports[0].postMessage('through');
        });
        channel.port1.onmessage = event => {
            events.push(['port', event.data, event.ports.length]);
        };
        window.postMessage('hello', '*', [channel.port2]);
        let second = null, detached = null;
        try { window.postMessage('again', '*', [channel.port2]); }
        catch (error) { second = error.name; }
        try { channel.port2.postMessage('detached'); }
        catch (error) { detached = error.name; }
        const duplicateChannel = new MessageChannel();
        let duplicate = null, duplicatePortSurvived = false;
        try { window.postMessage('duplicate', '*', [duplicateChannel.port1, duplicateChannel.port1]); }
        catch (error) { duplicate = error.name; }
        try { duplicateChannel.port1.postMessage('alive'); duplicatePortSurvived = true; }
        catch (error) {}
        events.push(['after-post', second, detached, duplicate, duplicatePortSurvived]);
        return true;
    })()"#,
    )
    .unwrap();
    rt.run_event_loop().await.unwrap();
    assert_eq!(
        rt.evaluate("events").unwrap(),
        json!([
            ["after-post", "DataCloneError", "TypeError", "DataCloneError", true],
            ["window", "hello", 1, true, true],
            ["port", "through", 0]
        ])
    );
}

#[tokio::test(flavor = "current_thread")]
async fn port_state_is_private_and_forged_state_is_rejected() {
    let mut rt = runtime();
    rt.evaluate(
        r#"(() => {
        const channel = new MessageChannel();
        const fake = {};
        fake[Symbol.for('obscura.messagePortState')] = {
            entangled: null, messageQueue: [], messageQueueEnabled: false,
            messageDeliveryPending: false, closed: false, onmessage: null,
            onmessageerror: null, messageHandlerWrapper: null,
            messageErrorHandlerWrapper: null, wrapper: fake, adopt: null,
            enqueue: null, deliveryToken: 0,
        };
        let forgedTransfer = null, forgedAdopt = null;
        try { window.postMessage('x', '*', [fake]); }
        catch (error) { forgedTransfer = error.name; }
        try { globalThis.__obscura_adoptTransferredPort({}, null); }
        catch (error) { forgedAdopt = error.name; }
        globalThis.probe = {
            symbols: Object.getOwnPropertySymbols(channel.port1).length,
            ownNames: Object.getOwnPropertyNames(channel.port1).length,
            forgedTransfer, forgedAdopt,
            deno: typeof Deno,
            core: typeof globalThis.__obscuraCore,
        };
        return true;
    })()"#,
    )
    .unwrap();
    rt.run_event_loop().await.unwrap();
    assert_eq!(
        rt.evaluate("probe").unwrap(),
        json!({
            "symbols": 0,
            "ownNames": 0,
            "forgedTransfer": "DataCloneError",
            "forgedAdopt": "TypeError",
            "deno": "undefined",
            "core": "undefined",
        })
    );
}

#[tokio::test(flavor = "current_thread")]
async fn queued_port_messages_move_with_the_transferred_port() {
    let mut rt = runtime();
    rt.evaluate(
        r#"(() => {
        globalThis.queued = [];
        const channel = new MessageChannel();
        channel.port2.onmessage = event => queued.push(['port', event.data]);
        channel.port1.postMessage('before-transfer');
        window.addEventListener('message',
            event => queued.push(['window', event.data, event.ports.length]));
        window.postMessage('transfer', '*', [channel.port2]);
        return true;
    })()"#,
    )
    .unwrap();
    rt.run_event_loop().await.unwrap();
    assert_eq!(
        rt.evaluate("queued").unwrap(),
        json!([["port", "before-transfer"], ["window", "transfer", 1]])
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_port_can_be_transferred_from_inside_its_own_message_handler() {
    let mut rt = runtime();
    rt.evaluate(
        r#"(() => {
        globalThis.events = [];
        const channel = new MessageChannel();
        channel.port1.onmessage = event => {
            events.push(['delivered', event.data]);
            window.postMessage('take-port', '*', [channel.port1]);
        };
        window.addEventListener('message',
            event => events.push(['taken', event.data, event.ports.length]));
        channel.port2.postMessage('first');
        return true;
    })()"#,
    )
    .unwrap();
    rt.run_event_loop().await.unwrap();
    assert_eq!(
        rt.evaluate("events").unwrap(),
        json!([["delivered", "first"], ["taken", "take-port", 1]])
    );
}

#[tokio::test(flavor = "current_thread")]
async fn message_port_post_message_transfers_its_ports_to_event_ports() {
    let mut rt = runtime();
    rt.evaluate(
        r#"(() => {
        globalThis.portEvents = [];
        const outer = new MessageChannel();
        const inner = new MessageChannel();
        outer.port1.onmessage = event => {
            portEvents.push(['outer', event.data, event.ports.length,
                event.ports[0] instanceof MessagePort]);
            inner.port1.onmessage = reply => portEvents.push(['inner', reply.data]);
            event.ports[0].postMessage('ping');
        };
        inner.port2.onmessage = () => portEvents.push(['wrong-peer']);
        outer.port2.postMessage('go', { transfer: [inner.port2] });
        return true;
    })()"#,
    )
    .unwrap();
    rt.run_event_loop().await.unwrap();
    assert_eq!(
        rt.evaluate("portEvents").unwrap(),
        json!([["outer", "go", 1, true], ["inner", "ping"]])
    );
}
