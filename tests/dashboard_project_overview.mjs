import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {test} from "node:test";
const source=readFileSync(new URL("../src/http/dashboard/app.js",import.meta.url),"utf8");
const start=source.indexOf("function clearProjectOverview("),end=source.indexOf("async function loadGoals(",start);
assert.ok(start>=0&&end>start);
const scopeA="g-p-"+"a".repeat(32),scopeB="g-p-"+"b".repeat(32);
const idA="a".repeat(32),idB="b".repeat(32),idC="c".repeat(32);
const row=(goal_id,description,status="paused")=>({goal_id,description,status});
const snapshot={projects:[
  {project_scope:scopeA,groups:[{group:null,chats:[row(idA,"<b>text only</b>")]},
    {group:"Research",chats:[row(idB,"Second","armed")]}]},
  {project_scope:scopeB,groups:[{group:"Research",chats:[row(idC,"Third","stopped")]}]}
]};
function fixture({remote=false,response=snapshot,deferred=false,approval=true,mutationError=false,folderResponse}={}){
  const calls=[],mutations=[],opened=[],elements=new Map();
  let resolve;
  const el=(tag,textContent="")=>({tag,textContent,children:[],hidden:false,disabled:false,
    replaceChildren(){this.children=[];}});
  const byId=id=>{if(!elements.has(id))elements.set(id,el(id));return elements.get(id);};
  const add=(parent,tag,text)=>{const node=el(tag,text);parent.children.push(node);return node;};
  const request=async(path,body)=>{
    calls.push(path);
    if(body){mutations.push(JSON.parse(JSON.stringify(body)));if(mutationError)throw Error("Stale catalog");return body.action==="update_related_folders"?folderResponse:{status:"catalog_updated"};}
    if(path.startsWith("goal-browser?related_folders="))return folderResponse;
    return deferred?new Promise(r=>{resolve=r;}):response;
  };
  const api=runInNewContext("let projectOverviewGeneration=0;"+source.slice(start,end)+
    "\n({clearProjectOverview,renderProjectOverview,inspectProjectOverview})",
    {remote,request,byId,add,confirm:()=>approval,showGoal:async id=>{opened.push(id);},goalError:error=>{throw error;}});
  const list=()=>byId("project-overview-list");
  const all=(node=list())=>[node,...node.children.flatMap(all)];
  return {api,calls,mutations,opened,byId,list,all,resolve:value=>resolve(value)};
}
test("project-wide overview is a single explicit read and preserves distinct scopes",async()=>{
  const f=fixture();
  assert.equal(f.calls.length,0);
  await f.api.inspectProjectOverview();
  assert.deepEqual(f.calls,["goal-browser?view=organization"]);
  assert.equal(f.list().children.length,2);
  assert.deepEqual(f.all().filter(n=>n.tag==="h4").map(n=>n.textContent),["Ungrouped","Research","Research"]);
  const buttons=f.all().filter(n=>n.tag==="button");
  assert.deepEqual(buttons.map(n=>n.textContent),["<b>text only</b>","Second","Third"]);
  await buttons[2].onclick();
  assert.deepEqual(f.opened,[idC]);
  assert.match(f.byId("project-overview-status").textContent,/3 retained/);
});
test("malformed duplicate and oversized projections fail closed",async()=>{
  const malformed=[
    {projects:[{project_scope:"unverified",groups:[]}]},
    {projects:[snapshot.projects[0],snapshot.projects[0]]},
    {projects:[{project_scope:scopeA,groups:[{group:"Research",chats:[row(idA,"A"),row(idA,"B")]}]}]},
    {projects:[{project_scope:scopeA,groups:[{group:"Research",chats:Array.from({length:9},(_,i)=>row(String(i).repeat(32),"A"))}]}]},
    {projects:[{project_scope:scopeA,groups:[{group:"Research",chats:[row(idA,"A","unknown")]}]}]},
  ];
  for(const response of malformed){
    const f=fixture({response});
    await f.api.inspectProjectOverview();
    assert.equal(f.list().children.length,0);
    assert.match(f.byId("project-overview-status").textContent,/Invalid project overview/);
  }
});
test("remote, unpaired and stale response paths do not expose project data",async()=>{
  const remote=fixture({remote:true});
  await remote.api.inspectProjectOverview();
  assert.equal(remote.calls.length,0);
  const f=fixture({deferred:true});
  const pending=f.api.inspectProjectOverview();
  await f.api.inspectProjectOverview();
  assert.equal(f.calls.length,1);
  f.api.clearProjectOverview();
  f.resolve(snapshot);
  await pending;
  assert.equal(f.list().children.length,0);
  assert.equal(f.byId("project-overview").hidden,true);
  await f.api.inspectProjectOverview();
  assert.equal(f.calls.length,1);
});
test("empty project overview remains a valid explicit result",async()=>{
  const f=fixture({response:{projects:[]}});
  await f.api.inspectProjectOverview();
  assert.match(f.byId("project-overview-status").textContent,/No retained/);
  assert.equal(f.list().children.length,0);
});

