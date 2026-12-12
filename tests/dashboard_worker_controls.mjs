import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";
const source=readFileSync(new URL("../src/http/dashboard/app.js",import.meta.url),"utf8");
const start=source.indexOf("function renderWorkerControls("),end=source.indexOf("async function showGoal(",start);
assert.ok(start>=0&&end>start);
function fixture({remote=false,approved=true,state="running",offers=[]}={}){
  const nodes=[],calls=[],id="a".repeat(32);
  const add=(parent,tag,textContent)=>{
    const el={tag,textContent,children:[],value:"",setAttribute(){},replaceChildren(){this.children=[];}};nodes.push(el);parent.children.push(el);
    if(tag==="option"&&!parent.value)parent.value=textContent;
    return el;
  };
  const render=runInNewContext(source.slice(start,end)+"\nrenderWorkerControls;",{
    remote,add,confirm:()=>approved,encodeURIComponent,
    request:async(path,body)=>{calls.push({path,body});return body?{sequence:1,worker:"secondary"}:
      {available:true,capacity:3,revision:7,workers:[{id:"secondary"}],offers};}
  });
  render({children:[]},{id,state});
  return {calls,nodes,button:t=>nodes.find(x=>x.tag==="button"&&x.textContent===t),field:t=>nodes.find(x=>x.tag===t)};
}
test("local worker controls require inspected exact revision and explicit offer confirmation",async()=>{
  const f=fixture();
  assert.equal(f.button("Offer task").disabled,true);
  await f.button("Find eligible workers").onclick();
  f.field("textarea").value="Check fixture";
  await f.button("Offer task").onclick();
  assert.equal(f.calls.length,2);
  assert.equal(f.calls[1].body.worker,"secondary");
  assert.equal(f.calls[1].body.revision,7);
  assert.equal(f.calls[1].body.confirm,true);
  assert.equal(f.calls[1].body.profile,null);
});
test("remote and inactive goals cannot offer; declined confirmation sends nothing",async()=>{
  assert.equal(fixture({remote:true}).nodes.length,0);
  assert.equal(fixture({state:"paused"}).nodes.length,0);
  const f=fixture({approved:false});
  await f.button("Find eligible workers").onclick();f.field("textarea").value="Check";
  await f.button("Offer task").onclick();
  assert.equal(f.calls.length,1);
});
test("local control cancels exact reviewed offer and leaves dispatching work alone",async()=>{
  const offers=[{sequence:1,worker:"secondary",phase:"claimed"},
    {sequence:2,worker:"third",phase:"dispatching"}];
  const f=fixture({offers});
  await f.button("Find eligible workers").onclick();
  assert.equal(f.button("Cancel offer #2"),undefined);
  await f.button("Cancel offer #1").onclick();
  assert.equal(f.calls.length,3);
  assert.deepEqual(JSON.parse(JSON.stringify(f.calls[1].body)),{
    action:"cancel",goal_id:"a".repeat(32),revision:7,sequence:1,confirm:true
  });
  const denied=fixture({offers,approved:false});
  await denied.button("Find eligible workers").onclick();
  await denied.button("Cancel offer #1").onclick();
  assert.equal(denied.calls.length,1);
});

test("follow-up sequence is explicit and validated before submission",async()=>{
  const f=fixture();
  await f.button("Find eligible workers").onclick();
  f.field("textarea").value="Follow-up";
  const input=f.nodes.find(x=>x.tag==="input"&&x.type==="number");
  input.value="0";
  await f.button("Offer task").onclick();
  assert.equal(f.calls.length,1);
  input.value="4";
  await f.button("Offer task").onclick();
  assert.equal(f.calls[1].body.follow_up_of,4);
  assert.equal(f.calls[1].body.confirm,true);
});

function familyFixture({approved=true,active=0}={}){
  const nodes=[],calls=[],id="b".repeat(32);
  const add=(parent,tag,textContent)=>{
    const el={tag,textContent,children:[],value:"",setAttribute(){},replaceChildren(){this.children=[];}};
    parent.children.push(el);nodes.push(el);
    if(tag==="option"&&!parent.value)parent.value=textContent;
    return el;
  };
  const catalog={revision:9,entries:[{name:"Review",limit:1,active,available:1-active,members:["secondary"]}]};
  const render=runInNewContext(source.slice(start,end)+"\nrenderWorkerControls;",{
    remote:false,add,confirm:()=>approved,encodeURIComponent,
    request:async(path,body)=>{
      calls.push({path,body});
      return body?{sequence:3,worker:"secondary"}:
        {available:true,capacity:3,revision:11,workers:[{id:"secondary"}],offers:[],families:catalog};
    }
  });
  const root={children:[]};
  render(root,{id,state:"running"});
  const live=()=>{const all=n=>[n,...n.children.flatMap(all)];return all(root);};
  const field=label=>live().find(n=>n.tag==="label"&&n.textContent===label).children[0];
  return {calls,button:t=>live().find(n=>n.tag==="button"&&n.textContent===t),field};
}
test("family routing is explicitly confirmed and carries both exact revisions",async()=>{
  const f=familyFixture();
  await f.button("Find eligible workers").onclick();
  f.field("Task context ").value="Check";
  await f.button("Offer to idle family member").onclick();
  assert.equal(f.calls.length,3);
  assert.deepEqual(JSON.parse(JSON.stringify(f.calls[1].body)),{
    action:"family_offer",goal_id:"b".repeat(32),revision:11,catalog_revision:9,
    family:"Review",message:"Check",profile:null,confirm:true
  });
});
test("family configuration validates members and capacity before confirmed publication",async()=>{
  const f=familyFixture();
  await f.button("Find eligible workers").onclick();
  f.field("Family name ").value="Build";
  f.field("Worker IDs (comma separated) ").value="secondary,secondary";
  f.field("Concurrent assignments ").value="2";
  await f.button("Save worker family").onclick();
  assert.equal(f.calls.length,1);
  f.field("Worker IDs (comma separated) ").value="secondary,third";
  await f.button("Save worker family").onclick();
  assert.deepEqual(JSON.parse(JSON.stringify(f.calls[1].body)),{
    action:"family_change",goal_id:"b".repeat(32),catalog_revision:9,
    change:{kind:"set",name:"Build",members:["secondary","third"],limit:2},confirm:true
  });
});
test("family removal and routing refuse occupied capacity or declined confirmation",async()=>{
  const busy=familyFixture({active:1});
  await busy.button("Find eligible workers").onclick();
  busy.field("Task context ").value="Check";
  await busy.button("Offer to idle family member").onclick();
  await busy.button("Remove idle family").onclick();
  assert.equal(busy.calls.length,1);
  const declined=familyFixture({approved:false});
  await declined.button("Find eligible workers").onclick();
  await declined.button("Remove idle family").onclick();
  assert.equal(declined.calls.length,1);
});
