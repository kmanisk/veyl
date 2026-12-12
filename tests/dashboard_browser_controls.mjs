import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";
const source=readFileSync(new URL("../src/http/dashboard/app.js",import.meta.url),"utf8");
const start=source.indexOf("function renderBrowserControls("), end=source.indexOf("async function showGoal(",start);
assert.ok(start>=0&&end>start);
const id="a".repeat(32), conv="aaaaaaaa-1111-4111-8111-111111111111";
function fixture({remote=false,approval=true,state="pending",initial={status:"not_armed"},organizeError=false,eventPages=[]}={}){
  const nodes=[],calls=[],streams=[];
  let enrollment=initial;
  const add=(parent,tag,textContent)=>{
    const el={tag,textContent,children:[],setAttribute(){},replaceChildren(){this.children=[];}};nodes.push(el);parent.children.push(el);return el;
  };
  const context={
    remote,add,confirm:()=>approval,api:"/dashboard/api/",
    browserEventStream:null,browserEventResume:null,
    closeBrowserEvents(message="Live events stopped."){
      const current=context.browserEventStream;
      if(!current)return;
      context.browserEventStream=null;current.source.close();current.finish(message);
    },
    EventSource:class {
      constructor(url){this.url=url;this.handlers={};this.closed=false;streams.push(this);}
      addEventListener(kind,handler){this.handlers[kind]=handler;}
      emit(kind,data,id=""){this.handlers[kind]?.({data:JSON.stringify(data),lastEventId:id});}
      close(){this.closed=true;}
    },
    request:async(path,body)=>{
      calls.push({path,body});
      if(path.startsWith("goal-browser?view=events&"))return eventPages.shift();
      if(body?.action==="prepare")enrollment={status:"prepared",ticket:conv,remaining:2};
      if(body?.action==="arm")enrollment={status:"armed",conversation:conv,remaining:2};
      if(body?.action==="stop")enrollment={status:"stopped"};
      if(body?.action==="organize"){
        if(organizeError)throw Error("Stale organization");
        const old=enrollment.organization;
        enrollment={...enrollment,organization:{revision:old.revision+1,
          group:body.change.kind==="move"?body.change.group:body.change.kind==="clear"?null:"Previous",
          undo_available:body.change.kind!=="undo"}};
      }
      return enrollment;
    },Date,encodeURIComponent};
  const render=runInNewContext(source.slice(start,end)+"\nrenderBrowserControls;",context);
  const root={children:[]};
  render(root,{id,state,client_continuation:{driver:"client"}});
  return {nodes,calls,streams,button:name=>nodes.find(n=>n.tag==="button"&&n.textContent===name),inputs:()=>nodes.filter(n=>n.tag==="input"),flush:()=>new Promise(r=>setImmediate(r))};
}
test("local goal can prepare a fresh chat without CLI, explicit confirmation",async()=>{
  const f=fixture();
  const inputs=f.inputs(); inputs[2].value="2";
  f.button("Prepare fresh chat").onclick();await f.flush();
  assert.equal(f.calls[0].body.action,"prepare");
  assert.equal(f.calls[0].body.goal_id,id);
  assert.equal(f.calls[0].body.turns,2);
  assert.equal(f.calls[0].body.confirm,true);
  assert.equal(inputs[0].value,conv);
  assert.equal(inputs[0].hidden,false);
  const denied=fixture({approval:false});
  denied.button("Prepare fresh chat").onclick();await denied.flush();
  assert.equal(denied.calls.length,0);
});
test("existing standard URL becomes conversation UUID, no shell strings",async()=>{
  const f=fixture();
  f.inputs()[1].value="https://chatgpt.com/c/"+conv;
  f.button("Enroll existing conversation").onclick();await f.flush();
  assert.equal(f.calls[0].body.conversation,conv);
  const bad=fixture();bad.inputs()[1].value="https://evil.invalid/c/"+conv;
  bad.button("Enroll existing conversation").onclick();await bad.flush();
  assert.equal(bad.calls.length,0);
});
test("remote dashboard cannot render controls; paused goal cannot enroll",()=>{
  assert.equal(fixture({remote:true}).nodes.length,0);
  const paused=fixture({state:"paused"});
  assert.equal(paused.button("Prepare fresh chat"),undefined);
  assert.ok(paused.button("Stop browser continuation"));
});

