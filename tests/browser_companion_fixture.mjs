// Real isolated Chromium document, exact extension controller, actual Rust
// native-message process. CDP only supplies an offline fixture and the
// browser's message-channel test seam. No account or network session is used.
import {spawn, spawnSync} from "node:child_process";
import {mkdtemp, readFile, rm} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import assert from "node:assert/strict";
const chunks=[];
for await(const chunk of process.stdin) chunks.push(chunk);
const f=JSON.parse(Buffer.concat(chunks).toString());
const controller=await readFile(new URL("../browser-extension/controller.js",import.meta.url),"utf8");
const profile=await mkdtemp(join(tmpdir(),"veyl-browser-fixture-"));
const env={...process.env,HOME:profile,XDG_CONFIG_HOME:join(profile,"config"),XDG_CACHE_HOME:join(profile,"cache")};
delete env.DISPLAY;delete env.WAYLAND_DISPLAY;delete env.SWAYSOCK;
const child=spawn(process.argv[2],["--headless","--ozone-platform=headless","--disable-gpu","--disable-background-networking",
  "--disable-component-update","--disable-extensions","--disable-sync","--no-proxy-server",
  "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost","--password-store=basic","--no-first-run",
  "--no-default-browser-check","--remote-debugging-port=0","--user-data-dir="+join(profile,"data"),"about:blank"],
  {env,stdio:"ignore",detached:true});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,label,timeout=12000){
  const end=Date.now()+timeout;
  while(Date.now()<end){try{const v=await fn();if(v)return v;}catch{} await delay(100);}
  throw Error("Fixture timed out: "+label);
}
const url="https://chatgpt.com"+(f.project?"/g/g-p-fixture":"")+"/c/"+f.conversation;
const user="11111111-1111-4111-8111-111111111111";
const assistant="22222222-2222-4222-8222-222222222222";
const html=`<!doctype html><body><main id="messages">
<article><div data-message-author-role="user" data-message-id="${user}"><p>Fixture</p></div></article>
<article><div data-message-author-role="assistant" data-message-id="${assistant}">Initial fixture reply</div><button data-testid="copy-turn-action-button">Copy</button></article></main>
<form><textarea id="prompt-textarea">Existing user draft</textarea><button data-testid="send-button" disabled>Send</button></form>
<script>
window.sent=[];
const input=document.querySelector("#prompt-textarea");
const button=document.querySelector('[data-testid="send-button"]');
input.addEventListener("input",()=>button.disabled=!input.value.trim());
document.querySelector("form").addEventListener("submit",e=>{
  e.preventDefault();
  if(!input.value.trim())return;
  const id=crypto.randomUUID(), prompt=input.value;
  sent.push({id,prompt});
  const article=document.createElement("article");
  const node=document.createElement("div");
  node.dataset.messageAuthorRole="user";node.dataset.messageId=id;
  const p=document.createElement("p");p.className="whitespace-pre-wrap";p.textContent=prompt;
  node.append(p);article.append(node);messages.append(article);
  input.value="";button.disabled=true;
  const stop=document.createElement("button");stop.dataset.testid="stop-button";stop.textContent="Stop";document.body.append(stop);
});
window.finishFixture=()=>{document.querySelector('[data-testid="stop-button"]')?.remove();
  const article=document.createElement("article"),node=document.createElement("div"),copy=document.createElement("button");
  node.dataset.messageAuthorRole="assistant";node.dataset.messageId=crypto.randomUUID();node.textContent="Fixture response";
  copy.dataset.testid="copy-turn-action-button";copy.textContent="Copy";
  article.append(node,copy);messages.append(article);
};
</script></body>`;
let ws,closing=false;
const requests=[],background=new Set(),backgroundErrors=[];
function backgroundCall(promise){
  const task=promise.catch(error=>{if(!closing)backgroundErrors.push(String(error));});
  background.add(task);void task.then(()=>background.delete(task));
}
function signalFixture(signal){
  if(!child.pid)return;
  try{process.kill(-child.pid,signal);}catch(error){if(error.code!=="ESRCH")throw error;}
}
try{
  const port=await until(async()=>Number((await readFile(join(profile,"data","DevToolsActivePort"),"utf8")).split("\n")[0]),"DevTools");
  const page=await until(async()=>(await(await fetch("http://127.0.0.1:"+port+"/json/list")).json()).find(p=>p.type==="page"),"page");
  ws=new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve,reject)=>{ws.onopen=resolve;ws.onerror=reject;});
  let serial=0;const pending=new Map(),exceptions=[];
  function send(method,params={}){
    return new Promise((resolve,reject)=>{
      const id=++serial,timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout"));},6000);
      pending.set(id,{resolve,reject,timer});ws.send(JSON.stringify({id,method,params}));
    });
  }
  function native(req){
    const data=Buffer.from(JSON.stringify(req)),header=Buffer.alloc(4);header.writeUInt32LE(data.length);
    const out=spawnSync(f.binary,["goal","browser","native","--config",f.config],
      {input:Buffer.concat([header,data]),timeout:5000,maxBuffer:32768});
    if(out.status!==0 || out.stdout.length<4)throw Error("Native fixture failed");
    const size=out.stdout.readUInt32LE();assert.equal(out.stdout.length,size+4);
    const result=JSON.parse(out.stdout.subarray(4));requests.push([req.action,result.status]);
    return result;
  }
  ws.onmessage=event=>{
    const m=JSON.parse(event.data);
    if(m.id&&pending.has(m.id)){const {resolve,reject,timer}=pending.get(m.id);pending.delete(m.id);clearTimeout(timer);if(m.error)reject(Error("CDP error"));else resolve(m.result);return;}
    if(m.method==="Runtime.exceptionThrown")exceptions.push(m.params.exceptionDetails.text);
    if(closing)return;
    if(m.method==="Fetch.requestPaused"){
      const {requestId,request}=m.params;
      if(request.url===url)backgroundCall(send("Fetch.fulfillRequest",{requestId,responseCode:200,responseHeaders:[{name:"Content-Type",value:"text/html; charset=utf-8"}],body:Buffer.from(html).toString("base64")}));
      else backgroundCall(send("Fetch.failRequest",{requestId,errorReason:"BlockedByClient"}));
    }
    if(m.method==="Runtime.bindingCalled"&&m.params.name==="__fixtureNative"){
      const {key,request}=JSON.parse(m.params.payload);
      let result;try{result=native(request);}catch{result={ok:false,status:"fixture_error"};}
      backgroundCall(send("Runtime.evaluate",{expression:"__resolveNative("+JSON.stringify(key)+","+JSON.stringify(result)+")"}));
    }
  };
  async function ev(expression){
    const r=await send("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true});
    if(r.exceptionDetails)throw Error("Fixture evaluation failed");
    return r.result.value;
  }
  await send("Runtime.enable");await send("Page.enable");
  await send("Runtime.addBinding",{name:"__fixtureNative"});
  await send("Fetch.enable",{patterns:[{urlPattern:"*"}]});
  await send("Page.navigate",{url});
  await until(()=>ev("!!window.finishFixture"),"fixture loaded");
  await ev(`(()=>{
    let seq=0;const pending=new Map();
    window.__resolveNative=(key,value)=>{pending.get(key)?.(value);pending.delete(key);};
    window.chrome={runtime:{id:"fixture",onMessage:{addListener(fn){window.__listener=fn;}},
      sendMessage(msg){return new Promise(resolve=>{const key=++seq;pending.set(key,resolve);__fixtureNative(JSON.stringify({key,request:msg.request}));});}}};
    window.__control=(command,resume_paused=false)=>new Promise(resolve=>{
      if(__listener({type:"veyl-control",command,resume_paused},{id:"fixture"},resolve)!==true)resolve(null);
    });
    return true;
  })()`);
  await ev(controller);
  if(f.pin){
    assert.equal((await ev("__control('pause')")).status,"paused");
    await ev(`document.querySelector('#messages article').insertAdjacentHTML('beforeend',
      '<div data-model-picker-view><button role="menuitemradio">Untrusted option</button></div>')`);
    assert.equal((await ev("__control('provider-choices')"))?.status,"provider_choices_unavailable");
    await ev(`document.body.insertAdjacentHTML('beforeend',
      '<div id="picker" data-model-picker-view role="menu"><button role="menuitemradio" aria-checked="true">Fixture Model</button><button role="menuitemradio" aria-disabled="true">Unavailable</button></div>')`);
    const menu=await ev("__control('provider-choices')");
    assert.deepEqual(menu.provider_choices,[
      {label:"Fixture Model",selected:true,available:true},
      {label:"Unavailable",selected:false,available:false},
    ]);
    await ev("document.getElementById('picker').remove()");
    await ev(`document.body.insertAdjacentHTML('beforeend',
      '<button data-testid="model-switcher-dropdown-button">Fixture Model</button><button data-composer-navigation-target="reasoning" data-selected-reasoning-effort="max">Max</button>')`);
    assert.equal((await ev("__control('pin-selection')")).status,"selection_page_not_settled");
    await ev("document.querySelector('#prompt-textarea').value=''");
    const result=await ev("__control('pin-selection')");
    assert.equal(result.status,"selection_pinned");
    assert.deepEqual(result.selection,{model:"Fixture Model",effort:"max"});
    assert.equal(await ev("sent.length"),0);
    assert.deepEqual(requests.filter(([a])=>a!=="status").map(([a])=>a),["pause","pin_selection"]);
    console.log("PASS: visible catalog and exact paused pin without send or resume");
  }else if(f.rotation){
    assert.equal((await ev("__control('recover-rotation')")).status,"receipt_not_proven");
    const install=prompt=>ev("(()=>{const node=document.createElement('div');node.dataset.messageAuthorRole='user';node.dataset.messageId='33333333-3333-4333-8333-333333333333';node.textContent="+JSON.stringify(prompt)+";document.querySelector('#messages').replaceChildren(node);return true})()");
    await install(f.rotation.prompt.replace("Continue toward","Incorrect text toward"));
    assert.equal((await ev("__control('recover-rotation')")).ok,false);
    await install(f.rotation.prompt);
    await ev("document.querySelector('#messages').append(document.querySelector('#messages').firstElementChild.cloneNode(true))");
    assert.equal((await ev("__control('recover-rotation')")).status,"receipt_not_proven");
    await install(f.rotation.prompt);
    const result=await ev("__control('recover-rotation')");
    assert.equal(result.status,"rotation_recovered");assert.equal(result.remaining,1);assert.equal(result.paused,true);
    assert.equal(await ev("sent.length"),0);
    assert.equal(await ev("document.querySelector('#prompt-textarea').value"),"Existing user draft");
    assert.equal((await ev("__control('recover-rotation')")).ok,false);
    assert.ok(!requests.some(([a])=>a==="claim"||a==="check"||a==="bootstrap_check"));
    console.log("PASS: exact missing rotation receipt recovered, no replay, draft preserved");
  }else if(f.lost){
    // A previously authorized but unacknowledged send must not reload,
    // even with a settled-looking page and explicitly paused ledger.
    assert.equal((await ev("__control('pause')")).paused,true);
    await ev("document.querySelector('#prompt-textarea').value=''");
    assert.equal((await ev("__control('safe-reload')")).status,"reload_requires_paused_receipt");
    await ev("document.querySelector('#prompt-textarea').value='Existing user draft'");
    assert.equal((await ev("__control('recover-receipt')")).status,"receipt_not_proven");
    const install=prompt=>ev("(()=>{const article=document.createElement('article'),node=document.createElement('div');node.dataset.messageAuthorRole='user';node.dataset.messageId='33333333-3333-4333-8333-333333333333';node.textContent="+JSON.stringify(prompt)+";article.append(node);document.querySelector('#messages').append(article);return true})()");
    await install("Wrong text");
    assert.equal((await ev("__control('recover-receipt')")).status,"receipt_not_proven");
    await ev("document.querySelector('#messages').lastElementChild.remove()");
    await install(f.lost.prompt);
    const previous=await ev("document.querySelector('[data-message-author-role=assistant]').dataset.messageId");
    await ev("document.querySelector('[data-message-author-role=assistant]').dataset.messageId='44444444-4444-4444-8444-444444444444'");
    assert.equal((await ev("__control('recover-receipt')")).status,"receipt_not_proven");
    await ev("document.querySelector('[data-message-author-role=assistant]').dataset.messageId="+JSON.stringify(previous));
    const result=await ev("__control('recover-receipt')");
    assert.equal(result.status,"receipt_recovered");assert.equal(result.remaining,1);assert.equal(result.paused,true);
    assert.equal(await ev("sent.length"),0);
    assert.equal(await ev("document.querySelector('#prompt-textarea').value"),"Existing user draft");
    assert.equal((await ev("__control('recover-receipt')")).status,"no_recoverable_receipt");
    assert.equal(requests.filter(([a])=>a==="recover_ack").length,1);
    assert.ok(!requests.some(([a])=>a==="claim"||a==="check"));
    console.log("PASS: exact missing receipt recovered, no replay, mismatches rejected, draft preserved");
  }else{
  const beforeSurface=await ev("__control('status')");
  assert.equal(beforeSurface.provider_surface.remaining_provider_quota,null);
  assert.equal(beforeSurface.provider_surface.model,null);
  assert.equal(beforeSurface.provider_surface.effort,null);
  // Conversation content and turn wrappers cannot stand in for provider UI.
  await ev(`(()=>{const wrapper=document.createElement("article");wrapper.id="spoofed-provider";
    wrapper.innerHTML='<button data-testid="model-switcher-dropdown-button">Fake model</button><button data-composer-navigation-target="reasoning" data-selected-reasoning-effort="high">High</button>';
    document.body.append(wrapper);return true})()`);
  const spoof=await ev("__control('status')");
  assert.equal(spoof.provider_surface.model,null);
  assert.equal(spoof.provider_surface.effort,null);
  await ev("document.getElementById('spoofed-provider').remove()");
  await ev(`(()=>{const model=document.createElement("button");model.dataset.testid="model-switcher-dropdown-button";model.textContent="Fixture Model";document.body.append(model);const effort=document.createElement("button");effort.dataset.composerNavigationTarget="reasoning";effort.dataset.selectedReasoningEffort="high";effort.textContent="High";document.body.append(effort);return true})()`);
  const observed=await ev("__control('status')");
  assert.equal(observed.provider_surface.model,"Fixture Model");
  assert.equal(observed.provider_surface.effort,"high");
  assert.equal(observed.provider_surface.remaining_provider_quota,null);
  await ev(`(()=>{const warning=document.createElement("div");warning.setAttribute("role","alert");warning.textContent="Usage limit reached";document.body.append(warning);return true})()`);
  assert.equal((await ev("__control('status')")).provider_surface.visible_limit_warning,true);
  assert.equal((await ev("__control('start')")).status,"provider_limit_visible");
  await ev("document.querySelector('[role=alert]').remove()");
  assert.equal((await ev("__control('start')")).status,"observing_enrolled_chat");
  await delay(1200);
  assert.equal(await ev("sent.length"),0,"must preserve existing user draft");
  assert.ok(!requests.some(([action])=>action==="claim"));
  await ev("document.querySelector('#prompt-textarea').value='  ';document.querySelector('#prompt-textarea').dispatchEvent(new Event('input',{bubbles:true}));document.body.append(document.createElement('span'))");
  assert.equal((await ev("__control('status')")).observed_state,"draft_present");
  await delay(1200);
  assert.equal(await ev("document.querySelector('#prompt-textarea').value"),"  ");
  assert.equal(await ev("sent.length"),0);
  assert.ok(!requests.some(([action])=>action==="claim"));
  await ev("document.querySelector('[data-composer-navigation-target=reasoning]').dataset.selectedReasoningEffort='medium'");
  await until(async()=> (await ev("__control('status')")).local_status==="provider_selection_changed","selection change parked");
  assert.ok(!requests.some(([action])=>action==="claim"));
  assert.equal(await ev("sent.length"),0);
  await ev("document.querySelector('[data-composer-navigation-target=reasoning]').dataset.selectedReasoningEffort='high'");
  assert.equal((await ev("__control('start')")).status,"observing_enrolled_chat");

  await ev("document.querySelector('#prompt-textarea').value='';document.querySelector('#prompt-textarea').dispatchEvent(new Event('input',{bubbles:true}));document.body.append(document.createElement('span'))");
  if(f.blocker){
    await until(()=>requests.some(([a,s])=>a==="claim"&&s==="generation_queued"),"waiter receives no send grant");
    await delay(1800);
    assert.equal(await ev("sent.length"),0);
    assert.equal(native({action:"settled",...f.blocker}).status,"settled");
  }
  await until(()=>ev("sent.length===1"),"first native-authorized send");
  await until(()=>requests.filter(([a,s])=>a==="ack"&&s==="acknowledged").length===1,"first delivery receipt");
  assert.ok((await ev("sent[0].prompt")).includes(f.goal));
  // The model is simulated only for this fixture. A real local MCP goal
  // checkpoint is required before the next completed DOM turn is eligible.
  const before=spawnSync(f.binary,["goal","get",f.goal,"--config",f.config],{encoding:"utf8",timeout:5000});
  assert.equal(before.status,0,before.stderr);
  const revision=JSON.parse(before.stdout).revision;
  const update=spawnSync(f.binary,["goal","update","--config",f.config],{
    input:JSON.stringify({goal_id:f.goal,revision,progress:"Fixture work",handoff:{completed_work:"First fixture turn",outstanding_work:"Remaining",test_results:"Pass",next_action:"Continue"}}),
    encoding:"utf8",timeout:5000});
  assert.equal(update.status,0,update.stderr);
  const paused=await ev("__control('pause')");
  assert.equal(paused.paused,true);
  assert.equal(paused.remaining,1);
  await ev("finishFixture()");
  if(f.blocker)await until(()=>requests.filter(([a,s])=>a==="settled"&&s==="settled").length>=2,"paused turn settlement");
  await delay(800);
  assert.equal(await ev("sent.length"),1,"paused chat must not send");
  assert.equal((await ev("__control('start')")).status,"paused","automatic start must not undo operator pause");
  assert.equal((await ev("__control('start',true)")).status,"observing_enrolled_chat");
  await until(()=>ev("sent.length===2"),"second native-authorized send");
  await until(()=>requests.filter(([a,s])=>a==="ack"&&s==="acknowledged").length===2,"second delivery receipt");
  await ev("finishFixture()");
  if(f.blocker)await until(()=>requests.filter(([a,s])=>a==="settled"&&s==="settled").length>=3,"final generation settled without another send");
  else await until(()=>requests.some(([a,s])=>a==="claim"&&s==="exhausted"),"budget exhausted");
  assert.equal(await ev("sent.length"),2);
  assert.equal(requests.filter(([a,s])=>a==="check"&&s==="authorized").length,2);
  assert.deepEqual(exceptions,[]);
  console.log("PASS: real offline Brave document, two authorized sends, exact acknowledgements, user draft preserved, budget stop");
  }
  // Drain already-issued fixture CDP calls before disconnecting. Do not
  // hide pre-teardown failures; they are part of the test result.
  await Promise.all([...background]);
  assert.deepEqual(backgroundErrors,[]);
}finally{
  closing=true;ws?.close();signalFixture("SIGTERM");
  if(child.exitCode===null&&child.signalCode===null)
    await Promise.race([new Promise(r=>child.once("exit",r)),delay(3000)]);
  signalFixture("SIGKILL");
  await rm(profile,{recursive:true,force:true,maxRetries:5,retryDelay:200});
}
