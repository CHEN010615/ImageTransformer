import fs from "node:fs/promises";
import assert from "node:assert/strict";
const targets = await (await fetch("http://127.0.0.1:9229/json/list")).json();
const target = targets.find(
  (t) => t.type === "page" && t.url.includes("tauri.localhost"),
);
assert(target, "No release WebView");
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener("open", resolve, { once: true });
  socket.addEventListener("error", reject, { once: true });
});
let id = 0;
const pending = new Map();
socket.addEventListener("message", (e) => {
  const m = JSON.parse(e.data);
  if (m.id) {
    const p = pending.get(m.id);
    pending.delete(m.id);
    m.error ? p.reject(m.error) : p.resolve(m.result);
  }
});
function send(method, params = {}) {
  return new Promise((resolve, reject) => {
    const n = ++id;
    pending.set(n, { resolve, reject });
    socket.send(JSON.stringify({ id: n, method, params }));
  });
}
async function run(expression) {
  const r = await send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
    userGesture: true,
  });
  assert(!r.exceptionDetails, JSON.stringify(r.exceptionDetails));
  return r.result.value;
}
async function shot(name) {
  await run("document.fonts.ready.then(()=>true)");
  const r = await send("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: false,
  });
  await fs.writeFile(
    "docs/screenshots/ui-v0.1.1/native-" + name + ".png",
    Buffer.from(r.data, "base64"),
  );
}
const results = {};
try {
  results.import = await run(`(async()=>{
 window._uiCheck={
  sleep:ms=>new Promise(r=>setTimeout(r,ms)),
  invoke:(command,request={})=>window.__TAURI_INTERNALS__.invoke(command,{request}),
  click:selector=>{const e=document.querySelector(selector);if(!e||e.disabled)throw Error("Unavailable "+selector);e.click();},
  wait:async(predicate)=>{for(let i=0;i<200;i++){const r=await predicate();if(r)return r;await new Promise(r=>setTimeout(r,50));}throw Error("Timed out");},
  input:async(selector,value)=>{const e=document.querySelector(selector);if(!e)throw Error(selector);Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(e,value);e.dispatchEvent(new Event("input",{bubbles:true}));await new Promise(r=>setTimeout(r,50));}
 };
 const c=window._uiCheck;if((await c.invoke("get_current_job")).job)throw Error("Refusing to alter an existing job");
 c.click(".theme-toggle button:first-child");c.click(".preset:last-child");await c.sleep(50);
 await c.input('[aria-label="自定义宽度"]',"2");await c.input('[aria-label="自定义高度"]',"3");
 for(const label of ["PNG","BMP"]){const button=[...document.querySelectorAll(".format-toggle button")].find(e=>e.textContent.startsWith(label));if(button.getAttribute("aria-pressed")==="true"){button.click();await c.sleep(50);}}
 await window.__TAURI_INTERNALS__.invoke("plugin:event|emit",{event:"tauri://drag-drop",payload:{paths:["Z:/project/ImageTransformer/.work/ui-v011-samples"],position:{x:0,y:0}}});
 await c.wait(()=>!document.querySelector(".import-actions .primary").disabled);
 return {source:document.querySelector(".source-info").innerText,ruleMode:document.querySelector(".rule-options input:checked").parentElement.innerText,fontReady:document.fonts.status};
 })()`);
  await shot("1");
  results.scan = await run(`(async()=>{
 const c=window._uiCheck;c.click(".import-actions .primary");
 const job=await c.wait(async()=>{const j=(await c.invoke("get_current_job")).job;return j?.canRelease?j:null;});await c.sleep(150);
 if(job.scan.inspected!==5||job.scan.noncompliant!==4||job.scan.unreadable!==1)throw Error(JSON.stringify(job.scan));
 if(job.ruleSnapshot.geometry.width!==2||job.ruleSnapshot.geometry.height!==3)throw Error("Wrong rule");
 c.click(".diagnostics summary");await c.sleep(30);if(!document.querySelector(".diagnostics[open]"))throw Error("Reason expansion failed");
 c.click(".diagnostics summary");return job.scan;
 })()`);
  await shot("2");
  results.plan = await run(`(async()=>{
 const c=window._uiCheck;c.click(".scan-action-end .primary");await c.wait(()=>document.querySelector(".confirm-check"));await c.sleep(80);
 if(!document.querySelector(".confirmation-actions .primary").disabled)throw Error("Missing consent gate");
 const job=(await c.invoke("get_current_job")).job;if(job.processing!==null||!job.currentPlanId)throw Error("Unexpected plan");
 c.click(".policy-details summary");if(!document.querySelector(".policy-popover").innerText.includes("最多尝试 5 次"))throw Error("Policy missing");c.click(".policy-details summary");
 return {consentRequired:true,text:document.querySelector(".scope-summary").innerText};
 })()`);
  await shot("3");
  results.processing = await run(`(async()=>{
 const c=window._uiCheck;c.click(".confirm-check input");await c.sleep(50);c.click(".confirmation-actions .primary");
 const job=await c.wait(async()=>{const j=(await c.invoke("get_current_job")).job;return j?.processing&&j.canRelease?j:null;});
 if(job.processing.succeeded!==3||job.processing.skipped!==1||job.state!=="completed")throw Error(JSON.stringify(job));
 const page=await c.invoke("get_result_page",{jobId:job.jobId,query:{offset:0,limit:200,inspection:"all",processing:"all",search:"",expectedRevision:null}});
 const landscape=page.items.find(i=>i.location.displayPath.endsWith("landscape.jpg"));
 if(landscape.processing.output.info.width!==533||landscape.processing.output.info.height!==800)throw Error("Incorrect ratio dimensions");
 await c.sleep(150);c.click(".audit-heading .text-button");await c.sleep(50);if(document.querySelectorAll(".audit-row").length!==5)throw Error("Missing complete records");
 c.click(".audit-heading .text-button");return {counts:job.processing,landscape:landscape.processing.output.info};
 })()`);
  await shot("4");
  results.rules = await run(`(async()=>{
 const c=window._uiCheck;c.click(".completion-actions .primary");await c.wait(()=>document.querySelector(".rule-library"));
 if((await c.invoke("get_current_job")).job!==null)throw Error("Task not released");
 const before=await c.invoke("list_rules");const name="UI-验收-"+Date.now();
 c.click(".rule-library");c.click(".dialog-actions .primary");await c.wait(()=>document.querySelector(".rule-dialog [role=alert]"));await c.input(".rule-dialog>label>input",name);c.click(".dialog-actions .primary");
 const saved=await c.wait(async()=>{const store=await c.invoke("list_rules");return store.rules.find(r=>r.name===name);});
 await c.sleep(100);const update=[...document.querySelectorAll(".dialog-actions button")].find(e=>e.textContent==="更新规则");if(update.disabled)throw Error("Update unavailable");update.click();
 await c.wait(async()=>(await c.invoke("list_rules")).rules.find(r=>r.id===saved.id)?.revision===2);await c.sleep(100);c.click(".dialog-actions .text-danger");
 await c.wait(async()=>(await c.invoke("list_rules")).rules.length===before.rules.length);
 c.click('[aria-label="关闭规则库"]');return {invalidNameFeedback:true,created:true,updated:true,deleted:true};
 })()`);
  results.zip = await run(`(async()=>{
 const c=window._uiCheck;
 await window.__TAURI_INTERNALS__.invoke("plugin:event|emit",{event:"tauri://drag-drop",payload:{paths:["Z:/project/ImageTransformer/.work/ui-v011-samples/sample.zip"],position:{x:0,y:0}}});
 await c.wait(()=>!document.querySelector(".import-actions .primary").disabled);c.click(".import-actions .primary");
 let job=await c.wait(async()=>{const j=(await c.invoke("get_current_job")).job;return j?.canRelease?j:null;});
 if(job.scan.noncompliant!==1)throw Error("ZIP scan");
 await c.wait(()=>!document.querySelector(".scan-action-end .primary").disabled);c.click(".scan-action-end .primary");await c.wait(()=>document.querySelector(".confirm-check"));
 if(!document.querySelector(".confirmation-cards").innerText.includes("ZIP"))throw Error("ZIP overwrite warning missing");
 c.click(".confirm-check input");await c.sleep(50);c.click(".confirmation-actions .primary");
 job=await c.wait(async()=>{const j=(await c.invoke("get_current_job")).job;return j?.processing&&j.canRelease?j:null;});
 if(job.sourceCommit!=="committed"||job.processing.succeeded!==1)throw Error(JSON.stringify(job));
 await c.sleep(100);c.click(".theme-toggle button:last-child");await c.sleep(50);
 if(document.documentElement.dataset.theme!=="dark")throw Error("Dark theme failed");
 return {commit:job.sourceCommit,counts:job.processing};
 })()`);
  await shot("4-dark");
  results.window = await run(`(async()=>{
 const c=window._uiCheck;const before=[innerWidth,innerHeight];c.click('[aria-label="最大化或还原窗口"]');await c.sleep(250);const maximized=[innerWidth,innerHeight];c.click('[aria-label="最大化或还原窗口"]');await c.sleep(250);const restored=[innerWidth,innerHeight];
 if(before[0]===maximized[0]&&before[1]===maximized[1])throw Error("Maximize did not work");
 if(before[0]!==restored[0]||before[1]!==restored[1])throw Error("Restore mismatch");
 c.click(".completion-actions .primary");await c.sleep(100);
 const errors=[...document.querySelectorAll("[role=alert]")].map(e=>e.textContent);if(errors.length)throw Error(JSON.stringify(errors));
 return {before,maximized,restored,errors};
 })()`);
  await fs.writeFile(
    "docs/screenshots/ui-v0.1.1/native-flow.json",
    JSON.stringify(results, null, 2),
  );
  console.log(JSON.stringify(results, null, 2));
} finally {
  socket.close();
}
