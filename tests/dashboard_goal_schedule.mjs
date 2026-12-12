import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {runInNewContext} from "node:vm";

const app=readFileSync(new URL("../src/http/dashboard/app.js",import.meta.url),"utf8");
const start=app.indexOf("function renderGoalSchedule(");
const end=app.indexOf("async function showGoal(",start);
assert.ok(start>=0&&end>start);
const id="a".repeat(32),token="b".repeat(64);

function fixture({remote=false,approve=true}={}){
  const calls=[];
  const add=(parent,tag,textContent)=>{
    const row={tag,textContent,children:[],isConnected:true,setAttribute(){}};
    parent.children.push(row);
    return row;
  };
  const parent={children:[]};
  const render=runInNewContext(app.slice(start,end)+"\nrenderGoalSchedule",{
    add,remote,confirm:()=>approve,request:async(path,body)=>{
      calls.push([path,body?JSON.parse(JSON.stringify(body)):undefined]);
      return body?{scheduled:true,state:"cancelled",at:100}:
        {scheduled:true,state:"pending",at:100,token,recurrence:{remaining:2}};
    }
  });
  render(parent,id);
  const [inspect,status,cancel]=parent.children[0]?.children||[];
  return {parent,inspect,status,cancel,calls};
}

test("a local operator explicitly inspects and cancels the exact pending schedule",async()=>{
  const f=fixture();
  assert.equal(f.calls.length,0);
  assert.equal(f.cancel.hidden,true);
  await f.inspect.onclick();
  assert.match(f.status.textContent,/pending.*2 occurrences remaining/);
  assert.equal(f.cancel.hidden,false);
  await f.cancel.onclick();
  assert.deepEqual(f.calls,[
    ["goal-schedule?goal_id="+id,undefined],
    ["goal-schedule",{action:"cancel",goal_id:id,expected:token,confirm:true}]
  ]);
  assert.equal(f.cancel.hidden,true);
});

test("remote view and declined confirmation do not submit schedule actions",async()=>{
  const remote=fixture({remote:true});
  assert.equal(remote.parent.children.length,0);
  const local=fixture({approve:false});
  await local.inspect.onclick();
  await local.cancel.onclick();
  assert.equal(local.calls.length,1);
});
