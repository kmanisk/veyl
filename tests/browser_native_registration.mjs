// Verify that actual Brave loads the exact MV3 extension and its registered
// native host in a disposable browser profile. Never open ChatGPT or sign in.
import {spawn,spawnSync} from "node:child_process";
import {mkdtemp,readFile,rm,mkdir,copyFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join,resolve} from "node:path";
import assert from "node:assert/strict";
const chunks=[];for await(const chunk of process.stdin)chunks.push(chunk);
const f=JSON.parse(Buffer.concat(chunks).toString());
const base=await mkdtemp(join(tmpdir(),"veyl-extension-native-"));
const extension=resolve("browser-extension");
const env={...process.env,HOME:base,XDG_CONFIG_HOME:join(base,"config"),XDG_CACHE_HOME:join(base,"cache")};
delete env.DISPLAY;delete env.WAYLAND_DISPLAY;delete env.SWAYSOCK;
const child=spawn(process.argv[2],["--headless","--ozone-platform=headless","--disable-gpu",
  "--disable-background-networking","--disable-component-update","--disable-sync","--no-proxy-server",
  "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost","--password-store=basic","--no-first-run",
  "--no-default-browser-check","--disable-extensions-except="+extension,"--load-extension="+extension,
  "--remote-debugging-port=0","--user-data-dir="+join(base,"data"),"about:blank"],{env,stdio:"ignore"});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,label,timeout=12000){
  const end=Date.now()+timeout;
  while(Date.now()<end){try{const v=await fn();if(v)return v;}catch{}await delay(150);}
  throw Error("Timed out: "+label);
}
let ws;
try{
  const port=await until(async()=>Number((await readFile(join(base,"data","DevToolsActivePort"),"utf8")).split("\n")[0]),"DevTools");
  const page=await until(async()=>(await(await fetch("http://127.0.0.1:"+port+"/json/list",{signal:AbortSignal.timeout(2000)})).json()).find(p=>p.type==="page"),"page");
  ws=new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>reject(Error("CDP connection timeout")),5000);
    ws.onopen=()=>{clearTimeout(timer);resolve();};
    ws.onerror=()=>{clearTimeout(timer);reject(Error("CDP connection failed"));};
  });
  let serial=0;const pending=new Map();
  ws.onmessage=event=>{const m=JSON.parse(event.data);if(m.id&&pending.has(m.id)){
    const {resolve,reject,timer}=pending.get(m.id);pending.delete(m.id);clearTimeout(timer);
    if(m.error)reject(Error(m.error.message));else resolve(m.result);}};
  function send(method,params={},sessionId){
    return new Promise((resolve,reject)=>{
      const id=++serial,timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout: "+method));},6000);
      pending.set(id,{resolve,reject,timer});ws.send(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})}));
    });
  }
  const worker=await until(async()=>(await send("Target.getTargets")).targetInfos.find(
    t=>t.type==="service_worker"&&/^chrome-extension:\/\/[a-p]{32}\/background\.js$/.test(t.url)),"exact extension service worker");
  const id=new URL(worker.url).hostname;
  console.log("Fixture extension worker:",id);
  const bundle=spawnSync(f.binary,["goal","browser","bundle",join(base,"bundle"),id,"--config",f.config],{
    encoding:"utf8",timeout:5000});
  assert.equal(bundle.status,0,bundle.stderr);
  const manifest=JSON.parse(bundle.stdout).manifest;
  // Browser distributions use different product directory names. Both paths
  // are inside the disposable fixture HOME, never the user's real profile.
  for(const name of ["Brave-Origin","Brave-Browser"]){
    const dir=join(env.XDG_CONFIG_HOME,"BraveSoftware",name,"NativeMessagingHosts");
    await mkdir(dir,{recursive:true,mode:0o700});await copyFile(manifest,join(dir,"org.veyl.goal_browser.json"));
  }
  await send("Runtime.enable");
  await send("Page.navigate",{url:"chrome-extension://"+id+"/popup.html"});
  await until(async()=>{
    const r=await send("Runtime.evaluate",{expression:"Boolean(document.getElementById('start') && chrome.runtime?.id)",returnByValue:true});
    return r.result.value;
  },"exact extension popup");
  console.log("Opened isolated extension popup");
  const reply=await send("Runtime.evaluate",{expression:`new Promise(resolve=>chrome.runtime.sendNativeMessage("org.veyl.goal_browser",{action:"status",conversation:${JSON.stringify(f.conversation)}},result=>resolve({result,error:chrome.runtime.lastError?.message||null})))`,awaitPromise:true,returnByValue:true});
  assert.ok(!reply.exceptionDetails,JSON.stringify(reply.exceptionDetails));
  assert.equal(reply.result.value.error,null,JSON.stringify(reply.result.value));
  assert.equal(reply.result.value.result.status,"armed");
  console.log("PASS: exact unpacked extension, actual browser native messaging, isolated registration");
  // CDP opens the extension document as a tab, not the real action popup.
  // Preserve the no-sender.tab policy rather than weakening it for this fixture.
  const queue=await send("Runtime.evaluate",{expression:`new Promise(resolve=>chrome.runtime.sendNativeMessage("org.veyl.goal_browser",{action:"prepared"},result=>resolve({result,error:chrome.runtime.lastError?.message||null})))`,awaitPromise:true,returnByValue:true});
  assert.ok(!queue.exceptionDetails,JSON.stringify(queue.exceptionDetails));
  assert.equal(queue.result.value.error,null);
  assert.deepEqual(queue.result.value.result.entries.map(e=>e.ticket),[f.ticket]);
  console.log("PASS: actual browser native prepared queue lookup without dispatch");
}finally{
  ws?.close();child.kill("SIGTERM");
  if(child.exitCode===null)await Promise.race([new Promise(r=>child.once("exit",r)),delay(3000)]);
  if(child.exitCode===null)child.kill("SIGKILL");
  await rm(base,{recursive:true,force:true});
}
