import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";
const source=readFileSync(new URL("../browser-extension/background.js",import.meta.url),"utf8");
const manifest=JSON.parse(readFileSync(new URL("../browser-extension/manifest.json",import.meta.url),"utf8"));
const conv="12345678-1234-1234-1234-123456789abc";
const dst="aaaaaaaa-1234-1234-1234-123456789abc";
const user="bbbbbbbb-1234-1234-1234-123456789abc";
const id="a".repeat(32);
function fixture({granted=true,bootstrap=false,proof=true,authorized=true, surfaces=[{model:"Fixture Model",effort:"high",visible_limit_warning:false}], destinationStatus="observed",currentRoute=null,documentProof="fixture-doc",reopenState=null,openTabs=[]}={}){
  let listener;const calls=[],events=[],requests=[];
  let tabUrl="https://chatgpt.com/",proofCount=0;const selections=[];
  const chrome={permissions:{contains:async()=>granted},
    runtime:{id:"veyl",getURL:name=>"chrome-extension://veyl/"+name,onMessage:{addListener(fn){listener=fn;}},
      sendNativeMessage(host,req,cb){
        calls.push(req.action);requests.push(req);assert.equal(host,"org.veyl.goal_browser");
        const result=(req.action==="compact"||bootstrap&&req.action==="claim")&&!req.fresh_chat_authorized?
          {ok:true,status:"fresh_chat_permission_required",remaining:1}:
          req.action==="launch"||req.action==="compact"||bootstrap&&req.action==="claim"?
          {ok:true,status:"bootstrap_dispatch",id,prompt:"Fixture "+id+".",deadline:Math.floor(Date.now()/1000)+60}:
          req.action==="bootstrap_check"?{ok:authorized,status:authorized?"authorized":"denied"}:
          req.action==="bootstrap_ack"?{ok:true,status:"acknowledged",remaining:2}:{ok:true,status:"armed"};
        cb(req.action==="status"&&reopenState?reopenState:result);
      }},
    tabs:{
      async query(){return openTabs;},
      async create(options){if(reopenState){assert.equal(options.windowId,7);assert.equal(options.active,true);events.push(options.url);return {id:2};}assert.equal(options.url,"https://chatgpt.com/");assert.equal(options.windowId,7);events.push("created");return {id:2};},
      async get(tab){return {id:tab,windowId:7,active:true,url:tab===1?(currentRoute||"https://chatgpt.com/c/"+conv):tabUrl,status:"complete"};},
      async sendMessage(tab,msg){events.push(msg.command);
        if(msg.command==="start"){selections.push(msg.expected_surface);return {status:"observing_enrolled_chat"};}
        return {status:proof?"settled_source":"source_chat_changed",provider_surface:surfaces[Math.min(proofCount++,surfaces.length-1)]};}
    },
    scripting:{async executeScript(options){
      if(options.func&&!options.args){
        assert.equal(options.target.tabId,1);
        return [{frameId:0,documentId:documentProof,result:currentRoute}];
      }
      if(options.func){
        assert.equal(options.target.tabId,2);assert.match(options.args[0],new RegExp(id+"\\.$"));
        selections.push(options.args[2]);
        if(destinationStatus!=="observed"){events.push("parked");return [{result:{status:destinationStatus}}];}
        events.push("send");tabUrl="https://chatgpt.com/c/"+dst;
        return [{result:{status:"observed",conversation:dst,user}}];
      }
      events.push("inject_controller");return [];
    }}
  };
  runInNewContext(source,{chrome,URL,Date,setTimeout,importScripts(){},bootstrapPage(){}});
  const sender={id:"veyl",tab:{id:1,active:true},frameId:0,url:"https://chatgpt.com/c/"+conv};
  return {sender,popup:{id:"veyl",url:"chrome-extension://veyl/popup.html"},
    invoke(message,identity=sender){return new Promise(resolve=>{let called=false;const keep=listener(message,identity,r=>{called=true;resolve(r);});if(!keep&&!called)resolve(undefined);});},calls,events,requests,selections};
}
test("manifest permits only optional exact ChatGPT origin",()=>{
  assert.deepEqual(manifest.permissions,["activeTab","scripting","nativeMessaging"]);
  assert.deepEqual(manifest.optional_host_permissions,["https://chatgpt.com/*"]);
  for(const key of ["host_permissions","optional_permissions","content_scripts","externally_connectable"])assert.ok(!(key in manifest));
});
test("keyboard access opens the standard companion action without a host grant",()=>{
  assert.deepEqual(Object.keys(manifest.commands),["_execute_action"]);
  assert.equal(manifest.commands._execute_action.suggested_key.linux,"Alt+Shift+V");
  assert.equal(manifest.action.default_popup,"popup.html");
});
test("bridge accepts only matching enrolled main-frame conversation",async()=>{
  const f=fixture(),msg={type:"veyl-native",request:{action:"status",conversation:conv}};
  assert.equal((await f.invoke(msg)).status,"armed");
  for(const identity of [{...f.sender,url:"https://chatgpt.com.evil.invalid/c/"+conv},{...f.sender,url:"https://example.invalid/c/"+conv},{...f.sender,url:"https://chatgpt.com/c/other"},{...f.sender,frameId:1},{...f.sender,id:"other"},{...f.sender,tab:null}])
    assert.notEqual((await f.invoke(msg,identity))?.status,"armed");
  assert.equal((await f.invoke({...msg,request:{action:"execute",conversation:conv}})).status,"denied");
  assert.deepEqual(f.calls,["status"]);
});
test("fresh chat permission and extension-popup boundary",async()=>{
  const f=fixture({granted:false});
  assert.equal((await f.invoke({type:"veyl-launch",ticket:conv,tab:1},f.popup)).status,"fresh_chat_not_authorized");
  assert.equal(await f.invoke({type:"veyl-launch",ticket:conv,tab:1}),undefined);
  assert.equal((await f.invoke({type:"veyl-native",request:{action:"compact",conversation:conv,fresh_chat_authorized:true}})).status,"fresh_chat_permission_required");
  assert.deepEqual(f.calls,["compact"]);assert.deepEqual(f.events,[]);
  assert.equal(f.requests[0].fresh_chat_authorized,false);
});
test("prepared goal runs launch, one-shot admission, observed receipt then controller",async()=>{
  const f=fixture();
  assert.equal((await f.invoke({type:"veyl-launch",ticket:conv,tab:1},f.popup)).status,"bootstrapped");
  assert.deepEqual(f.calls,["launch","bootstrap_check","bootstrap_ack"]);
  assert.deepEqual(f.events,["created","send","inject_controller","start"]);
});
test("automatic compaction requires unchanged source and fresh admission",async()=>{
  const req={type:"veyl-native",request:{action:"claim",conversation:conv,user,assistant:dst}};
  const f=fixture({bootstrap:true,proof:false});
  assert.equal((await f.invoke(req)).status,"fresh_chat_permission_required");
  assert.deepEqual(f.calls,["claim"]);assert.deepEqual(f.events,["confirm-bootstrap"]);
  assert.equal(f.requests[0].fresh_chat_authorized,false);
  const g=fixture({bootstrap:true,authorized:false});
  assert.equal((await g.invoke(req)).status,"bootstrap_not_authorized");
  assert.deepEqual(g.calls,["claim","bootstrap_check"]);
  assert.deepEqual(g.events,["confirm-bootstrap","confirm-bootstrap","created"]);
});

