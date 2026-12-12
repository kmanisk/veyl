import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";
const source=readFileSync(new URL("../src/http/dashboard/app.js",import.meta.url),"utf8");
const start=source.indexOf("function renderSessionSummary("),end=source.indexOf("function renderBrowserControls(",start);
assert.ok(start>=0&&end>start);
const id="a".repeat(32),job="b".repeat(32);
const snapshot=()=>({goal_id:id,revision:"9007199254740993",state:"paused",created_at:100,updated_at:101,
  checkpoints:{total:1,recent:[{index:1,at:101}]},
  linked_jobs:{total:1,recent:[{job_id:job,has_retained_receipt:true}]},
  native:{total:1,recent:[{number:1,started_at:100,ended_at:101,job_id:job,outcome:"progress",phase:"confirmed"}],active:null,managed:true,awaiting_answer:false},
  workers:{high_watermark:"1",retained:1,active:0,recent:[{sequence:"1",worker:"secondary",phase:"acknowledged",follow_up_of:null,has_profile:false,has_retained_proof:false}]},
  browser:{current:{revision:"1",status:"paused",remaining:2,project_scope:null,generation_held:false},
    archived_retained:0,archived_recent:[],events:{goal_id:id,next_after:"1",high_watermark:"1",retained_from:"1",history_gap:false,has_more:false,
      events:[{goal:id,sequence:"1",at:100,kind:"paused"}]}}});
function fixture({remote=false,view=snapshot()}={}){
  const calls=[],nodes=[];
  const add=(parent,tag,textContent)=>{
    const row={tag,textContent,children:[],setAttribute(){},replaceChildren(){this.children=[];}};
    parent.children.push(row);nodes.push(row);return row;
  };
  const root={children:[]};
  const render=runInNewContext(source.slice(start,end)+"\nrenderSessionSummary;",{
    remote,add,Date,encodeURIComponent,
    request:async path=>{calls.push(path);return view;}
  });
  render(root,{id});
  return {calls,nodes,button:nodes.find(n=>n.tag==="button"),root};
}
test("explicit coherent session snapshot renders bounded source groups and exact revision",async()=>{
  const f=fixture();
  assert.equal(f.calls.length,0);
  await f.button.onclick();
  assert.deepEqual(f.calls,["goal-session?goal_id="+id]);
  assert.ok(f.nodes.some(n=>n.textContent.includes("9007199254740993")));
  for(const name of ["Native iterations (1)","Worker assignments (1 retained)","Browser enrollments","Linked jobs (1)","Goal checkpoints (1)"])
    assert.ok(f.nodes.some(n=>n.textContent===name),name);
});
test("cross-goal or oversized session data fails closed; remote renders nothing",async()=>{
  for(const view of [Object.assign(snapshot(),{goal_id:"c".repeat(32)}),
    Object.assign(snapshot(),{linked_jobs:{total:17,recent:Array(17).fill({job_id:job,has_retained_receipt:true})}})]){
    const f=fixture({view});
    await f.button.onclick();
    assert.ok(f.nodes.some(n=>n.textContent.startsWith("Invalid")));
    assert.ok(!f.nodes.some(n=>n.textContent.startsWith("Linked jobs (")));
  }
  const f=fixture({remote:true});
  assert.equal(f.root.children.length,0);
  assert.equal(f.calls.length,0);
});
