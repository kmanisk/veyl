import {spawn,spawnSync} from "node:child_process";
import {mkdtemp,readFile,rm,mkdir,copyFile,readdir,writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import assert from "node:assert/strict";
const chunks=[];for await(const c of process.stdin)chunks.push(c);
const f=JSON.parse(Buffer.concat(chunks).toString());
const base=await mkdtemp(join(tmpdir(),"veyl-integrated-profile-"));
const env={...process.env,HOME:base,XDG_CONFIG_HOME:join(base,"config"),XDG_CACHE_HOME:join(base,"cache")};
delete env.DISPLAY;delete env.WAYLAND_DISPLAY;delete env.SWAYSOCK;
env.XDG_RUNTIME_DIR=join(base,"runtime");
await mkdir(env.XDG_RUNTIME_DIR,{mode:0o700});
const swayConfig=join(base,"sway.conf");
await writeFile(swayConfig,"output * resolution 1024x768\nseat seat0 fallback true\n");
const compositor=spawn("/usr/bin/sway",["--unsupported-gpu","-c",swayConfig],{
 env:{...env,WLR_BACKENDS:"headless",WLR_HEADLESS_OUTPUTS:"1",WLR_RENDERER:"pixman",WLR_LIBINPUT_NO_DEVICES:"1"},
 stdio:"ignore"
});
let child,ws;
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,label,timeout=15000){const end=Date.now()+timeout;while(Date.now()<end){try{const v=await fn();if(v)return v;}catch{}await delay(150);}throw Error("Timed out: "+label);}
function installObservedShell(){
 document.querySelector("#messages").outerHTML=`<main data-app-shell-main-surface><div data-thread-find-target="conversation"><section data-turn-key="aaaaaaaa-1111-4111-8111-111111111111"><div data-content-search-unit-key="t:user">Question</div><div data-content-search-unit-key="t:assistant"><div class="markdown">Answer</div><button aria-label="Copy">Copy</button></div></section></div></main>`;
 document.querySelector("form").outerHTML=`<form data-chatgpt-composer><div contenteditable="true" role="textbox" data-composer-markdown></div><button data-composer-navigation-target="reasoning" data-selected-reasoning-effort="max" type="button">Max</button></form>`;
}
try{
 env.WAYLAND_DISPLAY=await until(async()=> (await readdir(env.XDG_RUNTIME_DIR)).find(x=>/^wayland-\d+$/.test(x)),"isolated Wayland compositor");
 child=spawn(process.argv[2],["--new-window","--ozone-platform=wayland","--disable-gpu","--disable-background-networking","--disable-component-update","--disable-sync","--no-proxy-server",
 "--host-resolver-rules=MAP chatgpt.com 127.0.0.1:"+f.port+", MAP * ~NOTFOUND, EXCLUDE localhost",
 "--ignore-certificate-errors-spki-list="+f.pin,"--password-store=basic","--no-first-run","--no-default-browser-check",
 "--disable-extensions-except="+f.extension,"--load-extension="+f.extension,"--remote-debugging-port=0","--user-data-dir="+join(base,"data"),"about:blank"],{env,stdio:"ignore"});
 const port=await until(async()=>Number((await readFile(join(base,"data","DevToolsActivePort"),"utf8")).split("\n")[0]),"DevTools");
 const page=await until(async()=>(await(await fetch("http://127.0.0.1:"+port+"/json/list",{signal:AbortSignal.timeout(2000)})).json()).find(p=>p.type==="page"),"page");
 ws=new WebSocket(page.webSocketDebuggerUrl);
 await new Promise((resolve,reject)=>{const timer=setTimeout(()=>reject(Error("CDP connection timeout")),5000);ws.onopen=()=>{clearTimeout(timer);resolve();};ws.onerror=()=>{clearTimeout(timer);reject(Error("CDP connection failed"));};});
 let serial=0;const pending=new Map();
 ws.onmessage=event=>{const m=JSON.parse(event.data);if(m.id&&pending.has(m.id)){const {resolve,reject,timer}=pending.get(m.id);pending.delete(m.id);clearTimeout(timer);if(m.error)reject(Error(m.error.message));else resolve(m.result);}};
 function send(method,params={},sessionId){return new Promise((resolve,reject)=>{const id=++serial,timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout "+method));},10000);pending.set(id,{resolve,reject,timer});ws.send(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})}));});}
 async function ev(expression){const r=await send("Runtime.evaluate",{expression,awaitPromise:true,returnByValue:true});if(r.exceptionDetails)throw Error("Evaluation failed "+JSON.stringify(r.exceptionDetails));return r.result.value;}
 const worker=await until(async()=>(await send("Target.getTargets")).targetInfos.find(t=>t.type==="service_worker"&&/^chrome-extension:\/\/[a-p]{32}\/background\.js$/.test(t.url)),"extension");
 const id=new URL(worker.url).hostname;
 const bundle=spawnSync(f.binary,["goal","browser","bundle",join(base,"bundle"),id,"--config",f.config],{encoding:"utf8",timeout:5000});
 assert.equal(bundle.status,0,bundle.stderr);
 for(const name of ["Brave-Origin","Brave-Browser"]){const dir=join(env.XDG_CONFIG_HOME,"BraveSoftware",name,"NativeMessagingHosts");await mkdir(dir,{recursive:true,mode:0o700});await copyFile(JSON.parse(bundle.stdout).manifest,join(dir,"org.veyl.goal_browser.json"));}
 await send("Page.navigate",{url:"chrome-extension://"+id+"/popup.html"});
 await until(()=>ev("Boolean(document.getElementById('start')&&chrome.runtime?.id)"),"popup");
 assert.equal(await ev('chrome.permissions.contains({origins:["https://chatgpt.com/*"]})'),true);
 // Create an actual normal window through Chromium's public extension API.
 // A CDP extension document is not necessarily associated with an action
 // popup or a normal visible browser window under headless Wayland.
 const initial="https://chatgpt.com"+(f.source??("/c/"+f.conversation));
 const window=await ev("chrome.windows.create({url:"+JSON.stringify(initial)+",type:'normal',focused:true})");
 assert.ok(Number.isInteger(window?.id)&&window.id>=0,"No actual isolated browser window");
 const tab=await until(async()=>{
   const tabs=await ev("chrome.tabs.query({windowId:"+window.id+"})");
   return tabs.find(t=>t.active&&t.url===initial);
 },"actual isolated source tab",8000);
 await until(()=>ev("chrome.tabs.get("+tab.id+").then(t=>t.status==='complete'&&t.url==="+JSON.stringify(initial)+")"),"initial fixture");
 await until(async()=>await ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},func:()=>!!document.querySelector('[data-testid=copy-turn-action-button]')}).then(x=>x[0]?.result)"),"local HTTPS fixture ready");
 await ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},files:['controller.js']})");
 if (f.generated_export) {
   const results = await ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},func:"+
     "(async()=>{const outcomes=[]; for(const nth of [1,2,3,4]){"+
     "const r=await fetch('/fixture-export?nth='+nth,{method:'POST'}); outcomes.push(await r.json());"+
     "}return outcomes;})}).then(x=>x[0].result)");
   assert.deepEqual(results.map(result=>result.isError),[false,false,false,true],JSON.stringify(results));
   console.log("PASS: actual extension exports three same-chat originals through native messaging");
 } else if (f.capture_transcript) {
   const control = command => ev("chrome.tabs.sendMessage(" + tab.id +
     ",{type:'veyl-control',command:" + JSON.stringify(command) + "})");
   if (f.capture_transcript === "shell") {
     await ev("chrome.scripting.executeScript({target:{tabId:" + tab.id +
       "},func:" + installObservedShell.toString() + "})");
   }
   const denied = await control("capture-transcript");
   assert.notEqual(denied.saved, true);
   assert.equal((await control("pause")).status, "paused");
   const captured = await control("capture-transcript");
   assert.equal(captured.status, "transcript_captured", JSON.stringify(captured));
   assert.equal((await control("capture-transcript")).duplicate, true);
   console.log("PASS: actual extension captures one paused settled turn, preserving budget and delivery state");
 } else if(f.pin_selection){
   const control=command=>ev("chrome.tabs.sendMessage("+tab.id+",{type:'veyl-control',command:"+JSON.stringify(command)+"})");
   if(f.pin_selection==="shell"){
     await ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},func:"+installObservedShell.toString()+"})");
     await ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},func:()=>{"+
       "document.body.insertAdjacentHTML('beforeend','<div role=\"menu\" data-testid=\"composer-intelligence-picker-content\"><div><button role=\"menuitemradio\" aria-checked=\"true\">Current test model</button><button role=\"menuitemradio\" aria-checked=\"false\">Older model<br>Leaving soon</button><button role=\"menuitemradio\" hidden>Hidden item</button><div inert aria-hidden=\"true\"><button role=\"menuitemradio\" aria-checked=\"true\">Inactive picker view</button></div><button role=\"menuitemradio\" style=\"visibility:hidden\">CSS hidden</button></div></div>');}})");
     const choices=await control("provider-choices");
     assert.equal(choices.status,"provider_choices");
     assert.deepEqual(choices.provider_choices,[
       {label:"Current test model",selected:true,available:true},
       {label:"Older model Leaving soon",selected:false,available:true}
     ]);
     assert.equal((await control("pause")).status,"paused");
     const script=func=>ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},func:"+func+"})");
     await script("()=>document.querySelector('[aria-label=Copy]').remove()");
     assert.equal((await control("pin-selection")).status,"selection_page_not_settled");
     await script("()=>document.querySelector('[data-content-search-unit-key=\\\"t:assistant\\\"] .markdown').insertAdjacentHTML('beforeend','<button aria-label=\\\"Copy\\\">Fake</button>')");
     assert.equal((await control("pin-selection")).status,"selection_page_not_settled");
     await script("()=>document.querySelector('[data-content-search-unit-key=\\\"t:assistant\\\"]').insertAdjacentHTML('beforeend','<button aria-label=\\\"Copy\\\">Copy</button>')");
     await script("()=>document.querySelector('[role=menu]').hidden=true");
     assert.equal((await control("inspect-provider-picker")).status,"open_picker_to_inspect");
     await script("()=>document.querySelector('[role=menu]').hidden=false");
     await delay(200);
     await script("()=>document.querySelector('[role=menu]').hidden=true");
     const snapshot=await control("inspect-provider-picker");
     assert.equal(snapshot.status,"provider_choices_captured");
     assert.deepEqual(snapshot.provider_choices,choices.provider_choices);
     assert.equal((await control("collect-provider-views")).status,"provider_collection_started");
     await script("()=>document.querySelector('[role=menu]').hidden=false");
     await delay(250);
     await script("()=>{const menu=document.querySelector('[role=menu]');menu.innerHTML='<button role=\"menuitemradio\" aria-checked=\"false\">Legacy fixture model</button><button role=\"menuitemradio\" aria-disabled=\"true\">Unavailable fixture</button>';}");
     await delay(250);
     // Reopening an identical visible section does not add another snapshot.
     await script("()=>document.querySelector('[role=menu]').hidden=true");
     await delay(100);
     await script("()=>document.querySelector('[role=menu]').hidden=false");
     await delay(200);
     await script("()=>document.querySelector('[role=menu]').hidden=true");
     const collection=await control("collect-provider-views");
     assert.equal(collection.status,"provider_views_collected");
     assert.deepEqual(collection.provider_views,[choices.provider_choices,[
       {label:"Legacy fixture model",selected:false,available:true},
       {label:"Unavailable fixture",selected:false,available:false}
     ]]);
     // Collection is single-use. A fresh session is capped at eight views.
     // Set the first section while hidden, so reopening cannot legitimately
     // sample the earlier two-row view before the one-row test sections.
     await script("()=>document.querySelector('[role=menu]').innerHTML='<button role=\"menuitemradio\">Fixture section 0</button>'");
     assert.equal((await control("collect-provider-views")).status,"provider_collection_started");
     await script("()=>document.querySelector('[role=menu]').hidden=false");
     for(let i=0;i<10;i++){
       await script("()=>document.querySelector('[role=menu]').innerHTML='<button role=\"menuitemradio\">Fixture section "+i+"</button>'");
       await delay(150);
     }
     await script("()=>document.querySelector('[role=menu]').hidden=true");
     const bounded=await control("collect-provider-views");
     assert.equal(bounded.status,"provider_views_collected");
     assert.equal(bounded.provider_views.length,8);
     assert.deepEqual(bounded.provider_views,Array.from({length:8},(_,i)=>
       [{label:"Fixture section "+i,selected:false,available:true}]));
     await script("()=>document.querySelector('[role=menu]').innerHTML='<button role=\"menuitemradio\" aria-checked=\"true\">Current test model</button>'");
     const wait=await ev("chrome.tabs.sendMessage("+tab.id+",{type:'veyl-control',command:'pin-selection',wait_for_picker:true})");
     assert.equal(wait.status,"open_picker_to_pin");
     await script("()=>document.querySelector('[role=menu]').hidden=false");
     const pin=await until(async()=>{
       const result=await control("status");
       return result.selection?.model==="Current test model"?result:null;
     },"live-like model pin through native host");
     assert.deepEqual(pin.selection,{model:"Current test model",effort:"max"});
     assert.equal(pin.paused,true);
     console.log("PASS: observed provider shell and multiline picker, readable settled evidence and no sends");
   }else{
   await ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},func:()=>{"+
     "document.querySelectorAll('[data-testid=model-switcher-dropdown-button],[data-composer-navigation-target=reasoning]').forEach(n=>n.remove());"+
     "document.body.insertAdjacentHTML('beforeend', '<button data-testid=\"model-switcher-dropdown-button\">Verified fixture</button><button data-composer-navigation-target=\"reasoning\" data-selected-reasoning-effort=\"max\">Max</button>');}})");
   assert.equal((await control("pin-selection")).status,"selection_requires_paused");
   assert.equal((await control("pause")).status,"paused");
   const pin=await control("pin-selection");
   assert.equal(pin.status,"selection_pinned");
   assert.deepEqual(pin.selection,{model:"Verified fixture",effort:"max"});
   assert.equal(pin.paused,true);
   console.log("PASS: actual extension pins visible model and effort via native host in exact project scope");
   }
 }else if(f.safe_reopen){
   // The CDP page is an extension document, not the service worker.
   // Exercise the worker's real reopen function via its own target.
   const attached=await send("Target.attachToTarget",{targetId:worker.targetId,flatten:true});
   const workerEval=async expression=>{
     const r=await send("Runtime.evaluate",{expression,awaitPromise:true,returnByValue:true},attached.sessionId);
     if(r.exceptionDetails)throw Error("Worker evaluation failed "+JSON.stringify(r.exceptionDetails));
     return r.result.value;
   };
   const control=command=>ev("chrome.tabs.sendMessage("+tab.id+",{type:'veyl-control',command:"+JSON.stringify(command)+"})");
   const route=JSON.stringify(initial);
   const select=(source,raw=initial)=>workerEval("selectOpenPaused("+JSON.stringify(raw)+","+source+")");
   if(f.background_reopen)
     assert.equal((await select(tab.id)).status,"reload_requires_paused_receipt");
   assert.equal((await control("pause")).paused,true);
   assert.equal((await workerEval("reopenPaused("+route+","+tab.id+")")).status,"reopen_already_open");
   const blank=await ev("chrome.tabs.create({windowId:"+window.id+",url:'about:blank',active:true})");
   await ev("chrome.tabs.remove("+tab.id+")");
   await until(async()=>!(await ev("chrome.tabs.query({windowId:"+window.id+"})")).some(t=>t.id===tab.id),"closed enrolled tab");
   if(f.background_reopen)
     assert.equal((await select(blank.id)).status,"open_chat_not_found");
   const opened=await workerEval("reopenPaused("+route+","+blank.id+","+Boolean(f.background_reopen)+")");
   assert.equal(opened.status,"reopen_requested");
   assert.equal(opened.paused,true);
   assert.equal(opened.remaining,2);
   const restored=await until(async()=>(await ev("chrome.tabs.query({windowId:"+window.id+"})")).find(t=>t.url===initial&&t.status==="complete"),"exact reopened chat");
   assert.equal(restored.active,!f.background_reopen,"explicit placement must preserve focus when requested");
   if(f.background_reopen){
     const selected=await ev("chrome.tabs.get("+blank.id+")");
     assert.equal(selected.active,true);
     assert.equal(restored.index,selected.index+1);
     // Exact existing route, without reload or loss of a pending draft.
     const script=func=>ev("chrome.scripting.executeScript({target:{tabId:"+restored.id+"},func:"+func+"}).then(x=>x[0]?.result)");
     await script("()=>{document.querySelector('#prompt-textarea').value='Unsaved fixture draft';window.__veylOpenMarker=1;return true}");
     assert.equal((await select(blank.id,initial+"/")).status,"open_chat_route_changed");
     const duplicate=await ev("chrome.tabs.create({windowId:"+window.id+",url:"+route+",active:false})");
     await until(()=>ev("chrome.tabs.get("+duplicate.id+").then(t=>t.status==='complete')"),"duplicate fixture chat");
     assert.equal((await select(blank.id)).status,"open_chat_ambiguous");
     assert.equal((await ev("chrome.tabs.get("+blank.id+")")).active,true);
     await ev("chrome.tabs.remove("+duplicate.id+")");
     const focused=await select(blank.id);
     assert.equal(focused.status,"open_chat_selected");
     assert.equal(focused.paused,true);
     assert.equal(focused.remaining,2);
     assert.equal((await ev("chrome.tabs.get("+restored.id+")")).active,true);
     assert.equal(await script("()=>window.__veylOpenMarker"),1);
     assert.equal(await script("()=>document.querySelector('#prompt-textarea').value"),"Unsaved fixture draft");
     assert.equal((await ev("chrome.tabs.query({windowId:"+window.id+"})")).length,2);
     console.log("PASS: explicit existing paused tab selection, duplicate and route mismatch refusal, no reload or draft loss");
     // Move only this disposable fixture tab; the production selection action
     // must not move it, reload it, or activate a different conversation.
     const other=await ev("chrome.windows.create({tabId:"+restored.id+",type:'normal',focused:true})");
     const otherBlank=await ev("chrome.tabs.create({windowId:"+other.id+",url:'about:blank',active:true})");
     assert.equal((await ev("chrome.tabs.get("+restored.id+")")).active,false);
     await ev("chrome.windows.update("+window.id+",{focused:true})");
     assert.equal((await select(blank.id)).status,"open_chat_other_window");
     const cross=await workerEval("selectOpenPaused("+route+","+blank.id+",true)");
     const targetWindow=await ev("chrome.windows.get("+other.id+")");
     assert.equal(cross.status,targetWindow.focused?"open_chat_selected":"open_chat_selected_unfocused");
     assert.equal(cross.paused,true);
     assert.equal(cross.remaining,2);
     const after=await ev("chrome.tabs.get("+restored.id+")");
     assert.equal(after.windowId,other.id);
     assert.equal(after.active,true);
     assert.equal((await ev("chrome.tabs.get("+otherBlank.id+")")).active,false);
     assert.equal(await script("()=>window.__veylOpenMarker"),1);
     assert.equal(await script("()=>document.querySelector('#prompt-textarea').value"),"Unsaved fixture draft");
     assert.equal((await ev("chrome.tabs.query({windowId:"+window.id+"})")).length,1);
     assert.equal((await ev("chrome.tabs.query({windowId:"+other.id+"})")).length,2);
     console.log("Cross-window focus confirmed:",targetWindow.focused);
     console.log("PASS: explicitly select paused chat in another window, no move/reload/send or draft loss");
   }
   await delay(1000);
   await ev("chrome.scripting.executeScript({target:{tabId:"+restored.id+"},files:['controller.js']})");
   const status=await ev("chrome.tabs.sendMessage("+restored.id+",{type:'veyl-control',command:'status'})");
   assert.equal(status.status,"paused");
   assert.equal(status.local_status,"idle");
   assert.equal(status.remaining,2);
   console.log("PASS: closed "+(f.project_scope?"project":"standard")+" chat reopened at exact route, no automatic continuation or duplicate tab");
 }else if(f.safe_reload){
   const control=command=>ev("chrome.tabs.sendMessage("+tab.id+",{type:'veyl-control',command:"+JSON.stringify(command)+"})");
   const page=func=>ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},func:"+func+"}).then(x=>x[0]?.result)");
   const shell=f.safe_reload==="shell";
   if(shell)await page(installObservedShell.toString());
   const editor=shell?"document.querySelector('[data-composer-markdown]').textContent":"document.querySelector('#prompt-textarea').value";
   const writeDraft=value=>page("()=>{window.__veylReloadMarker=1;"+editor+"="+JSON.stringify(value)+";return true}");
   assert.equal((await control("safe-reload")).status,"reload_requires_paused_receipt");
   assert.equal((await control("pause")).paused,true);
   await writeDraft("Unsaved draft");
   assert.equal((await control("safe-reload")).status,"reload_page_not_settled");
   assert.equal(await page("()=>"+editor),"Unsaved draft");
   await writeDraft(" ");
   assert.equal((await control("safe-reload")).status,"reload_page_not_settled");
   assert.equal(await page("()=>"+editor)," ");

   await writeDraft("");
   if(shell){
     await page("()=>document.querySelector('[data-composer-markdown]').innerHTML='<p><br></p><p><br></p>'");
     assert.equal((await control("safe-reload")).status,"reload_page_not_settled");
     assert.equal(await page("()=>document.querySelector('[data-composer-markdown]').childElementCount"),2);
     await page("()=>document.querySelector('[data-composer-markdown]').innerHTML='<p><br class=\"ProseMirror-trailingBreak\"></p>'");
   }
   await page("()=>{const alert=document.createElement('div');alert.id='fixture-alert';alert.setAttribute('role','alert');alert.textContent='Usage limit reached';document.body.append(alert);return true}");
   assert.equal((await control("safe-reload")).status,"reload_page_not_settled");
   await page("()=>{document.querySelector('#fixture-alert').remove();const busy=document.createElement('button');busy.id='fixture-busy';busy.dataset.testid='stop-button';busy.textContent='Stop';document.body.append(busy);return true}");
   assert.equal((await control("safe-reload")).status,"reload_page_not_settled");
   await page("()=>{document.querySelector('#fixture-busy').remove();return true}");
   assert.equal(await page("()=>window.__veylReloadMarker"),1);
   const reload=await control("safe-reload").catch(()=>null);
   if(reload)assert.equal(reload.status,"reload_requested");
   await until(()=>ev("chrome.tabs.get("+tab.id+").then(t=>t.status==='complete'&&t.url==="+JSON.stringify(initial)+")"),"reloaded exact source");
   await until(()=>page("()=>window.__veylReloadMarker===undefined&&!!document.querySelector('[data-testid=copy-turn-action-button]')"),"new document after verified reload");
   await delay(1500);
   await ev("chrome.scripting.executeScript({target:{tabId:"+tab.id+"},files:['controller.js']})");
   const status=await control("status");
   assert.equal(status.status,"paused");assert.equal(status.remaining,2);assert.equal(status.local_status,"idle");
   console.log("PASS: actual extension reloads exact paused "+(shell?"current shell":"legacy project document")+
     ", no draft loss, busy/limit refusal, no automatic resume or send");
 }else{
 const started=await ev("chrome.tabs.sendMessage("+tab.id+",{type:'veyl-control',command:'start'})");
 assert.equal(started.status,"observing_enrolled_chat");
 if(f.expect_park){
   await until(async()=>{
     const r=await ev("chrome.tabs.sendMessage("+tab.id+",{type:'veyl-control',command:'status'})");
     return r?.local_status==="project_home_unavailable"&&r.remaining===1;
   },"foreign project link parked without claim",12000);
   assert.equal((await ev("chrome.tabs.query({windowId:"+window.id+"})")).length,1);
   console.log("PASS: actual extension refuses a wrong-project link, preserves remaining budget and opens no tab");
 }else{
 let state;
 try {state=await until(()=>{
   const out=spawnSync(f.binary,["goal","browser","status",f.destination,"--config",f.config],{encoding:"utf8",timeout:5000});
   if(out.status!==0)return false;
   const entry=JSON.parse(out.stdout);
   return entry.delivery?.phase==="bootstrap_delivered"&&entry.remaining===0&&(!f.generation_queue||!entry.slot)?entry:false;
 },"new chat exact receipt",30000);
 }catch(error){
   console.error("Source controller status:",JSON.stringify(await ev("chrome.tabs.sendMessage("+tab.id+",{type:'veyl-control',command:'status'})").catch(()=>null)));
   console.error("Fixture tabs:",JSON.stringify(await ev("chrome.tabs.query({windowId:"+window.id+"}).then(t=>t.map(x=>({id:x.id,active:x.active,url:x.url,status:x.status})))").catch(()=>null)));
   const status=spawnSync(f.binary,["goal","browser","status",f.conversation,"--config",f.config],{encoding:"utf8",timeout:5000});
   console.error("Source ledger:",status.stdout);
   const destination=spawnSync(f.binary,["goal","browser","status",f.destination,"--config",f.config],{encoding:"utf8",timeout:5000});
   console.error("Destination ledger:",destination.stdout);
   const tabs=await ev("chrome.tabs.query({windowId:"+window.id+"})");
   const dst=tabs.find(t=>t.url?.endsWith("/c/"+f.destination));
   if(dst){
     console.error("Destination controller:",JSON.stringify(await ev("chrome.tabs.sendMessage("+dst.id+",{type:'veyl-control',command:'status'})").catch(e=>String(e))));
     console.error("Destination visible structure:",JSON.stringify(await ev("chrome.scripting.executeScript({target:{tabId:"+dst.id+"},func:()=>({visibility:document.visibilityState,roles:[...document.querySelectorAll('[data-message-author-role]')].map(n=>n.dataset.messageAuthorRole),busy:!!document.querySelector('[data-testid=stop-button]'),alerts:document.querySelectorAll('[role=alert]').length,copy:document.querySelectorAll('[data-testid=copy-turn-action-button]').length})})").catch(e=>String(e))));
   }

   throw error;
 }
 assert.equal(state.goal,f.goal);
 if(f.project_scope){
   assert.equal(state.project_scope,f.project_scope);
   const tabs=await ev("chrome.tabs.query({windowId:"+window.id+"})");
   assert.ok(tabs.some(t=>t.active&&t.url.includes("/g/"+f.project_scope+"-fixture/c/"+f.destination)));
 }
 console.log("PASS: actual Brave extension + Rust native host + MCP fixture, "+(f.project_scope?"same-project":"standard")+" automatic new-chat rotation, two sends total");
 }
 }
 }catch(error){console.error("Integrated fixture:",error);throw error;}finally{
 ws?.close();
 for(const proc of [child,compositor].filter(Boolean)){
   if(proc.exitCode===null){proc.kill("SIGTERM");await Promise.race([new Promise(r=>proc.once("exit",r)),delay(3000)]);}
   if(proc.exitCode===null)proc.kill("SIGKILL");
 }
 await rm(base,{recursive:true,force:true,maxRetries:5,retryDelay:200});
}
