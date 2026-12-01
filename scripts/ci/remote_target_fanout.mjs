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

const laterPage = await firstContext.newPage();
await laterPage.goto('data:text/html,<title>fanout-b</title><h1>B</h1>');
await waitForPages(second, page => page.url().includes('fanout-b'), 'a later page');

const third = await chromium.connectOverCDP(endpoint);
await waitForPages(third, page => page.url().includes('fanout-a'), 'the first page in a third browser');

await third.close();
await second.close();
await first.close();
console.log('remote target fanout: PASS');
