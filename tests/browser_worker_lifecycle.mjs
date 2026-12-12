import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";

const background=readFileSync(new URL("../browser-extension/background.js",import.meta.url),"utf8");
const bootstrap=readFileSync(new URL("../browser-extension/bootstrap.js",import.meta.url),"utf8");
const ticket="11111111-1111-4111-8111-111111111111";
const destination="22222222-2222-4222-8222-222222222222";
const user="33333333-3333-4333-8333-333333333333";
const id="4".repeat(32);
const prompt="Continue the review. Browser continuation receipt: "+id+".";
const target="https://chatgpt.com/c/"+destination;

function fixture({open=true,otherWindow=false,duplicate=false,authorized=true,fresh=false,granted=true}={}){
  let listener,route=target;
  const effects=[];
  const claim={status:"bootstrap_dispatch",kind:"worker",id,prompt,
    deadline:Math.floor(Date.now()/1000)+60,destination:fresh?null:destination,
    model:fresh?"gpt-5.5":null};
  const worker={id:2,windowId:otherWindow?11:10,url:target,active:true,status:"complete"};
  const chrome={
    permissions:{contains:async()=>granted},
    runtime:{
      id:"veyl",getURL:name=>"chrome-extension://veyl/"+name,
      onMessage:{addListener(fn){listener=fn;}},
      sendNativeMessage(_host,req,reply){
        effects.push(req.action);
        if(req.action==="launch")reply(claim);
        else if(req.action==="bootstrap_check"){
          assert.equal(req.id,id);
          reply({status:authorized?"authorized":"denied"});
        }else if(req.action==="bootstrap_ack"){
          assert.equal(req.destination,destination);
          assert.equal(req.user,user);
          reply({status:"acknowledged"});
        }else assert.fail("Unexpected native request "+req.action);
      },
    },
    tabs:{
      async query(){return open?(duplicate?[worker,{...worker,id:3}]:[worker]):[];},
      async get(tab){return tab===1?{id:1,windowId:10,active:true}:{...worker,url:route};},
      async update(tab,fields){
        assert.equal(tab,2);
        assert.equal(fields.active,true);
        effects.push("focus-existing");
        return worker;
      },
      async create(fields){
        assert.equal(fields.url,fresh?"https://chatgpt.com/?model=gpt-5.5":target);
        route=fields.url;
        effects.push(fresh?"open-fresh":"reopen-bound");
        return worker;
      },
    },
    scripting:{async executeScript(options){
      assert.equal(options.target.tabId,2);
      assert.equal(options.args[0],prompt);
      assert.equal(options.args[5],fresh?"":destination);
      effects.push("provider-send");
      route=target;
      return [{result:{status:"observed",conversation:destination,user}}];
    }},
  };
  runInNewContext(background,{chrome,URL,Date,setTimeout,importScripts(){},bootstrapPage(){}});
  return {effects, invoke:()=>new Promise(resolve=>listener(
    {type:"veyl-launch",tab:1,ticket},{id:"veyl",url:"chrome-extension://veyl/popup.html"},resolve))};
}

test("worker bootstrap and wake use explicit launch, and wake reuses the exact conversation",async()=>{
  for(const [settings,targetEffect] of [
    [{fresh:true},"open-fresh"],[{},"focus-existing"],[{open:false},"reopen-bound"],
  ]){
    const f=fixture(settings);
    assert.equal((await f.invoke()).status,"bootstrapped");
    assert.deepEqual(f.effects,["launch",targetEffect,"bootstrap_check","provider-send","bootstrap_ack"]);
  }
});

test("worker wake refuses an ambiguous tab, a different window, and one-shot native denial",async()=>{
  for(const flags of [{duplicate:true},{otherWindow:true}]){
    const f=fixture(flags);
    assert.equal((await f.invoke()).status,"worker_conversation_unverified");
    assert.deepEqual(f.effects,["launch"]);
  }
  const refused=fixture({authorized:false});
  assert.equal((await refused.invoke()).status,"bootstrap_not_authorized");
  assert.deepEqual(refused.effects,["launch","focus-existing","bootstrap_check"]);
  const missing=fixture({granted:false});
  assert.equal((await missing.invoke()).status,"fresh_chat_not_authorized");
  assert.deepEqual(missing.effects,[]);
});

test("the wake composer preserves drafts and acknowledges only the newly appended user message",async()=>{
  const visible={isConnected:true,getClientRects:()=>[{}],closest:()=>null};
  const old={...visible,getAttribute:()=>ticket,querySelectorAll:()=>[]};
  const messages=[old];
  let clicks=0;
  const form={querySelectorAll:selector=>selector.includes("send-button")?[send]:[]};
  const input={...visible,value:"Operator draft",tagName:"TEXTAREA",focus(){},dispatchEvent(){},
    closest:selector=>selector==="form"?form:null};
  const send={...visible,disabled:false,getAttribute:()=>null,click(){
    clicks++;
    const text={...visible,textContent:input.value};
    messages.push({...visible,getAttribute:()=>user,querySelectorAll:()=>[text]});
  }};
  const document={
    visibilityState:"visible",addEventListener(){},removeEventListener(){},
    querySelector:()=>old,
    querySelectorAll(selector){
      if(selector.includes("prompt-textarea"))return [input];
      if(selector.includes('[data-message-author-role="user"]'))return messages;
      return [];
    },
  };
  const read=runInNewContext(bootstrap+"\nbootstrapPage",{document,location:new URL(target),Date,
    setTimeout:callback=>callback(),Event:class {}});
  const expires=Date.now()+2000;
  assert.equal((await read(prompt,expires,null,"","",destination)).status,"draft_present");
  assert.equal(input.value,"Operator draft");
  assert.equal(clicks,0);
  input.value="";
  assert.equal((await read(prompt,expires,null,"","","55555555-5555-4555-8555-555555555555")).status,
    "blank_chat_unavailable");
  assert.equal(clicks,0);
  const result=await read(prompt,expires,null,"","",destination);
  assert.equal(result.status,"observed");
  assert.equal(result.conversation,destination);
  assert.equal(result.user,user);
  assert.equal(clicks,1);
});
