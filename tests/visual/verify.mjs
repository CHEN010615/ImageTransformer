import fs from "node:fs/promises";
import assert from "node:assert/strict";
const output = "docs/screenshots/ui-v0.1.1";
await fs.mkdir(output, { recursive: true });
const targets = await (await fetch("http://127.0.0.1:9230/json/list")).json();
const target = targets.find((t) => t.type === "page");
assert(target, "Start the isolated Edge CDP browser first");
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener("open", resolve, { once: true });
  socket.addEventListener("error", reject, { once: true });
});
let sequence = 0;
const pending = new Map();
socket.addEventListener("message", (event) => {
  const m = JSON.parse(event.data);
  if (!m.id) return;
  const p = pending.get(m.id);
  pending.delete(m.id);
  m.error ? p.reject(m.error) : p.resolve(m.result);
});
function send(method, params = {}) {
  return new Promise((resolve, reject) => {
    const id = ++sequence;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params }));
  });
}
async function evaluate(expression) {
  const r = await send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
    userGesture: true,
  });
  assert(!r.exceptionDetails, JSON.stringify(r.exceptionDetails));
  return r.result.value;
}
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
async function navigate(step, theme = "light") {
  await send("Page.navigate", {
    url:
      "http://127.0.0.1:1420/tests/visual/index.html?step=" +
      step +
      "&theme=" +
      theme,
  });
  await wait(500);
  await evaluate("document.fonts.ready.then(()=>true)");
}
function iou(a, b) {
  const intersection =
    Math.max(0, Math.min(a[0] + a[2], b[0] + b[2]) - Math.max(a[0], b[0])) *
    Math.max(0, Math.min(a[1] + a[3], b[1] + b[3]) - Math.max(a[1], b[1]));
  return intersection / (a[2] * a[3] + b[2] * b[3] - intersection);
}
assert.equal(iou([0, 0, 10, 10], [0, 0, 10, 10]), 1);
assert.equal(iou([0, 0, 10, 10], [10, 10, 10, 10]), 0);
// Rectangles measured from the unchanged Stitch HTML at 1280 x 1024.
// This is layout IoU only, not a perceptual or pixel-similarity percentage.
const baselines = {
  light: [
    {
      ".import-heading": [204, 88, 872, 90],
      ".dropzone": [204, 202, 872, 228],
      ".source-chip": [204, 442, 872, 54],
      ".specification-panel": [204, 520, 872, 272],
    },
    {
      ".progress-rail": [140, 88, 1000, 38],
      ".results-heading": [140, 150, 1000, 54],
      ".metrics": [140, 220, 1000, 112],
      ".results": [140, 426, 1000, 398],
    },
    {
      ".progress-rail": [256, 88, 768, 24],
      ".confirmation-panel": [256, 128, 768, 515],
      ".confirmation-cards": [281, 246.5, 718, 192.5],
      ".scope-summary": [281, 455, 718, 50],
    },
    {
      ".progress-rail": [208, 88, 864, 50],
      ".completion-hero": [208, 162, 864, 224],
      ".metrics": [208, 410, 864, 98],
      ".audit-panel": [208, 532, 864, 240],
    },
  ],
  dark: [
    {
      ".import-heading": [204, 88, 872, 88],
      ".dropzone": [204, 200, 872, 224],
      ".source-chip": [204, 436, 872, 52],
      ".specification-panel": [204, 512, 872, 264],
    },
    {
      ".progress-rail": [140, 88, 1000, 36],
      ".results-heading": [140, 148, 1000, 54],
      ".metrics": [140, 218, 1000, 108],
      ".results": [140, 418, 1000, 392],
    },
    {
      ".progress-rail": [256, 88, 768, 24],
      ".confirmation-panel": [256, 128, 768, 507],
      ".confirmation-cards": [280, 245.5, 720, 190.5],
      ".scope-summary": [280, 452, 720, 46],
    },
    {
      ".progress-rail": [208, 88, 864, 48],
      ".completion-hero": [208, 160, 864, 220],
      ".metrics": [208, 404, 864, 94],
      ".audit-panel": [208, 522, 864, 232],
    },
  ],
};
const report = [];
try {
  await send("Emulation.setDeviceMetricsOverride", {
    width: 1280,
    height: 1024,
    deviceScaleFactor: 2,
    mobile: false,
  });
  for (const theme of ["light", "dark"])
    for (let step = 0; step < 4; step++) {
      await navigate(step, theme);
      const expected = baselines[theme][step];
      const actual = await evaluate(
        "Object.fromEntries(" +
          JSON.stringify(Object.keys(expected)) +
          ".map(s=>{const r=document.querySelector(s).getBoundingClientRect();return [s,[r.x,r.y,r.width,r.height]]}))",
      );
      const landmarks = Object.keys(expected).map((selector) => ({
        selector,
        reference: expected[selector],
        actual: actual[selector],
        iou: iou(expected[selector], actual[selector]),
      }));
      const mean = landmarks.reduce((n, r) => n + r.iou, 0) / landmarks.length;
      const row = {
        screen: theme + "-" + (step + 1),
        layoutIoU: mean,
        landmarks,
      };
      report.push(row);
      assert(mean >= 0.9, row.screen + " layout below 90%: " + mean);
      assert.equal(
        await evaluate("document.documentElement.scrollWidth>innerWidth"),
        false,
      );
      const shot = await send("Page.captureScreenshot", {
        format: "png",
        captureBeyondViewport: false,
      });
      await fs.writeFile(
        output + "/" + row.screen + ".png",
        Buffer.from(shot.data, "base64"),
      );
      console.log(row.screen, "layout IoU", (mean * 100).toFixed(2) + "%");
    }
  for (const [width, height] of [
    [960, 680],
    [1280, 900],
  ])
    for (let step = 0; step < 4; step++) {
      await send("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: false,
      });
      await navigate(step);
      const result = await evaluate(
        "({overflow:document.documentElement.scrollWidth>innerWidth,header:[...document.querySelector('.window-header').children].map(e=>{const r=e.getBoundingClientRect();return [r.left,r.right]})})",
      );
      assert(!result.overflow, "Horizontal overflow");
      assert(
        result.header[0][1] <= result.header[1][0] &&
          result.header[1][1] <= result.header[2][0],
        "Header collision",
      );
    }
  await navigate(0);
  const interactions = await evaluate(`(async()=>{
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  const click=selector=>{const e=document.querySelector(selector);if(!e||e.disabled)throw Error("Unavailable "+selector);e.click();};
  click(".preset:last-child");await sleep(30);
  if(!document.querySelector('[aria-label="自定义宽度"]'))throw Error("Custom fields absent");
  click(".rule-library");await sleep(30);if(!document.querySelector("dialog").open)throw Error("Rule dialog closed");
  click('[aria-label="关闭规则库"]');if(document.querySelector("dialog").open)throw Error("Rule dialog did not close");
  click(".theme-toggle button:last-child");await sleep(30);if(document.documentElement.dataset.theme!=="dark")throw Error("Theme did not change");
  click(".import-actions .primary");await sleep(30);
  click(".scan-action-end .primary");await sleep(30);
  click(".policy-details summary");await sleep(30);if(!document.querySelector(".policy-details").open)throw Error("Policy details absent");
  click(".policy-details summary");
  click(".confirm-check input");await sleep(30);if(!document.querySelector(".confirmation-actions .primary").disabled)throw Error("Consent gate bypass");
  click(".confirm-check input");await sleep(30);click(".confirmation-actions .primary");await sleep(30);
  click(".audit-heading .text-button");await sleep(30);if(!document.querySelector(".audit-list.expanded"))throw Error("Audit details absent");
  click(".completion-actions .primary");await sleep(30);if(!document.querySelector(".import-heading"))throw Error("Restart failed");
  return {customDimensions:true,ruleDialog:true,theme:true,confirmationGate:true,policyDetails:true,auditExpansion:true,fourSteps:true};
 })()`);
  await fs.writeFile(
    output + "/layout.json",
    JSON.stringify(
      {
        viewport: { width: 1280, height: 1024, dpr: 2 },
        metric:
          "Mean bounding-box intersection-over-union of 4 major landmarks per page; NOT perceptual similarity",
        pages: report,
        viewports: [
          [960, 680],
          [1280, 900],
        ],
        interactions,
      },
      null,
      2,
    ),
  );
  console.log(interactions);
} finally {
  socket.close();
}
