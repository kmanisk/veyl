// Real paired browser exercises managed goal admission, operator answer and receipt display.
import {spawn} from "node:child_process";
import {mkdtemp, readFile, rm} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import assert from "node:assert/strict";
const chunks=[];
for await(const chunk of process.stdin) chunks.push(chunk);
const fixture=JSON.parse(Buffer.concat(chunks).toString());
assert.match(fixture.url,/^http:\/\/127\.0\.0\.1:\d+\/dashboard\/login#pair=[a-f0-9]{48}$/);
const profile=await mkdtemp(join(tmpdir(),"veyl-goal-browser-"));
const child=spawn(process.argv[2],["--headless","--incognito","--ozone-platform=headless","--disable-gpu",
  "--disable-background-networking","--disable-component-update","--disable-extensions",
  "--no-proxy-server","--password-store=basic","--no-first-run","--no-default-browser-check",
  "--remote-debugging-port=0","--user-data-dir="+profile,"about:blank"],{stdio:"ignore"});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,label,timeout=10000) {
  const end=Date.now()+timeout;
  while(Date.now()<end) {
    try {const v=await fn();if(v)return v;}catch{}
    await delay(100);
  }
  throw Error("Browser condition timed out: "+label);
}
let ws;
try {
  const port=await until(async()=>Number((await readFile(join(profile,"DevToolsActivePort"),"utf8")).split("\n")[0]),"DevTools");
  const page=await until(async()=>(await(await fetch("http://127.0.0.1:"+port+"/json/list")).json()).find(p=>p.type==="page"),"page");
  ws=new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve,reject)=>{ws.onopen=resolve;ws.onerror=reject;});
  let serial=0; const pending=new Map(); const exceptions=[];
  ws.onmessage=event=>{
    const m=JSON.parse(event.data);
    if(m.method==="Runtime.exceptionThrown")exceptions.push(m.params.exceptionDetails.text);
    if(m.id&&pending.has(m.id)){const {resolve,reject,timer}=pending.get(m.id);pending.delete(m.id);clearTimeout(timer);if(m.error)reject(Error("CDP command failed"));else resolve(m.result);}
  };
  function send(method,params={}) {
    return new Promise((resolve,reject)=>{
      const id=++serial,timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout"));},5000);
      pending.set(id,{resolve,reject,timer});ws.send(JSON.stringify({id,method,params}));
    });
  }
  async function ev(expression) {
    const r=await send("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true});
    if(r.exceptionDetails)throw Error("Page evaluation failed");
    return r.result.value;
  }
  await send("Runtime.enable");
  await send("Page.navigate",{url:fixture.url});
  await until(()=>ev("!document.querySelector('#dashboard')?.hidden && !!document.querySelector('[role=tab][aria-selected=true]')"),"pair");

  await ev("document.querySelector('nav a[href=\"#goals\"]').click()");
  await until(()=>ev("Array.from(byId('goals-list').querySelectorAll('button')).some(b=>b.textContent==='ask browser fixture')"),"goal list");
  await ev("Array.from(byId('goals-list').querySelectorAll('button')).find(b=>b.textContent==='ask browser fixture').click()");
  await until(()=>ev("!!byId('goal-detail').querySelector('form')"),"start form");
  await ev(`(()=>{const f=byId('goal-detail').querySelector('form');f.parentElement.open=true;const a=f.querySelectorAll('input[type=text]');a[0].value=${JSON.stringify(fixture.runner)};a[1].value=${JSON.stringify(fixture.digest)};f.querySelectorAll('input[type=number]')[1].value='60';f.querySelector('input[required][type=checkbox]').checked=true;f.requestSubmit();return true})()`);
  await until(()=>ev("byId('goal-detail').textContent.includes('Choose fixture value') && !!byId('goal-detail').querySelector('form')"),"operator question",15000);
  await ev("(()=>{const f=byId('goal-detail').querySelector('form');f.parentElement.open=true;f.querySelector('input[type=text]').value='Use verified fixture';f.querySelector('input[required][type=checkbox]').checked=true;f.requestSubmit();return true})()");
  await until(()=>ev("byId('goal-detail').textContent.includes('Independent review required') && byId('goal-detail').textContent.includes('Captured receipt') && byId('goal-detail').textContent.includes('Answer: Use verified fixture')"),"review gate",15000);
  assert.deepEqual(exceptions,[]);
  console.log("GOAL_AUTONOMY_BROWSER_ANSWER_RECEIPT_PASS");
} finally {
  if(ws)ws.close();
  child.kill("SIGTERM");
  await Promise.race([new Promise(r=>child.once("exit",r)),delay(3000)]);
  await rm(profile,{recursive:true,force:true,maxRetries:3});
}
