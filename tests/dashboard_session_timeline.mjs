import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";

const source=readFileSync(new URL("../src/http/dashboard/app.js",import.meta.url),"utf8");
const first=source.indexOf("function renderSessionSummary(");
const last=source.indexOf("function renderBrowserControls(",first);
assert.ok(first>=0&&last>first);
const id="a".repeat(32);
const events=[
  {at:100,source:"native",sequence:"1",kind:"iteration_started"},
  {at:101,source:"browser",sequence:"9007199254740993",kind:"paused"},
];

function setup(view) {
  const nodes=[],calls=[];
  const parent={children:[]};
  function add(parent,tag,textContent){
    const node={tag,textContent,children:[],setAttribute(){},replaceChildren(){this.children=[];}};
    parent.children.push(node);
    nodes.push(node);
    return node;
  }
  const render=runInNewContext(source.slice(first,last)+"\nrenderSessionSummary;",{
    remote:false,add,Date,encodeURIComponent,
    request:async path=>{calls.push(path);return view;},
  });
  render(parent,{id});
  return {nodes,calls,button:nodes.find(row=>row.textContent==="Show chronological events")};
}

test("paired timeline renders retained rows only on explicit inspection",async()=>{
  const fixture=setup({goal_id:id,events,older_retained:true});
  assert.deepEqual(fixture.calls,[]);
  await fixture.button.onclick();
  assert.deepEqual(fixture.calls,["goal-session/timeline?goal_id="+id]);
  assert.ok(fixture.nodes.some(row=>row.textContent.includes("native · iteration started")));
  assert.ok(fixture.nodes.some(row=>row.textContent.includes("browser · paused")));
  assert.ok(fixture.nodes.some(row=>row.textContent==="Showing the latest 32 events."));
});

test("different goal, descending time and excess records fail closed",async()=>{
  for(const view of [
    {goal_id:"b".repeat(32),events,older_retained:false},
    {goal_id:id,events:events.toReversed(),older_retained:false},
    {goal_id:id,events:Array(33).fill(events[0]),older_retained:true},
  ]){
    const fixture=setup(view);
    await fixture.button.onclick();
    assert.ok(fixture.nodes.some(row=>row.textContent==="Invalid session timeline"));
    assert.ok(!fixture.nodes.some(row=>row.tag==="li"));
  }
});
