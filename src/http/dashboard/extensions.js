// Local extension console: review immutable snapshots, then explicitly apply.
const extensionDefs = [
  ["skill plan", "Preview local skill", ["Absolute skill folder"], "skill"],
  ["skill github-inspect", "Inspect pinned GitHub repository", ["owner/repository", "Commit SHA"], "read"],
  ["skill git-inspect", "Inspect local Git repository", ["Absolute repository", "Commit SHA"], "read"],
  ["skill github-plan", "Preview pinned GitHub skill", ["owner/repository", "Commit SHA", "Archive SHA256", "Skill folder"], "repo"],
  ["skill git-plan", "Preview pinned Git skill", ["Absolute repository", "Commit SHA", "Archive SHA256", "Skill folder"], "repo"],
  ["skill install", "Replay reviewed skill installation", ["Absolute skill folder", "Reviewed SHA256"], "write"],
  ["skill github-install", "Replay reviewed GitHub skill installation", ["owner/repository", "Commit SHA", "Archive SHA256", "Skill folder", "Reviewed SHA256"], "write"],
  ["skill git-install", "Replay reviewed Git skill installation", ["Absolute repository", "Commit SHA", "Archive SHA256", "Skill folder", "Reviewed SHA256"], "write"],
  ["skill update", "Update skill", ["Absolute skill folder", "Current SHA256", "Reviewed new SHA256"], "write"],
  ["skill github-update", "Update GitHub skill", ["owner/repository", "Commit SHA", "Archive SHA256", "Skill folder", "Current SHA256", "Reviewed new SHA256"], "write"],
  ["skill git-update", "Update Git skill", ["Absolute repository", "Commit SHA", "Archive SHA256", "Skill folder", "Current SHA256", "Reviewed new SHA256"], "write"],
  ["skill diff", "Compare local skill", ["Skill name", "Current SHA256", "Absolute new folder"], "read"],
  ["skill diff-retained", "Compare retained skill versions", ["Skill name", "Current SHA256", "Retained SHA256"], "read"],
  ["skill rollback", "Rollback skill", ["Skill name", "Current SHA256", "Retained SHA256"], "write"],
  ["skill remove", "Remove skill (retain bytes)", ["Skill name", "Current SHA256"], "write"],
  ["skill purge", "Purge inactive skill version", ["Skill name", "Retained SHA256"], "write"],
  ["skill discard-stage", "Discard incomplete skill stage", ["Stage SHA256"], "write"],
  ["skill discard-purge", "Recover skill purge", ["Stage SHA256"], "write"],
  ["skill enable", "Enable skill", ["Skill name"], "write"],
  ["skill disable", "Disable skill", ["Skill name"], "write"],
  ["skill grant", "Grant skill", ["Client ID", "Skill name"], "write"],
  ["skill revoke", "Revoke skill", ["Client ID", "Skill name"], "write"],
  ["skill read", "Read skill", ["Skill name"], "read"],
  ["skill resource", "Read skill resource", ["Skill name", "Relative resource path"], "read"],
  ["native plan", "Preview native executable", ["Provider ID", "Absolute executable"], "native"],
  ["native register", "Replay reviewed native registration", ["Provider ID", "Absolute executable", "Reviewed version"], "write"],
  ["native approve", "Replay reviewed native approval", ["Provider ID", "Reviewed tool inventory SHA256"], "write"],
  ["native probe", "Probe native tool inventory", ["Provider ID"], "probe"],
  ["native update", "Update native provider", ["Provider ID", "Current version", "Absolute executable", "Reviewed new version"], "write"],
  ["native rollback", "Rollback native provider", ["Provider ID", "Current version", "Retained version"], "write"],
  ["native purge", "Purge inactive native version", ["Provider ID", "Retained version"], "write"],
  ["native discard-stage", "Discard native stage", ["Exact stage filename"], "write"],
  ["config plan", "Preview MCP configuration", ["Absolute JSON configuration"], "config"],
  ["config replay", "Replay exact reviewed config import", ["JSON array of approval JSON and SHA256 strings"], "replay"],
  ["package plan", "Preview pinned npm/PyPI lock", ["Absolute JSON lock path"], "package"],
  ["package install", "Replay reviewed package installation", ["Absolute JSON lock path", "Reviewed lock SHA256"], "write"],
  ["package update", "Update or rollback reviewed package", ["Absolute JSON lock path", "Reviewed lock SHA256", "Current lock SHA256"], "write"],
  ["package probe", "Probe reviewed package tools", ["Provider ID"], "package-probe"],
  ["package approve", "Replay reviewed package approval", ["Provider ID", "Reviewed tool SHA256"], "write"],
  ["package uninstall", "Uninstall reviewed package", ["Provider ID", "Current lock SHA256"], "write"],
  ["provider probe", "Probe registered provider", ["Provider ID"], "read"],
  ["provider enable", "Enable non-native provider", ["Provider ID"], "write"],
  ["provider disable", "Disable provider", ["Provider ID"], "write"],
  ["provider remove", "Remove provider (retain managed bytes)", ["Provider ID"], "write"],
  ["provider grant", "Grant provider tool", ["Client ID", "Provider ID", "Tool name"], "write"],
  ["provider revoke", "Revoke provider tool", ["Client ID", "Provider ID", "Tool name"], "write"]
];
const extensionDraftKey = "veyl-extension-draft";
let extensionEpoch = 0, extensionBusy = false, extensionInventoryLoaded = false;
let extensionRenderedAction = null, extensionInventoryPromise = null, extensionInventoryGeneration = 0;
const extensionForm = byId("extension-form"), extensionAction = byId("extension-action");
byId("extension-manager").hidden = remote;
for (const [key,title] of extensionDefs) add(extensionAction,"option",title).value = key;
function currentExtensionValues() {
  return Array.from(byId("extension-fields").querySelectorAll("input,textarea"), input => input.value);
}
function readExtensionDraft() {
  if (remote) return null;
  try {
    const raw = sessionStorage.getItem(extensionDraftKey);
    if (!raw) return null;
    const draft = JSON.parse(raw);
    if (!draft || typeof draft.action !== "string" || !Array.isArray(draft.values)) return null;
    if (!extensionDefs.some(d => d[0] === draft.action)) return null;
    return { action: draft.action, values: draft.values.map(v => typeof v === "string" ? v : "") };
  } catch { return null; }
}
function saveExtensionDraft(action = extensionAction.value, values = currentExtensionValues()) {
  if (remote) return;
  try { sessionStorage.setItem(extensionDraftKey, JSON.stringify({ action, values })); } catch {}
}
function clearExtensionDraft() {
  try { sessionStorage.removeItem(extensionDraftKey); } catch {}
}
function resetExtensionReview() {
  extensionEpoch++;
  byId("extension-review").hidden = true;
  byId("extension-result").textContent = "";
  byId("extension-selection").replaceChildren();
  byId("extension-approval-actions").replaceChildren();
}
function extensionControls(busy) {
  extensionBusy = busy;
  for (const element of extensionForm.querySelectorAll("input,textarea,select,button")) element.disabled = busy;
  byId("extension-refresh").disabled = busy;
  for (const element of byId("extension-approval-actions").querySelectorAll("button")) element.disabled = busy;
}
function resetExtensionSession() {
  extensionInventoryLoaded = false;
  extensionInventoryPromise = null;
  extensionInventoryGeneration++;
  clearExtensionDraft();
  byId("extension-inventory").replaceChildren();
  byId("extension-status").textContent = "";
  extensionControls(false);
  renderExtensionFields([], true);
}
function renderExtensionFields(values, force = false) {
  const action = extensionAction.value;
  const def = extensionDefs.find(d => d[0] === action);
  if (!def) return;
  const fields = byId("extension-fields");
  if (!force && values === undefined && extensionRenderedAction === action
      && fields.querySelectorAll("input,textarea").length === def[2].length) {
    byId("extension-submit").textContent = ["write","replay"].includes(def[3]) ? "Review operation" : "Preview / inspect";
    return;
  }
  const draft = values === undefined ? readExtensionDraft() : null;
  const resolved = Array.isArray(values) ? values : (draft?.action === action ? draft.values : []);
  resetExtensionReview();
  fields.replaceChildren();
  for (const [i,label] of def[2].entries()) {
    const wrap = add(fields,"div","");
    wrap.className = "field";
    const id = "extension-input-" + i;
    add(wrap,"label",label).htmlFor = id;
    const input = add(wrap,def[3]==="replay"?"textarea":"input","");
    input.id=id; input.required=true; input.autocomplete="off"; input.spellcheck=false; input.maxLength=def[3]==="replay"?8192:1024;
    input.value=resolved[i] || "";
    input.addEventListener("input",()=>{ resetExtensionReview(); saveExtensionDraft(action); });
  }
  extensionRenderedAction = action;
  byId("extension-submit").textContent = ["write","replay"].includes(def[3]) ? "Review operation" : "Preview / inspect";
}
extensionAction.addEventListener("change",() => {
  if (extensionAction.value === extensionRenderedAction) return;
  renderExtensionFields([], true);
  saveExtensionDraft(extensionAction.value, []);
});
const initialExtensionDraft = readExtensionDraft();
if (initialExtensionDraft) extensionAction.value = initialExtensionDraft.action;
renderExtensionFields(initialExtensionDraft?.values, true);
function extensionSelect(key,values) {
  if (extensionBusy) return;
  extensionAction.value=key;
  renderExtensionFields(values, true);
  saveExtensionDraft(key);
  extensionForm.scrollIntoView({block:"nearest"});
  byId("extension-input-0")?.focus();
}
function extensionError(error) { byId("extension-status").textContent=error.message; }
async function loadExtensionInventory() {
  if (remote || !csrf || extensionBusy) return;
  if (extensionInventoryPromise) return extensionInventoryPromise;
  const session=csrf;
  const generation=++extensionInventoryGeneration;
  extensionInventoryPromise=(async()=>{
    const data=await request("extensions");
    if (generation!==extensionInventoryGeneration || session!==csrf || byId("dashboard").hidden) return;
    const list=byId("extension-inventory");
    list.replaceChildren();
    for (const skill of data.skills) {
      const row=add(list,"li","");
      add(row,"strong",skill.name+" · Skill · "+(skill.enabled?"enabled":"disabled"));
      if (skill.sha256) {
        add(row,"code",skill.sha256);
        button(row,"Compare",async()=>extensionSelect("skill diff-retained",[skill.name,skill.sha256]));
        button(row,"Rollback",async()=>extensionSelect("skill rollback",[skill.name,skill.sha256]));
        button(row,"Remove",async()=>extensionSelect("skill remove",[skill.name,skill.sha256]));
      }
      button(row,"Details",async()=>showDetails(skill));
    }
    for (const provider of data.providers) {
      const row=add(list,"li","");
      add(row,"strong",provider.id+" · "+(provider.native_identity?"Native":provider.bundle_sha256?"Reviewed package":provider.transport)+" · "+(provider.enabled?"enabled":"disabled"));
      if (provider.bundle_sha256) {
        add(row,"code",provider.bundle_sha256);
        button(row,"Review tools",async()=>extensionSelect("package probe",[provider.id]));
      }
      if (provider.native_version) {
        add(row,"code",provider.native_version);
        button(row,"Review tools",async()=>extensionSelect("native probe",[provider.id]));
        button(row,"Update",async()=>extensionSelect("native update",[provider.id,provider.native_version]));
        button(row,"Rollback",async()=>extensionSelect("native rollback",[provider.id,provider.native_version]));
      }
      button(row,"Details",async()=>showDetails(provider));
    }
    if (!list.children.length) add(list,"li","No configured extensions.");
    extensionInventoryLoaded=true;
  })();
  try {
    return await extensionInventoryPromise;
  } finally {
    extensionInventoryPromise=null;
  }
}
byId("extension-refresh").addEventListener("click",()=>loadExtensionInventory().catch(extensionError));
function showExtensionReview(result) {
  byId("extension-review").hidden=false;
  byId("extension-result").textContent=JSON.stringify(result,null,2);
}
async function extensionRun(args,epoch,mutation) {
  if (remote || !csrf || epoch!==extensionEpoch || extensionBusy) return;
  const session=csrf;
  extensionControls(true);
  byId("extension-status").textContent=mutation?"Applying reviewed operation…":"Inspecting…";
  try {
    const result=await request("extensions",{args,confirm:true});
    if (epoch!==extensionEpoch || session!==csrf) return;
    byId("extension-status").textContent=mutation?"Operation completed.":"Review the result below.";
    return result;
  } catch(error) {
    if (epoch===extensionEpoch && session===csrf) extensionError(error);
  } finally {
    if (session===csrf) extensionControls(false);
  }
}
function extensionApply(label,argsFor,epoch) {
  const action=button(byId("extension-approval-actions"),label,async()=>{
    if (epoch!==extensionEpoch || extensionBusy) return;
    const args=argsFor();
    if (!args) { byId("extension-status").textContent="Select 1–8 reviewed providers."; return; }
    if (!window.confirm("Apply exact reviewed operation? "+args.slice(0,2).join(" "))) return;
    const result=await extensionRun(args,epoch,true);
    if (!result || epoch!==extensionEpoch) return;
    clearExtensionDraft();
    resetExtensionReview();
    showExtensionReview(result);
    await loadExtensionInventory();
    await refresh();
  });
  action.className="primary-action";
}
extensionForm.addEventListener("submit",async event=>{
  event.preventDefault();
  if (remote || extensionBusy) return;
  if (!csrf) { extensionError(Error("Dashboard session not ready; retry.")); return; }
  const action=extensionAction.value;
  const values=currentExtensionValues();
  saveExtensionDraft(action,values);
  resetExtensionReview();
  const epoch=extensionEpoch;
  const [key,,,kind]=extensionDefs.find(d=>d[0]===action);
  const command=key==="skill resource"?["skill","read"]:key.split(" ");
  let args=[...command,...(kind==="native"?values.slice(1):values)];
  if (kind==="replay") {
    try {
      const pairs=JSON.parse(values[0]);
      if (!Array.isArray(pairs) || !pairs.length || pairs.length>16 || pairs.length%2 || !pairs.every(v=>typeof v==="string")) throw Error();
      args=["config","import",...pairs];
    } catch { extensionError(Error("Expected 1–8 exact approval/digest pairs.")); return; }
  }
  if (kind==="write" || kind==="replay") {
    showExtensionReview({args,note:"Explicit operator approval required; lifecycle and permission checks apply."});
    extensionApply("Apply reviewed operation",()=>args,epoch);
    return;
  }
  if (key.endsWith(" probe") && !window.confirm("Start an explicit provider probe?")) return;
  const result=await extensionRun(args,epoch,false);
  if (!result || epoch!==extensionEpoch) return;
  showExtensionReview(kind==="native" ? {provider_id:values[0],...result} : result);
  if (kind==="skill") extensionApply("Install disabled skill",()=>["skill","install",values[0],result.receipt.sha256],epoch);
  if (kind==="repo") extensionApply("Install disabled skill",()=>["skill",command[1].replace("-plan","-install"),...values,result.receipt.sha256],epoch);
  if (kind==="native") extensionApply("Register disabled native",()=>["native","register",values[0],values[1],result.version],epoch);
  if (kind==="probe") extensionApply("Approve exact native tools",()=>["native","approve",values[0],result.tools_sha256],epoch);
  if (kind==="package") extensionApply("Install reviewed package disabled",()=>["package","install",values[0],result.lock_sha256],epoch);
  if (kind==="package-probe") extensionApply("Approve exact package tools",()=>["package","approve",values[0],result.tools_sha256],epoch);
  if (kind==="config") {
    const ready=[];
    for (const entry of result.entries) {
      if (entry.status!=="ready") continue;
      const label=add(byId("extension-selection"),"label","");
      const box=add(label,"input",""); box.type="checkbox";
      add(label,"span",entry.id+" · "+entry.sha256);
      ready.push([box,entry]);
    }
    if (ready.length) extensionApply("Import selected disabled providers",()=>{
      const selected=ready.filter(([box])=>box.checked);
      if (!selected.length || selected.length>8) return null;
      return ["config","import",...selected.flatMap(([,entry])=>[entry.approval,entry.sha256])];
    },epoch);
  }
});
