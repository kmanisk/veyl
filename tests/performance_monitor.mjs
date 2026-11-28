// Comparable, on-demand browser benchmark against the same disposable fixture.
import {spawn} from "node:child_process";
import {mkdtemp, readFile, rm} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import assert from "node:assert/strict";
const chunks=[];
for await(const c of process.stdin) chunks.push(c);
const url=Buffer.concat(chunks).toString().trim();
assert.match(url,/^http:\/\/127\.0\.0\.1:\d+\/dashboard\/login#pair=[a-f0-9]{48}$/);
const candidate=process.argv[3]==="candidate";
const profile=await mkdtemp(join(tmpdir(),"veyl-perf-browser-"));
const child=spawn(process.argv[2],["--headless","--incognito","--ozone-platform=headless","--disable-gpu","--disable-background-networking","--disable-component-update","--disable-extensions","--no-proxy-server","--password-store=basic","--no-first-run","--no-default-browser-check","--remote-debugging-port=0","--user-data-dir="+profile,"about:blank"],{stdio:"ignore"});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,timeout=8000){const end=Date.now()+timeout;while(Date.now()<end){try{const v=await fn();if(v)return v}catch{}await delay(80)}throw Error("Browser condition timed out")}
let ws;
try{
 const port=await until(async()=>Number((await readFile(join(profile,"DevToolsActivePort"),"utf8")).split("\n")[0]));
 const page=await until(async()=>(await(await fetch("http://127.0.0.1:"+port+"/json/list")).json()).find(p=>p.type==="page"));
 ws=new WebSocket(page.webSocketDebuggerUrl);
 await new Promise((r,j)=>{ws.onopen=r;ws.onerror=j});
 let serial=0;const pending=new Map();let requests={};const errors=[];
 ws.onmessage=e=>{
  const m=JSON.parse(e.data);
  if(m.method==="Network.requestWillBeSent"){
   const path=new URL(m.params.request.url).pathname;
   if(path.startsWith("/dashboard/api/")) requests[path]=(requests[path]||0)+1;
  }
  if(m.method==="Runtime.exceptionThrown")errors.push(m.params.exceptionDetails.text);
  if(m.id&&pending.has(m.id)){const {res,rej,t}=pending.get(m.id);clearTimeout(t);pending.delete(m.id);m.error?rej(Error(JSON.stringify(m.error))):res(m.result)}
 };
 const send=(method,params={})=>new Promise((res,rej)=>{const id=++serial,t=setTimeout(()=>{pending.delete(id);rej(Error(method+" timeout"))},4000);pending.set(id,{res,rej,t});ws.send(JSON.stringify({id,method,params}))});
 async function ev(expression){const r=await send("Runtime.evaluate",{expression,returnByValue:true});if(r.exceptionDetails)throw Error("Evaluation failed: "+JSON.stringify(r.exceptionDetails));return r.result.value}
 await send("Network.enable");await send("Runtime.enable");await send("Performance.enable");
 await send("Page.navigate",{url});
 await until(()=>ev("typeof liveInitialized!=='undefined' && liveInitialized && document.querySelectorAll('#audit-rows tr[data-call-id]').length === 32"));
 await ev("window.perfMutations={metrics:0,activity:0}; window.perfObserver=new MutationObserver(rs=>{for(const r of rs){if(r.target.id==='metrics')perfMutations.metrics++;if(r.target.id==='audit-rows')perfMutations.activity++}}); perfObserver.observe(document.querySelector('#metrics'),{childList:true});perfObserver.observe(document.querySelector('#audit-rows'),{childList:true})");
 async function windowSample(tab,ms){
  await ev("document.querySelector('nav a[href=\"#"+tab+"\"]').click()");
  await delay(600);
  requests={};
  await ev("perfMutations.metrics=0;perfMutations.activity=0");
  const before=Object.fromEntries((await send("Performance.getMetrics")).metrics.map(x=>[x.name,x.value]));
  await delay(ms);
  const after=Object.fromEntries((await send("Performance.getMetrics")).metrics.map(x=>[x.name,x.value]));
  return {ms,requests:{...requests},mutations:await ev("perfMutations"),task_ms:Math.round((after.TaskDuration-before.TaskDuration)*1000),js_heap_bytes:after.JSHeapUsedSize};
 }
 const overview=await windowSample("health",11000);
 const activity=await windowSample("audit",10000);
 // Test the exact no-work hidden-tab contract and immediate activity refresh.
 await ev("Object.defineProperty(document,'hidden',{configurable:true,get:()=>true});document.dispatchEvent(new Event('visibilitychange'))");
 await delay(300);
 requests={};
 await delay(3000);
 const hidden={requests:{...requests},timer_stopped:candidate?await ev("liveTimer===undefined"):false};
 assert.equal(Object.values(hidden.requests).reduce((a,b)=>a+b,0),0);
 if(candidate) assert.equal(hidden.timer_stopped,true);
 await ev("Object.defineProperty(document,'hidden',{configurable:true,get:()=>false});document.dispatchEvent(new Event('visibilitychange'))");
 await until(()=>Object.entries(requests).some(([p,v])=>p.endsWith("/activity")&&v>0));
 await ev("delete document.hidden");
 if(candidate){
  assert.ok((overview.requests["/dashboard/api/status"]||0)<=2,JSON.stringify(overview));
  assert.ok((activity.requests["/dashboard/api/activity"]||0)<=5,JSON.stringify(activity));
  assert.equal(activity.mutations.activity,0,JSON.stringify(activity));
  assert.equal(overview.mutations.metrics,0,JSON.stringify(overview));
  assert.equal(await ev("(()=>{const was=activityActive;activityActive=true;const d=liveDelay();activityActive=was;return d})()"),1000);
  // User-selected row remains the same DOM node through an unchanged refresh.
  await ev("window.savedActivityRow=document.querySelector('#audit-rows tr')");
  await until(()=>ev("!liveBusy"));
  await ev("loadActivity()");
  await delay(500);
  assert.equal(await ev("savedActivityRow===document.querySelector('#audit-rows tr')"),true);
 }
 assert.deepEqual(errors,[]);
 console.log(JSON.stringify({overview,activity,hidden}));
}finally{if(ws)ws.close();child.kill("SIGTERM");await Promise.race([new Promise(r=>child.once("exit",r)),delay(2500)]);await rm(profile,{recursive:true,force:true,maxRetries:3})}
