import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";
const code=readFileSync(new URL("../browser-extension/background.js",import.meta.url),"utf8");
const route="https://chatgpt.com/c/aaaaaaaa-1111-4111-8111-111111111111";
function fixture({focused=true,focusDenied=false,minimized=false,privateWindow=false,paused=true}={}){
  const calls=[];
  const source={id:1,windowId:10,url:"about:blank",active:true,incognito:false};
  const target={id:2,windowId:20,url:route,active:false,incognito:privateWindow,status:"complete",discarded:false};
  const windows={10:{id:10,type:"normal",state:"normal",focused,incognito:false},
    20:{id:20,type:"normal",state:minimized?"minimized":"normal",focused:false,incognito:privateWindow}};
  const chrome={
    permissions:{contains:async()=>true},
    runtime:{onMessage:{addListener(){}},sendNativeMessage(_host,request,done){
      calls.push(["native",request.action]);done({ok:true,status:paused?"paused":"ready",paused,remaining:2,project_scope:null});}},
    tabs:{get:async id=>({...([source,target].find(t=>t.id===id))}),
      query:async()=>[{...target}],
      update:async(id,change)=>{calls.push(["tab",id,JSON.stringify(change)]);target.active=change.active;return {...target};}},
    windows:{get:async id=>({...windows[id]}),update:async(id,change)=>{
      calls.push(["window",id,JSON.stringify(change)]);
      if(focusDenied)throw Error("Focus denied");
      windows[10].focused=false;windows[20].focused=true;return {...windows[id]};
    }}
  };
  const select=runInNewContext(code+"\nselectOpenPaused;",{chrome,URL,importScripts(){}});
  return {select,calls,target};
}
test("explicit cross-window selection requests focus only from a verified focused source",async()=>{
  const f=fixture();
  assert.equal((await f.select(route,1,true)).status,"open_chat_selected");
  assert.deepEqual(f.calls,[["native","status"],["tab",2,'{"active":true}'],["window",20,'{"focused":true}']]);
});
test("unknown focus still selects the exact paused tab but never requests window focus",async()=>{
  const f=fixture({focused:false});
  assert.equal((await f.select(route,1,true)).status,"open_chat_selected_unfocused");
  assert.deepEqual(f.calls,[["native","status"],["tab",2,'{"active":true}']]);
});
test("focus denial is reported without claiming confirmed focus",async()=>{
  const f=fixture({focusDenied:true});
  assert.equal((await f.select(route,1,true)).status,"open_chat_selected_unfocused");
  assert.equal(f.target.active,true);
  assert.equal(f.calls.filter(c=>c[0]==="window").length,1);
});
test("same-window default, minimized/private target and armed enrollment do not select",async()=>{
  for(const [options,across,status] of [
    [{},false,"open_chat_other_window"],
    [{minimized:true},true,"open_chat_window_unavailable"],
    [{privateWindow:true},true,"open_chat_route_changed"],
    [{paused:false},true,"reload_requires_paused_receipt"]]){
    const f=fixture(options);
    assert.equal((await f.select(route,1,across)).status,status);
    assert.equal(f.calls.some(c=>c[0]==="tab"||c[0]==="window"),false);
  }
});
