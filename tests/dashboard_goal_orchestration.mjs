// Exercise the actual dashboard render helpers without a gateway or browser.
// Full authenticated browser integration is a separate acceptance gate.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {runInNewContext} from "node:vm";

const source = readFileSync(new URL("../src/http/dashboard/app.js", import.meta.url), "utf8");
function section(start, end) {
  const a = source.indexOf(start);
  const b = source.indexOf(end, a + start.length);
  assert.ok(a >= 0 && b > a, "render helper source not found");
  return source.slice(a, b);
}
class Element {
  constructor(tag) { this.tag = tag; this.value = ""; this.children = []; }
  set textContent(value) { this.value = String(value); this.children = []; }
  get textContent() { return [this.value, ...this.children.map(node => node.textContent)].join("\n"); }
  append(child) { this.children.push(child); }
  set innerHTML(_) { throw Error("untrusted HTML must not be rendered"); }
}
const render = runInNewContext(
  section("function add(parent, tag, value)", "function table(id, rows)") +
  section("function goalItems(parent, title, values, render)", "async function showGoal(") +
  "\nrenderGoalOrchestration;", {document: {createElement: tag => new Element(tag)}}
);
const view = goal => { const parent = new Element("div"); render(parent, goal); return parent.textContent; };
const plan = {
  reviewer: "reviewer", profile: {name: "check"}, commit: "commit-fixture",
  tree: "tree-fixture", expected_stdout_sha256: "stdout-digest",
  nonce: "DO_NOT_RENDER_NONCE", request_id: "DO_NOT_RENDER_REQUEST",
  credential_binding: "DO_NOT_RENDER_BINDING",
};
test("older goals render no new orchestration sections", () => {
  assert.equal(view({}), "");
  assert.equal(view({require_review: false, workers: {offers: []}, execution: {active: null}}), "");
});
test("review phases require explicit persisted operator proof", () => {
  assert.match(view({require_review: true}), /awaiting local operator preparation/);
  const prepared = view({require_review: true, review: plan});
  assert.match(prepared, /Prepared · awaiting reviewer dispatch/);
  assert.match(prepared, /Pinned commit: commit-fixture/);
  assert.match(prepared, /Expected stdout SHA-256: stdout-digest/);
  assert.doesNotMatch(prepared, /DO_NOT_RENDER|Accepted by operator/);
  const dispatching = view({require_review: true, review: {...plan, dispatching: true}});
  assert.match(dispatching, /Dispatch recorded · awaiting verified evidence/);
  assert.doesNotMatch(dispatching, /Accepted by operator|running/);
  const accepted = view({require_review: true, review: {...plan, dispatching: true,
    proof: {job_id: "verified-job", receipt_sha256: "signed-digest"}}});
  assert.match(accepted, /Accepted by operator/);
  assert.match(accepted, /Accepted job: verified-job/);
  assert.match(accepted, /Receipt SHA-256: signed-digest/);
  assert.doesNotMatch(accepted, /DO_NOT_RENDER/);
});
test("worker offer phases distinguish context, dispatch and verified acknowledgement", () => {
  const message = "<img src=x onerror=alert(1)>";
  const offers = [
    {sequence: 1, worker: "one", phase: "claimed", message, claim: "DO_NOT_RENDER_CLAIM", binding: "DO_NOT_RENDER_BINDING"},
    {sequence: 2, worker: "two", phase: "dispatching", message: "check", operation: {...plan, profile: {name: "worker"}}},
    {sequence: 3, worker: "three", phase: "acknowledged", message: "done", result: "result",
      operation: {profile: {name: "worker"}, commit: "commit-fixture"}, proof: {job_id: "job-three", receipt_sha256: "digest-three"}},
    {sequence: 4, worker: "four", phase: "cancelled", message: "cancelled"},
  ];
  const result = view({workers: {offers}});
  assert.match(result, /2 active offers/);
  assert.match(result, /not live process status/);
  assert.ok(result.includes(message));
  assert.match(result, /Context only · no job admission/);
  assert.match(result, /Scoped profile: worker/);
  assert.match(result, /Acknowledged job: job-three/);
  assert.match(result, /Receipt SHA-256: digest-three/);
  assert.match(result, /#4 · four · cancelled/);
  assert.doesNotMatch(result, /DO_NOT_RENDER/);
});
test("uncertain continuation is explicitly not a replay instruction", () => {
  const result = view({execution: {active: {continuation: {generation: 7, phase: "uncertain",
    request_id: "DO_NOT_RENDER_REQUEST", argv_sha256: "DO_NOT_RENDER_ARGV"}}}});
  assert.match(result, /Generation 7 · uncertain/);
  assert.match(result, /do not replay automatically/);
  assert.doesNotMatch(result, /DO_NOT_RENDER/);
});
test("real goal detail invokes the helper and renders history phases", () => {
  const body = section("async function showGoal(", 'byId("goals-refresh").onclick');
  assert.match(body, /renderGoalOrchestration\(detail, goal\)/);
  assert.match(body, /turn\.continuation\.generation/);
  assert.doesNotMatch(body, /execution\.active\.number \+ " running"/);
});
