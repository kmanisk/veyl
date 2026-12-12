// Real paired browser exercises the local extension UI through actual requests.
import {spawn} from "node:child_process";
import {mkdtemp, readFile, rm} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import assert from "node:assert/strict";
const chunks=[];
for await(const chunk of process.stdin) chunks.push(chunk);
const fixture=JSON.parse(Buffer.concat(chunks).toString());
assert.match(fixture.url,/^http:\/\/127\.0\.0\.1:\d+\/dashboard\/login#pair=[a-f0-9]{48}$/);
const profile=await mkdtemp(join(tmpdir(),"veyl-extension-browser-"));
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
  let serial=0; let navEpoch=0; const pending=new Map(); const exceptions=[];
  ws.onmessage=event=>{
    const m=JSON.parse(event.data);
    if(m.method==="Page.frameNavigated" && !m.params.frame.parentId)navEpoch++;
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
  await send("Page.enable");
  await send("Page.navigate",{url:fixture.url});
  await until(()=>ev("!document.querySelector('#dashboard')?.hidden && !!document.querySelector('[role=tab][aria-selected=true]')"),"pair");
  await ev("document.querySelector('nav a[href=\"#servers\"]').click()");
  await until(()=>ev("!byId('extension-manager').hidden && byId('extension-inventory').children.length"),"extension inventory");
  assert.equal(await ev("byId('extension-inventory').textContent"),"No configured extensions.");
  // Approve in the browser, never by calling the backend directly.
  await ev("window.confirm=()=>true");
  async function submit(key,values) {
    const startEpoch=navEpoch;
    await ev(`extensionAction.value=${JSON.stringify(key)};extensionAction.dispatchEvent(new Event('change'));`);
    const entered=await ev(`${JSON.stringify(values)}.forEach((v,i)=>{const el=byId('extension-input-'+i);el.value=v;el.dispatchEvent(new Event('input'));}); Array.from(byId('extension-fields').querySelectorAll('input,textarea'),x=>x.value)`);
    assert.deepEqual(entered,values,"entered fields");
    assert.equal(await ev("byId('extension-submit').form?.id"),"extension-form");
    await ev("byId('extension-submit').click()");
    try {
      const done=await until(()=>ev("(!extensionBusy && !byId('extension-review').hidden) ? 'done' : ''").then(v=>v || (navEpoch!==startEpoch ? 'reloaded' : '')),key);
      if (done==="reloaded") {
        await until(()=>ev("!document.querySelector('#dashboard')?.hidden && !byId('extension-manager').hidden && byId('extension-inventory').children.length"),"reload dashboard");
        const preserved=await ev("({action:extensionAction.value,values:Array.from(byId('extension-fields').querySelectorAll('input,textarea'),x=>x.value)})");
        assert.equal(preserved.action,key,"preserved action across reload");
        assert.deepEqual(preserved.values,values,"preserved fields across reload");
        await ev("window.confirm=()=>true");
        await ev("byId('extension-submit').click()");
        await until(()=>ev("!extensionBusy && !byId('extension-review').hidden"),key+" after reload");
      }
    } catch(error) {
      const state=await ev("({status:byId('extension-status').textContent,notice:byId('notice').textContent,busy:extensionBusy,review:byId('extension-review').hidden,disabled:byId('extension-submit').disabled,valid:extensionForm.checkValidity(),fields:Array.from(byId('extension-fields').querySelectorAll('input'),x=>({valid:x.validity.valid,length:x.value.length})),action:extensionAction.value})");
      throw Error(error.message+" "+JSON.stringify(state)+" JS exceptions "+JSON.stringify(exceptions));
    }
  }
  async function apply(label) {
    await ev("byId('extension-approval-actions').querySelector('button').click()");
    await until(()=>ev("!extensionBusy && byId('extension-status').textContent==='Operation completed.'"),label);
    await until(()=>ev("!byId('extension-review').hidden"),label+" receipt");
  }
  await submit("skill plan",[fixture.skill]);
  assert.equal(await ev("JSON.parse(byId('extension-result').textContent).approved"),false);
  assert.equal(await ev("request('extensions').then(x=>x.skills.length)"),0);
  await apply("install skill");
  await until(()=>ev("byId('extension-inventory').textContent.includes('demo · Skill · disabled')"),"skill disabled");
  await submit("native plan",["native",fixture.native]);
  assert.equal(await ev("JSON.parse(byId('extension-result').textContent).provider_id"),"native");
  await apply("register native");
  await until(()=>ev("byId('extension-inventory').textContent.includes('native · Native · disabled')"),"native disabled");
  await submit("native probe",["native"]);
  assert.ok(await ev("Object.hasOwn(JSON.parse(byId('extension-result').textContent).tools,'echo')"));
  await apply("approve native");
  await until(()=>ev("byId('extension-inventory').textContent.includes('native · Native · enabled')"),"native enabled");
  await submit("provider grant",["primary","native","echo"]);
  await apply("grant native");
  await submit("config plan",[fixture.config]);
  assert.equal(await ev("byId('extension-selection').querySelectorAll('input').length"),2);
  assert.equal(await ev("byId('extension-selection').querySelectorAll('input:checked').length"),0);
  await ev("byId('extension-selection').querySelector('input').click()");
  await apply("selective config import");
  await until(()=>ev("byId('extension-inventory').textContent.includes('alpha · http · disabled')"),"alpha imported");
  assert.equal(await ev("byId('extension-inventory').textContent.includes('beta · http')"),false);
  // Editing fields invalidates a pending review. No old approval button survives.
  await submit("native plan",["unused",fixture.native]);
  await ev("byId('extension-input-0').value='changed';byId('extension-input-0').dispatchEvent(new Event('input'))");
  assert.equal(await ev("byId('extension-review').hidden"),true);
  assert.equal(await ev("byId('extension-approval-actions').children.length"),0);
  await send("Emulation.setDeviceMetricsOverride",{width:390,height:844,deviceScaleFactor:1,mobile:true});
  assert.ok(await ev("document.documentElement.scrollWidth<=window.innerWidth+1"));
  assert.deepEqual(exceptions,[]);
  console.log("EXTENSION_BROWSER_REVIEW_SELECTION_LIFECYCLE_PASS");
} finally {
  if(ws)ws.close();
  child.kill("SIGTERM");
  await Promise.race([new Promise(r=>child.once("exit",r)),delay(3000)]);
  await rm(profile,{recursive:true,force:true,maxRetries:3});
}