const token="a".repeat(64);
const catalogSnapshot={projects:[{project_scope:scopeA,catalog_token:token,groups:[
  {group:null,chats:[row(idA,"Existing chat")]},{group:"Research",chats:[]}
]}]};
const flush=()=>new Promise(r=>setImmediate(r));
const button=(f,label)=>f.all().find(n=>n.tag==="button"&&n.textContent===label);
test("related folders are loaded on demand and saved with the exact local snapshot",async()=>{
  const response={projects:[{...catalogSnapshot.projects[0],related_folders_supported:true}]};
  const folderResponse={token,available:["/approved/notes"],folders:[{path:"/lost",available:false}]};
  const f=fixture({response,folderResponse});
  await f.api.inspectProjectOverview();
  assert.deepEqual(f.calls,["goal-browser?view=organization"]);
  await button(f,"Related folders").onclick();
  assert.equal(f.calls[1],"goal-browser?related_folders="+scopeA);
  assert.ok(f.all().some(n=>n.textContent==="/lost (saved folder unavailable)"));
  const checks=f.all().filter(n=>n.type==="checkbox");
  checks.find(n=>n.value==="/approved/notes").checked=true;
  checks.find(n=>n.value==="/lost").checked=false;
  await button(f,"Save related folders").onclick();
  assert.deepEqual(f.mutations,[{action:"update_related_folders",project_scope:scopeA,
    expected:token,folders:["/approved/notes"],confirm:true}]);
});
test("explicit empty group controls send confirmed exact scope and catalog token",async()=>{
  const f=fixture({response:catalogSnapshot});
  await f.api.inspectProjectOverview();
  assert.ok(f.all().some(n=>n.textContent==="Empty group"));
  const field=f.all().find(n=>n.tag==="input");
  field.value="Planning";
  button(f,"Create group").onclick();await flush();
  assert.deepEqual(f.mutations[0],{
    action:"group_catalog",project_scope:scopeA,expected:token,change:{kind:"create",name:"Planning"},confirm:true
  });
  f.all().find(n=>n.tag==="select").value="Research";
  f.all().find(n=>n.tag==="input").value="Development";
  button(f,"Rename group").onclick();await flush();
  assert.deepEqual(f.mutations[1].change,{kind:"rename",group:"Research",name:"Development"});
  f.all().find(n=>n.tag==="select").value="Research";
  button(f,"Delete group").onclick();await flush();
  assert.deepEqual(f.mutations[2].change,{kind:"delete",group:"Research"});
  assert.equal(f.calls.length,7);
});
test("declined, invalid and stale catalog edits cannot repeat a mutation",async()=>{
  const no=fixture({response:catalogSnapshot,approval:false});
  await no.api.inspectProjectOverview();
  no.all().find(n=>n.tag==="input").value="Group";
  button(no,"Create group").onclick();await flush();
  assert.equal(no.mutations.length,0);
  const stale=fixture({response:catalogSnapshot,mutationError:true});
  await stale.api.inspectProjectOverview();
  const name=stale.all().find(n=>n.tag==="input");
  name.value="A".repeat(61);
  button(stale,"Create group").onclick();await flush();
  assert.equal(stale.mutations.length,0);
  name.value="Group";
  button(stale,"Create group").onclick();await flush();
  assert.equal(stale.mutations.length,1);
  assert.equal(stale.list().children.length,0);
  assert.match(stale.byId("project-overview-status").textContent,/Stale catalog/);
  assert.equal(stale.calls.length,2);
});