test("automatic compaction without permission keeps preflight false even for forged request bit",async()=>{
  const f=fixture({granted:false,bootstrap:true});
  const r=await f.invoke({type:"veyl-native",request:{action:"claim",conversation:conv,user,assistant:dst,fresh_chat_authorized:true}});
  assert.equal(r.status,"fresh_chat_permission_required");
  assert.equal(r.remaining,1);
  assert.equal(f.requests[0].fresh_chat_authorized,false);
  assert.deepEqual(f.events,[]);
});

test("prepared queue is restricted to the exact extension popup",async()=>{
  const f=fixture();
  const msg={type:"veyl-prepared"};
  await f.invoke(msg,f.popup);
  assert.deepEqual(f.calls,["prepared"]);
  assert.equal(await f.invoke(msg,f.sender),undefined);
  assert.equal(await f.invoke(msg,{...f.popup,url:"chrome-extension://veyl/other.html"}),undefined);
  assert.equal(await f.invoke(msg,{...f.popup,id:"other"}),undefined);
  assert.deepEqual(f.calls,["prepared"]);
});

test("project conversation cannot rotate outside its project or spend a turn",async()=>{
  const f=fixture({bootstrap:true});
  const sender={...f.sender,url:"https://chatgpt.com/g/g-p-project/c/"+conv};
  const r=await f.invoke({type:"veyl-native",request:{action:"claim",conversation:conv,user,assistant:dst,fresh_chat_authorized:true}},sender);
  assert.equal(r.status,"project_rotation_not_supported");
  assert.equal(r.remaining,1);
  assert.equal(f.requests[0].fresh_chat_authorized,false);
  assert.deepEqual(f.events,[]);
});

test("rotation carries known source selection to bootstrap and new controller",async()=>{
  const f=fixture({bootstrap:true});
  const r=await f.invoke({type:"veyl-native",request:{action:"claim",conversation:conv,user,assistant:dst}});
  assert.equal(r.status,"bootstrapped");
  assert.equal(JSON.stringify(f.selections),JSON.stringify([{model:"Fixture Model",effort:"high"},{model:"Fixture Model",effort:"high"}]));
});
test("changed source selection after reservation prevents tab creation",async()=>{
  const f=fixture({bootstrap:true,surfaces:[{model:"A",effort:"high",visible_limit_warning:false},{model:"B",effort:"high",visible_limit_warning:false}]});
  const r=await f.invoke({type:"veyl-native",request:{action:"claim",conversation:conv,user,assistant:dst}});
  assert.equal(r.status,"provider_selection_changed");
  assert.deepEqual(f.calls,["claim"]);
  assert.deepEqual(f.events,["confirm-bootstrap","confirm-bootstrap"]);
});
test("destination mismatch leaves reservation unacknowledged and never starts controller",async()=>{
  const f=fixture({bootstrap:true,destinationStatus:"provider_selection_changed"});
  const r=await f.invoke({type:"veyl-native",request:{action:"claim",conversation:conv,user,assistant:dst}});
  assert.equal(r.status,"provider_selection_changed");
  assert.deepEqual(f.calls,["claim","bootstrap_check"]);
  assert.deepEqual(f.events,["confirm-bootstrap","confirm-bootstrap","created","parked"]);
});

