import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {runInNewContext} from "node:vm";

const source = readFileSync(new URL("../src/http/dashboard/app.js", import.meta.url), "utf8");
function section(start, end) {
  const a = source.indexOf(start);
  const b = source.indexOf(end, a + start.length);
  assert.ok(a >= 0 && b > a);
  return source.slice(a,b);
}
class Element {
  constructor(tag) { this.tag = tag; this.children = []; this.textContent = ""; }
  append(child) { this.children.push(child); }
  focus() { this.focused = true; }
  select() { this.selected = true; }
  set innerHTML(_) { throw Error("unsafe HTML"); }
}
const {goalDisplayState, renderClientContinuation} = runInNewContext(
  section("function add(parent, tag, value)", "function table(id, rows)") +
  section("function goalDisplayState(goal)", "async function showGoal(") +
  "\n({goalDisplayState,renderClientContinuation});",
  {document:{createElement: tag => new Element(tag)}}
);
const id = "ab".repeat(16);
const goal = {id, state:"running", live_state:"stalled", description:"PRIVATE_FIXTURE",
  client_continuation:{driver:"client", status:"continue",next_action:"Inspect actual work"}};
test("client-driven state is not presented as a dead model process", () => {
  assert.equal(goalDisplayState(goal), "Client-driven · continue");
  assert.equal(goalDisplayState({...goal,client_continuation:{driver:"gateway",status:"reconcile_controller"}}),"stalled");
  assert.equal(goalDisplayState({...goal,state:"paused",live_state:undefined}),"paused");
});
test("resume prompt is explicit, bounded to goal ID, and selects on click", () => {
  const parent = new Element("div");
  renderClientContinuation(parent, goal);
  const [section] = parent.children;
  const input = section.children.find(x=>x.tag==="textarea");
  const button = section.children.find(x=>x.tag==="button");
  assert.equal(input.readOnly,true);
  assert.ok(input.value.includes(id));
  assert.doesNotMatch(input.value,/PRIVATE_FIXTURE/);
  assert.match(input.value,/Respect pause, cancellation/);
  button.onclick();
  assert.ok(input.focused && input.selected);
});
test("terminal and gateway-owned goals do not offer client continuation", () => {
  for(const other of [{...goal,state:"completed"},{...goal,client_continuation:{driver:"gateway"}}]){
    const parent=new Element("div");
    renderClientContinuation(parent,other);
    assert.equal(parent.children.length,0);
  }
});
