// Real Playwright regression for cross-connection target fanout (#543).
//
// Requires Playwright installed where Node can resolve it. Start Obscura, then:
//   OBSCURA_CDP_URL=http://127.0.0.1:9333 node scripts/ci/remote_target_fanout.mjs

import { chromium } from 'playwright';

const endpoint = process.env.OBSCURA_CDP_URL ?? 'http://127.0.0.1:9333';

async function waitForPages(browser, predicate, label) {
    const deadline = Date.now() + 15_000;
    while (Date.now() < deadline) {
        for (const context of browser.contexts()) {
            for (const page of context.pages()) {
                if (predicate(page)) return page;
            }
        }
        await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw new Error(`timed out waiting for ${label}`);
}

async function waitForNoPages(browser, predicate, label) {
    const deadline = Date.now() + 15_000;
    while (Date.now() < deadline) {
        const matched = browser.contexts().some(context => context.pages().some(predicate));
        if (!matched) return;
        await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw new Error(`timed out waiting for ${label}`);
}

const first = await chromium.connectOverCDP(endpoint);
const firstContext = first.contexts()[0];
const firstPage = await firstContext.newPage();
await firstPage.goto('data:text/html,<title>fanout-a</title><h1>A</h1>');

const second = await chromium.connectOverCDP(endpoint);
const secondContext = second.contexts()[0];
const visible = await waitForPages(
    second,
    page => page.url().includes('fanout-a'),
    'the first browser page in the second browser',
);
const visibleCdp = await secondContext.newCDPSession(visible);
const info = (await visibleCdp.send('Target.getTargetInfo')).targetInfo;
if (info.type !== 'page' || !info.url.includes('fanout-a')) {
    throw new Error(`remote target info was ${JSON.stringify(info)}`);
}

// Driving a page owned by another connection must not surface a duplicate
// frame navigation; Playwright treats that as an interrupted goto.
await visible.goto('data:text/html,<title>fanout-a2</title><h1>A2</h1>');
if (!visible.url().includes('fanout-a2')) {
    throw new Error(`remote navigation left the page at ${visible.url()}`);
}
await visible.goBack();
if (!visible.url().includes('fanout-a')) {
    throw new Error(`remote goBack left the page at ${visible.url()}`);
}
await visible.goForward();
if (!visible.url().includes('fanout-a2')) {
    throw new Error(`remote goForward left the page at ${visible.url()}`);
}

const laterPage = await firstContext.newPage();
await laterPage.goto('data:text/html,<title>fanout-b</title><h1>B</h1>');
await waitForPages(second, page => page.url().includes('fanout-b'), 'a later page');

const third = await chromium.connectOverCDP(endpoint);
await waitForPages(third, page => page.url().includes('fanout-a'), 'the first page in a third browser');

await first.close();
await waitForNoPages(
    second,
    page => /fanout-(a2|b)/.test(page.url()),
    'pages from the closed owner to disappear',
);

await third.close();
await second.close();
console.log('remote target fanout: PASS');