test("unknown source metadata becomes explicit wire-safe empty strings, not a guessed model",async()=>{
  const f=fixture({bootstrap:true,surfaces:[{model:null,effort:null,visible_limit_warning:false}]});
  const r=await f.invoke({type:"veyl-native",request:{action:"claim",conversation:conv,user,assistant:dst}});
  assert.equal(r.status,"bootstrapped");
  assert.equal(JSON.stringify(f.selections),JSON.stringify([{model:"",effort:""},{model:"",effort:""}]));
});

test("same-document project navigation requires the exact current browser document",async()=>{
  const scope="g-p-"+"a".repeat(32),home="https://chatgpt.com/g/"+scope+"/project";
  const route="https://chatgpt.com/g/"+scope+"/c/"+dst;
  const f=fixture({currentRoute:route});
  const msg={type:"veyl-native",request:{action:"settled",conversation:dst,user,assistant:conv,project_scope:"forged"}};
  const sender={...f.sender,url:home,documentId:"fixture-doc",documentLifecycle:"active"};
  assert.equal((await f.invoke(msg,sender)).ok,true);
  assert.equal(f.requests.at(-1).project_scope,scope);
  for(const identity of [{...sender,documentId:"stale"},{...sender,documentId:undefined},{...sender,url:"https://evil.invalid/"},{...sender,documentLifecycle:"prerender"}]){
    const before=f.calls.length;
    assert.equal((await f.invoke(msg,identity)).status,"denied");
    assert.equal(f.calls.length,before);
  }
  assert.equal((await f.invoke({...msg,request:{...msg.request,conversation:conv}},sender)).status,"denied");
});

test("rotation recovery is scoped to the actual selected destination route",async()=>{
  const scope="g-p-"+"a".repeat(32);
  const route="https://chatgpt.com/g/"+scope+"/c/"+dst;
  const f=fixture({currentRoute:route});
  const req={action:"rotation_recover",conversation:dst,goal:id,id,user,prompt_digest:"a".repeat(64),project_scope:"forged"};
  const sender={...f.sender,url:route};
  assert.equal((await f.invoke({type:"veyl-native",request:req},sender)).ok,true);
  assert.equal(f.requests.at(-1).project_scope,scope);
  for(const url of ["https://chatgpt.com/g/g-p-unknown/c/"+dst,route+"?x=1",route+"#x","https://foreign.invalid/c/"+dst]){
    const g=fixture({currentRoute:url});
    const result=await g.invoke({type:"veyl-native",request:req},{...g.sender,url});
    assert.equal(result.ok,false);
    assert.equal(g.calls.length,0);
  }
  const before=f.calls.length;
  assert.equal((await f.invoke({type:"veyl-native",request:{...req,conversation:conv}},sender)).ok,false);
  assert.equal(f.calls.length,before);
});

test("reopen accepts only explicit popup and paused exact route with no existing tab",async()=>{
  const scope="g-p-"+"a".repeat(32);
  const route="https://chatgpt.com/g/"+scope+"-example/c/"+dst;
  const state={ok:true,status:"paused",paused:true,project_scope:scope,remaining:2};
  const msg={type:"veyl-reopen",url:route,tab:1};
  const f=fixture({reopenState:state});
  assert.equal(await f.invoke(msg),undefined);
  assert.deepEqual(f.calls,[]);
  assert.equal((await f.invoke(msg,f.popup)).status,"reopen_requested");
  assert.deepEqual(f.calls,["status"]);
  assert.deepEqual(f.events,[route]);
  for(const [options,expected] of [
    [{granted:false},"fresh_chat_not_authorized"],
    [{reopenState:{...state,status:"uncertain"}},"reload_requires_paused_receipt"],
    [{reopenState:{...state,generation_held:true}},"reload_requires_paused_receipt"],
    [{reopenState:{...state,project_scope:"g-p-"+"b".repeat(32)}},"reload_requires_paused_receipt"],
    [{openTabs:[{url:route}]},"reopen_already_open"],
    [{openTabs:[{pendingUrl:route}]},"reopen_already_open"],
  ]){
    const g=fixture({reopenState:state,...options});
    assert.equal((await g.invoke(msg,g.popup)).status,expected);
    assert.deepEqual(g.events,[]);
  }
  for(const url of [route+"?x=1",route+"#x",route.replace("chatgpt.com","user@chatgpt.com"),route.replace(scope,"g-unknown"),route.replace("chatgpt.com","foreign.invalid")]){
    const g=fixture({reopenState:state});
    assert.equal((await g.invoke({...msg,url},g.popup)).status,"reload_route_unverified");
    assert.deepEqual(g.calls,[]);
  }
});
