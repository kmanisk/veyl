import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";
const source=readFileSync(new URL("../browser-extension/popup.js",import.meta.url),"utf8");
function fixture({granted=false,request=false,confirmed=false,response=null}={}){
  const elements=new Map(),calls=[],messages=[];
  const element=id=>{if(!elements.has(id))elements.set(id,{textContent:"",value:"",disabled:false,options:[],replaceChildren(...children){this.options=children;},append(child){this.options.push(child);}});return elements.get(id);};
  const chrome={permissions:{contains:async()=>granted,request:async()=>{calls.push("permission");return request;}},
    tabs:{query:async()=>[{id:1,url:"https://chatgpt.com/c/fixture"}],sendMessage:async(id,msg)=>{calls.push(msg.command);messages.push(msg);return response||{status:"armed",remaining:1};}},
    scripting:{executeScript:async()=>{calls.push("inject");}},
    runtime:{sendMessage:async msg=>{calls.push(msg.type);if(msg.type==="veyl-prepared")return {status:"prepared_goals",entries:[{goal_id:"a".repeat(32),ticket:"aaaaaaaa-1111-4111-8111-111111111111",remaining:2}]};return {status:"no_transfer"};}}};
  runInNewContext(source,{document:{getElementById:element,createElement:()=>({textContent:"",value:""})},chrome,Date,confirm:()=>{calls.push("confirm");return confirmed;}});
  return {element,calls,messages};
}
test("permission denial never starts the controller",async()=>{
  const f=fixture();
  await f.element("fresh-start").onclick();
  assert.deepEqual(f.calls,["permission"]);
  assert.match(f.element("status").textContent,/declined/);
  assert.match(f.element("permission").textContent,/not granted/);
  assert.equal(f.element("start").disabled,false);
});
test("ordinary continuation needs no fresh-chat grant",async()=>{
  const f=fixture();
  await f.element("start").onclick();
  assert.deepEqual(f.calls,["inject","start"]);
  assert.match(f.element("status").textContent,/Remaining continuations: 1/);
});
test("natural-language ticket input never requests permission or sends",async()=>{
  const f=fixture();
  f.element("ticket").value="continue where left off";
  await f.element("launch").onclick();
  assert.deepEqual(f.calls,[]);
  assert.match(f.element("status").textContent,/prepared Veyl goal ticket/);
});

test("prepared queue selection requires separate explicit launch",async()=>{
  const f=fixture({granted:true,request:true});
  await f.element("refresh-prepared").onclick();
  const list=f.element("prepared-list");
  assert.equal(list.options.length,2);
  list.value=list.options[1].value;list.onchange();
  assert.equal(f.element("ticket").value,"aaaaaaaa-1111-4111-8111-111111111111");
  assert.deepEqual(f.calls,["veyl-prepared"]);
  await f.element("launch").onclick();
  assert.deepEqual(f.calls,["veyl-prepared","permission","veyl-launch"]);
});

test("safe reload is an explicit confirmed operator action",async()=>{
  const no=fixture();
  await no.element("safe-reload").onclick();
  assert.deepEqual(no.calls,["confirm"]);
  const yes=fixture({confirmed:true});
  await yes.element("safe-reload").onclick();
  assert.deepEqual(yes.calls,["confirm","inject","safe-reload"]);
});

test("pinning a manually selected provider setting requires confirmation",async()=>{
  const no=fixture();
  await no.element("pin-selection").onclick();
  assert.deepEqual(no.calls,["confirm"]);
  const yes=fixture({confirmed:true});
  await yes.element("pin-selection").onclick();
  assert.deepEqual(yes.calls,["confirm","inject","pin-selection"]);
  assert.equal(yes.messages.at(-1).wait_for_picker,true);
  await yes.element("provider-choices").onclick();
  assert.deepEqual(yes.calls.slice(-2),["inject","inspect-provider-picker"]);
});

test("paused conversation reopen validates route before explicit permission and confirmation",async()=>{
  const f=fixture({confirmed:true,request:true});
  f.element("reopen-url").value="https://foreign.invalid/c/aaaaaaaa-1111-4111-8111-111111111111";
  await f.element("reopen").onclick();
  assert.deepEqual(f.calls,[]);
  f.element("reopen-url").value="https://chatgpt.com/c/aaaaaaaa-1111-4111-8111-111111111111";
  await f.element("reopen").onclick();
  assert.deepEqual(f.calls,["confirm","permission","veyl-reopen"]);
});

test("select existing paused chat requires exact route and explicit confirmation",async()=>{
  const url="https://chatgpt.com/c/aaaaaaaa-1111-4111-8111-111111111111";
  const no=fixture({request:true});
  no.element("reopen-url").value=url;
  await no.element("select-open-chat").onclick();
  assert.deepEqual(no.calls,["confirm"]);
  const yes=fixture({confirmed:true,request:true});
  yes.element("reopen-url").value=url+"?x=1";
  await yes.element("select-open-chat").onclick();
  assert.deepEqual(yes.calls,[]);
  yes.element("reopen-url").value=url;
  await yes.element("select-open-chat").onclick();
  assert.deepEqual(yes.calls,["confirm","permission","veyl-select-open-chat"]);
});

test("select across windows requires separate explicit confirmation",async()=>{
  const url="https://chatgpt.com/c/aaaaaaaa-1111-4111-8111-111111111111";
  const no=fixture({request:true});
  no.element("reopen-url").value=url;
  await no.element("select-open-chat-window").onclick();
  assert.deepEqual(no.calls,["confirm"]);
  const yes=fixture({confirmed:true,request:true});
  yes.element("reopen-url").value=url;
  await yes.element("select-open-chat-window").onclick();
  assert.deepEqual(yes.calls,["confirm","permission","veyl-select-open-chat-window"]);
});

test("collect provider views is explicit, bounded and read-only",async()=>{
  const f=fixture({response:{status:"provider_collection_started"}});
  await f.element("collect-provider-views").onclick();
  assert.deepEqual(f.calls,["inject","collect-provider-views"]);
  assert.match(f.element("status").textContent,/within 30 seconds/);
  const captured=fixture({response:{status:"provider_views_collected",provider_views:[
    [{label:"Current model",selected:true,available:true}],
    [{label:"Legacy model",selected:false,available:false}],
    ...Array.from({length:7},()=>[{label:"Extra view",available:true}])
  ]}});
  await captured.element("collect-provider-views").onclick();
  const status=captured.element("status").textContent;
  assert.match(status,/Current model \(selected\)/);
  assert.match(status,/Legacy model \(unavailable\)/);
  assert.match(status,/View 8/);
  assert.doesNotMatch(status,/View 9/);
  assert.deepEqual(captured.calls,["inject","collect-provider-views"]);
});

test("saving visible conversation text requires confirmation", async () => {
  const denied = fixture();
  await denied.element("capture-transcript").onclick();
  assert.deepEqual(denied.calls, ["confirm"]);
  const allowed = fixture({confirmed:true});
  await allowed.element("capture-transcript").onclick();
  assert.deepEqual(allowed.calls, ["confirm", "inject", "capture-transcript"]);
});