test("project URL requires explicit same-chat rotation policy",async()=>{
  const f=fixture();const url="https://chatgpt.com/g/g-p-example/c/"+conv;
  f.inputs()[1].value=url;
  f.button("Enroll existing conversation").onclick();await f.flush();
  assert.equal(f.calls.length,0);
  f.inputs()[4].value="0";
  f.button("Enroll existing conversation").onclick();await f.flush();
  assert.equal(f.calls[0].body.conversation,url);
  assert.equal(f.calls[0].body.compact_every,null);
  for(const invalid of [url+"?x=1",url+"#fragment",url.replace("chatgpt.com","chatgpt.com.evil.invalid"),url.replace("g-p-example","g-")]){
    const bad=fixture();bad.inputs()[1].value=invalid;bad.inputs()[4].value="0";
    bad.button("Enroll existing conversation").onclick();await bad.flush();
    assert.equal(bad.calls.length,0);
  }
});

test("canonical project URL supports explicit bounded same-project rotation",async()=>{
  const f=fixture(),url="https://chatgpt.com/g/g-p-"+"a".repeat(32)+"-example/c/"+conv;
  f.inputs()[1].value=url;f.inputs()[4].value="2";
  f.button("Enroll existing conversation").onclick();await f.flush();
  assert.equal(f.calls[0].body.conversation,url);
  assert.equal(f.calls[0].body.compact_every,2);
});

test("active-chat limit requires inspect and explicit confirmation",async()=>{
  const f=fixture();
  const inspect=f.button("Inspect chat capacity"),set=f.button("Set active-chat limit");
  assert.ok(inspect&&set);
  assert.equal(set.disabled,true);
});

test("local recovery view renders only structured reason and timeline",async()=>{
  const f=fixture();
  assert.ok(f.nodes.some(n=>n.textContent==="Recovery and recent transitions"));
  assert.ok(f.nodes.some(n=>n.textContent==="Inspect browser status to see durable recovery information."));
  await f.button("Inspect browser status").onclick();await f.flush();
  assert.ok(f.nodes.some(n=>n.textContent==="No recorded recovery state."));
});

const scope="g-p-"+"a".repeat(32);
const projectEnrollment={status:"paused",conversation:conv,project_scope:scope,remaining:2,
  organization:{revision:4,group:"Research",undo_available:true}};
test("local grouping requires inspected exact project conversation, revision and confirmation",async()=>{
  const f=fixture({initial:projectEnrollment});
  const move=f.button("Move to group");
  const name=f.nodes.find(n=>n.tag==="textarea");
  assert.equal(move.disabled,true);
  name.value="Development";
  move.onclick();await f.flush();assert.equal(f.calls.length,0);
  await f.button("Inspect browser status").onclick();await f.flush();
  assert.equal(name.value,"Research");
  assert.equal(move.disabled,false);
  name.value="A".repeat(61);
  move.onclick();await f.flush();assert.equal(f.calls.length,1);
  name.value="Development";
  move.onclick();await f.flush();
  assert.deepEqual(JSON.parse(JSON.stringify(f.calls[1].body)),{
    action:"organize",goal_id:id,conversation:conv,project_scope:scope,revision:4,
    change:{kind:"move",group:"Development"},confirm:true});
  assert.equal(name.value,"Development");
  f.button("Undo group change").onclick();await f.flush();
  assert.equal(f.calls[3].body.change.kind,"undo");
  assert.equal(f.calls[3].body.revision,5);
  assert.equal(f.button("Undo group change").disabled,true);
});
test("unscoped, uncertain, declined and stale group controls cannot mutate",async()=>{
  for(const initial of [{status:"armed",conversation:conv,organization:projectEnrollment.organization},
                         {...projectEnrollment,status:"uncertain"}]){
    const f=fixture({initial});
    await f.button("Inspect browser status").onclick();await f.flush();
    assert.equal(f.button("Move to group").disabled,true);
    f.button("Remove from group").onclick();await f.flush();
    assert.equal(f.calls.length,1);
  }
  const denied=fixture({initial:projectEnrollment,approval:false});
  await denied.button("Inspect browser status").onclick();await denied.flush();
  denied.button("Remove from group").onclick();await denied.flush();
  assert.equal(denied.calls.length,1);
  const stale=fixture({initial:projectEnrollment,organizeError:true});
  await stale.button("Inspect browser status").onclick();await stale.flush();
  stale.button("Remove from group").onclick();await stale.flush();
  assert.equal(stale.calls.length,2);
  assert.equal(stale.button("Move to group").disabled,true);
  stale.button("Undo group change").onclick();await stale.flush();
  assert.equal(stale.calls.length,2);
});

