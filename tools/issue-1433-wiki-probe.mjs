#!/usr/bin/env node
// Large-page probe for issue #1433.
//
// Drives the reported page with Playwright over CDP and records the first
// main-world evaluation, the first utility-world role query, the first
// bounding box, their repeats, and the serve process's peak working set.
//
// Setup:
//   npm install playwright-core
//
// Usage:
//   node tools/issue-1433-wiki-probe.mjs [obscura-binary] [rounds] [url]
//
// Defaults: target/release/obscura, 3 rounds, https://fr.wikipedia.org/wiki/Pau
//
// Build the binary first, for example:
//   cargo build --release -p obscura-cli --bins --features render,stealth

import { chromium } from "playwright-core";
import { spawn, execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const bin = process.argv[2] ?? (process.platform === "win32"
  ? "target/release/obscura.exe"
  : "target/release/obscura");
const rounds = Number(process.argv[3] ?? 3);
const url = process.argv[4] ?? "https://fr.wikipedia.org/wiki/Pau";
const basePort = Number(process.env.OBSCURA_PROBE_PORT ?? 9351);
const stealth = process.env.OBSCURA_PROBE_STEALTH !== "0";

function peakRssMb(pid) {
  try {
    if (process.platform === "win32") {
      const out = execFileSync("powershell.exe", ["-NoProfile", "-Command",
        `(Get-Process -Id ${pid} -ErrorAction Stop).PeakWorkingSet64`], { encoding: "utf8" });
      return Math.round(Number(out.trim()) / 1048576);
    }
    const status = readFileSync(`/proc/${pid}/status`, "utf8");
    const match = status.match(/VmHWM:\s+(\d+)\s+kB/);
    return match ? Math.round(Number(match[1]) / 1024) : null;
  } catch {
    return null;
  }
}

async function waitForCdp(port) {
  for (let attempt = 0; attempt < 300; attempt++) {
    try {
      const version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
      return version.webSocketDebuggerUrl;
    } catch {
      await new Promise(resolve => setTimeout(resolve, 100));
    }
  }
  return null;
}

const results = [];
for (let round = 1; round <= rounds; round++) {
  const port = basePort + round;
  const args = ["serve", "--host", "127.0.0.1", "--port", String(port)];
  if (stealth) args.push("--stealth");
  const child = spawn(bin, args, { stdio: "ignore" });
  const result = { round };
  try {
    const ws = await waitForCdp(port);
    if (!ws) throw new Error("server did not start");

    const browser = await chromium.connectOverCDP(ws);
    const context = browser.contexts()[0] ?? await browser.newContext();
    const page = context.pages()[0] ?? await context.newPage();

    let started = Date.now();
    await page.goto(url, { waitUntil: "load", timeout: 90000 });
    result.gotoMs = Date.now() - started;
    result.title = await page.title();
    await page.waitForTimeout(5000);

    started = Date.now();
    result.h1 = await page.$eval("h1", element => element.textContent);
    result.evalMs = Date.now() - started;

    started = Date.now();
    result.roleText = await page.getByRole("heading", { level: 1 }).textContent();
    result.roleMs = Date.now() - started;

    started = Date.now();
    result.box = await page.locator("h1").boundingBox();
    result.boxMs = Date.now() - started;

    started = Date.now();
    await page.getByRole("heading", { level: 1 }).textContent();
    result.roleAgainMs = Date.now() - started;

    started = Date.now();
    await page.locator("h1").boundingBox();
    result.boxAgainMs = Date.now() - started;

    result.peakRssMb = peakRssMb(child.pid);
    await browser.close().catch(() => {});
  } catch (error) {
    result.error = String(error);
  }
  console.log(JSON.stringify(result));
  results.push(result);
  child.kill();
  await new Promise(resolve => setTimeout(resolve, 700));
}

function span(key) {
  const values = results.map(result => result[key]).filter(value => typeof value === "number");
  return values.length ? `${Math.min(...values)}-${Math.max(...values)}` : "n/a";
}

console.log(`summary: goto ${span("gotoMs")} ms, $eval ${span("evalMs")} ms, ` +
  `first getByRole ${span("roleMs")} ms, first boundingBox ${span("boxMs")} ms, ` +
  `repeat getByRole ${span("roleAgainMs")} ms, repeat boundingBox ${span("boxAgainMs")} ms, ` +
  `peak working set ${span("peakRssMb")} MB`);
