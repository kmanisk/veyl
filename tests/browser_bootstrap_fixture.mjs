// Run the exact new-chat DOM adapter against a network-isolated Brave document,
// using the actual Rust bootstrap state machine for admission and receipts.
import {spawn,spawnSync} from "node:child_process";
import {mkdtemp,readFile,rm} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import assert from "node:assert/strict";
const chunks=[];for await(const chunk of process.stdin)chunks.push(chunk);
const f=JSON.parse(Buffer.concat(chunks).toString());
const source=await readFile(new URL("../browser-extension/bootstrap.js",import.meta.url),"utf8");
const profile=await mkdtemp(join(tmpdir(),"veyl-bootstrap-fixture-"));
const env={...process.env,HOME:profile,XDG_CONFIG_HOME:join(profile,"config"),XDG_CACHE_HOME:join(profile,"cache")};
delete env.DISPLAY;delete env.WAYLAND_DISPLAY;delete env.SWAYSOCK;
const child=spawn(process.argv[2],["--headless","--ozone-platform=headless","--disable-gpu","--disable-background-networking",
  "--disable-component-update","--disable-extensions","--disable-sync","--no-proxy-server",
  "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost","--password-store=basic","--no-first-run",
  "--no-default-browser-check","--remote-debugging-port=0","--user-data-dir="+join(profile,"data"),"about:blank"],{env,stdio:"ignore"});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,label,timeout=12000){
  const end=Date.now()+timeout;
  while(Date.now()<end){try{const v=await fn();if(v)return v;}catch{}await delay(100);}
  throw Error("Fixture timed out: "+label);
}
const url="https://chatgpt.com/";
const dst="99999999-9999-4999-8999-999999999999";
const html=`<!doctype html><body><main id="messages"></main><form><textarea id="prompt-textarea">Preserve this draft</textarea><button data-testid="send-button">Send</button></form>
<script>
window.sent=[];const input=document.querySelector("#prompt-textarea");
const button=document.querySelector('[data-testid="send-button"]');
input.addEventListener("input",()=>button.disabled=!input.value.trim());
document.querySelector("form").addEventListener("submit",e=>{
 e.preventDefault();if(!input.value.trim())return;
 const id=crypto.randomUUID(),prompt=input.value;sent.push({id,prompt});
 history.pushState({}, "", "/c/${dst}");
 const node=document.createElement("article");node.dataset.messageAuthorRole="user";node.dataset.messageId=id;
 const p=document.createElement("p");p.className="whitespace-pre-wrap";p.textContent=prompt;node.append(p);messages.append(node);
 input.value="";button.disabled=true;
});</script></body>`;
let ws;
function native(action,conversation,fields={}){
 const data=Buffer.from(JSON.stringify({action,conversation,...fields})),header=Buffer.alloc(4);header.writeUInt32LE(data.length);
 const out=spawnSync(f.binary,["goal","browser","native","--config",f.config],{input:Buffer.concat([header,data]),timeout:5000,maxBuffer:32768});
 assert.equal(out.status,0,out.stderr?.toString());assert.equal(out.stdout.length,out.stdout.readUInt32LE()+4);
 return JSON.parse(out.stdout.subarray(4));
}
try{
 const port=await until(async()=>Number((await readFile(join(profile,"data","DevToolsActivePort"),"utf8")).split("\n")[0]),"DevTools");
 const page=await until(async()=>(await(await fetch("http://127.0.0.1:"+port+"/json/list",{signal:AbortSignal.timeout(2000)})).json()).find(p=>p.type==="page"),"page");
 ws=new WebSocket(page.webSocketDebuggerUrl);
 await new Promise((resolve,reject)=>{const timer=setTimeout(()=>reject(Error("CDP connection timeout")),5000);ws.onopen=()=>{clearTimeout(timer);resolve();};ws.onerror=()=>{clearTimeout(timer);reject(Error("CDP connection failed"));};});
 let serial=0;const pending=new Map(),exceptions=[];
 function send(method,params={}){
   return new Promise((resolve,reject)=>{const id=++serial,timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout "+method));},20000);pending.set(id,{resolve,reject,timer});ws.send(JSON.stringify({id,method,params}));});
 }
 ws.onmessage=event=>{
   const m=JSON.parse(event.data);
   if(m.id&&pending.has(m.id)){const {resolve,reject,timer}=pending.get(m.id);pending.delete(m.id);clearTimeout(timer);if(m.error)reject(Error(m.error.message));else resolve(m.result);return;}
   if(m.method==="Runtime.exceptionThrown")exceptions.push(m.params.exceptionDetails.text);
   if(m.method==="Fetch.requestPaused"){
     const {requestId,request}=m.params;
     if(request.url===url)void send("Fetch.fulfillRequest",{requestId,responseCode:200,responseHeaders:[{name:"Content-Type",value:"text/html; charset=utf-8"}],body:Buffer.from(html).toString("base64")});
     else void send("Fetch.failRequest",{requestId,errorReason:"BlockedByClient"});
   }
 };
 async function ev(expression){const r=await send("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true});if(r.exceptionDetails)throw Error("Evaluation failed: "+JSON.stringify(r.exceptionDetails));return r.result.value;}
 await send("Runtime.enable");await send("Page.enable");await send("Fetch.enable",{patterns:[{urlPattern:"*"}]});
 await send("Page.navigate",{url});await until(()=>ev("!!window.sent"),"blank chat loaded");
 await ev(source);
 const claim=native("launch",f.ticket);
 assert.equal(claim.status,"bootstrap_dispatch");
 assert.equal(native("bootstrap_check",f.ticket,{id:claim.id}).status,"authorized");
 assert.equal(native("bootstrap_check",f.ticket,{id:claim.id}).status,"denied");
 const invoke=(selection=null)=>ev("bootstrapPage("+JSON.stringify(claim.prompt)+","+claim.deadline*1000+","+JSON.stringify(selection)+")");
 assert.equal((await invoke()).status,"draft_present");
 assert.equal(await ev("sent.length"),0);
 // Test the actual positive effect after simulating an explicit draft clear.
 // The same authorization is used within this fixture; production never retries.
 await ev("document.getElementById('prompt-textarea').value=''");
 // A whitespace-only draft is still operator data, not an empty composer.
 await ev("document.getElementById('prompt-textarea').value='  '");
 assert.equal((await invoke()).status,"draft_present");
 assert.equal(await ev("sent.length"),0);
 assert.equal(await ev("document.getElementById('prompt-textarea').value"),"  ");
 await ev("document.getElementById('prompt-textarea').value=''");
 // Current provider exchange markers cannot be mistaken for a fresh chat,
 // even when the old per-message UUID attributes are absent.
 await ev(`document.getElementById("messages").innerHTML='<section data-turn-key="aaaaaaaa-1111-4111-8111-111111111111"><div data-content-search-unit-key="t:user">Existing turn</div></section>'`);
 assert.equal((await invoke()).status,"blank_chat_unavailable");
 assert.equal(await ev("sent.length"),0);
 assert.equal(await ev("document.getElementById('prompt-textarea').value"),"");
 await ev("document.getElementById('messages').replaceChildren()");
 const selection={model:"Fixture Model",effort:"high"};
 assert.equal((await invoke(selection)).status,"provider_selection_changed");
 assert.equal(await ev("sent.length"),0);
 assert.equal(await ev("document.getElementById('prompt-textarea').value"),"");
 // A conversation-like wrapper must not impersonate provider-owned controls,
 // even before the first message exists. Never send on this false match.
 await ev(`(()=>{const wrapper=document.createElement("article");wrapper.id="spoofed-provider";
   wrapper.innerHTML='<button data-testid="model-switcher-dropdown-button">Fixture Model</button><button data-composer-navigation-target="reasoning" data-selected-reasoning-effort="high">High</button>';
   document.body.append(wrapper);return true})()`);
 assert.equal((await invoke(selection)).status,"provider_selection_changed");
 assert.equal(await ev("sent.length"),0);
 assert.equal(await ev("document.getElementById('prompt-textarea').value"),"");
 await ev("document.getElementById('spoofed-provider').remove()");
 await ev(`(()=>{const model=document.createElement("button");model.type="button";model.dataset.testid="model-switcher-dropdown-button";model.textContent="Other Model";document.body.append(model);const effort=document.createElement("button");effort.type="button";effort.dataset.composerNavigationTarget="reasoning";effort.dataset.selectedReasoningEffort="high";effort.textContent="High";document.body.append(effort);return true})()`);
 assert.equal((await invoke(selection)).status,"provider_selection_changed");
 assert.equal(await ev("sent.length"),0);
 await ev("document.querySelector('[data-testid=model-switcher-dropdown-button]').textContent='Fixture Model'");
 // Change the visible effort during composer insertion: do not click Send.
 await ev(`document.getElementById("prompt-textarea").addEventListener("input",()=>document.querySelector('[data-composer-navigation-target=reasoning]').dataset.selectedReasoningEffort="low",{once:true})`);
 assert.equal((await invoke(selection)).status,"provider_selection_changed");
 assert.equal(await ev("sent.length"),0);
 // Local fixture only: simulate operator clearing the draft and restoring the selection.
 await ev("document.getElementById('prompt-textarea').value='';document.querySelector('[data-composer-navigation-target=reasoning]').dataset.selectedReasoningEffort='high'");
 const receipt=await invoke(selection);
 assert.equal(receipt.status,"observed",JSON.stringify(receipt));
 assert.equal(receipt.conversation,dst);
 assert.equal(await ev("sent.length"),1);
 const ack=native("bootstrap_ack",f.ticket,{id:claim.id,destination:dst,user:receipt.user});
 assert.equal(ack.status,"acknowledged");assert.equal(ack.remaining,1);
 assert.equal(native("status",dst).status,"armed");
 assert.equal(native("status",f.ticket).status,"goal_moved");
 assert.notEqual((await invoke()).status,"observed");
 assert.equal(await ev("sent.length"),1);
 assert.deepEqual(exceptions,[]);
 console.log("PASS: selection mismatch and mid-insertion change refused; isolated Brave fresh-chat composer, exact accepted user message, budget-preserving Rust rebind, no second send");
}finally{ws?.close();child.kill("SIGTERM");if(child.exitCode===null)await Promise.race([new Promise(r=>child.once("exit",r)),delay(3000)]);if(child.exitCode===null)child.kill("SIGKILL");await rm(profile,{recursive:true,force:true});}