test("retained browser event replay advances an exact decimal cursor and reports gaps",async()=>{
  const row={sequence:"9007199254740993",at:123,goal:id,kind:"paused",remaining:2};
  const f=fixture({eventPages:[
    {goal_id:id,events:[row],next_after:"9007199254740994",high_watermark:"9007199254740994",
     retained_from:"9007199254740993",history_gap:true,has_more:false},
    {goal_id:id,events:[],next_after:"9007199254740994",high_watermark:"9007199254740994",
     retained_from:"9007199254740993",history_gap:false,has_more:false},
  ]});
  assert.equal(f.button("Read next event page").disabled,true);
  await f.button("Read retained events").onclick();
  assert.match(f.calls[0].path,/after=0&limit=16$/);
  assert.ok(f.nodes.some(n=>n.textContent?.startsWith("Older events have rolled out")));
  assert.equal(f.button("Read next event page").disabled,false);
  await f.button("Read next event page").onclick();
  assert.match(f.calls[1].path,/after=9007199254740994&limit=16$/);
  assert.ok(f.nodes.some(n=>n.textContent?.startsWith("No newer retained events")));
});
test("event replay rejects cross-goal rows and nonmonotonic cursors",async()=>{
  for(const event of [
    {sequence:"1",at:123,goal:"b".repeat(32),kind:"paused",remaining:1},
    {sequence:"0",at:123,goal:id,kind:"paused",remaining:1}
  ]){
    const f=fixture({eventPages:[{goal_id:id,events:[event],next_after:"1",high_watermark:"1",
      retained_from:"1",history_gap:false,has_more:false}]});
    await f.button("Read retained events").onclick();
    assert.equal(f.button("Read next event page").disabled,true);
    assert.ok(f.nodes.some(n=>n.textContent==="Invalid event replay page"));
  }
});

test("explicit live stream resumes exact cursor and closes on error",()=>{
  const f=fixture();
  f.button("Follow live events").onclick();
  const stream=f.streams[0];
  assert.match(stream.url,/after=0&limit=16$/);
  stream.emit("browser_transition",{goal:id,sequence:"9007199254740993",at:123,kind:"paused",remaining:2},"9007199254740993");
  stream.emit("cursor",{next_after:"9007199254740994",high_watermark:"9007199254740994",history_gap:false,has_more:false},"9007199254740994");
  stream.onerror();
  assert.equal(stream.closed,true);
  assert.equal(f.button("Follow live events").disabled,false);
  f.button("Follow live events").onclick();
  assert.match(f.streams[1].url,/after=9007199254740994&limit=16$/);
  f.streams[1].emit("end",{reason:"revoked"});
  assert.equal(f.streams[1].closed,true);
  assert.equal(f.streams.length,2);
});
test("live cross-goal events fail closed; stop closes an explicit connection",()=>{
  const f=fixture();
  f.button("Follow live events").onclick();
  f.streams[0].emit("browser_transition",{goal:"b".repeat(32),sequence:"1",at:123,kind:"paused",remaining:1},"1");
  assert.equal(f.streams[0].closed,true);
  f.button("Follow live events").onclick();
  f.button("Stop live events").onclick();
  assert.equal(f.streams[1].closed,true);
  assert.equal(f.button("Stop live events").disabled,true);
});
