"use strict";

const byId = id => document.getElementById(id);
const api = "/dashboard/api/";
let browserEventStream=null,browserEventResume=null;
function closeBrowserEvents(message="Live events stopped."){
  const current=browserEventStream;
  if(!current)return;
  browserEventStream=null;
  current.source.close();
  current.finish(message);
}
window.addEventListener("pagehide",()=>closeBrowserEvents());
const notice = byId("notice");
const remote = location.protocol === "https:";
const proofKey = "veyl-session-proof";
let csrf = remote ? sessionStorage.getItem(proofKey) : undefined;
let nextPage;
let currentJobCursor = "";
let jobRequest = 0;
let logRequest = 0;
let openJobLog;
const tabs = [...document.querySelectorAll('nav a[href^="#"]')];
let activeTab = "health";
let traceEnabled = false;
let traceExpiryTimer;
let liveInitialized = false;
let diagnosticsRequest = 0;
let diagnosticsBusy = false;
let diagnosticsSample = 0;
let liveBusy = false;
let liveTimer;
let lastSlowRefresh = 0;
let activityRenderKey;
let jobRenderKey;
let protectedRenderKey;
let liveGeneration = 0;
let jobsActive = false;
let activityActive = false;
let liveFailures = 0;
// Only visible, authenticated views poll; busy views retain one-second updates.
function liveDelay() {
  if (marketplacePollDue || traceEnabled && ["audit","jobs"].includes(activeTab)) return 1000;
  if (activeTab === "audit") return activityActive ? 1000 : 2500;
  if (activeTab === "jobs") return jobsActive || openJobLog ? 1000 : 2500;
  if (activeTab === "diagnostics" || activeTab === "goals" || activeTab === "clients") return 5000;
  return 10000;
}
function scheduleLive(delay = liveDelay()) {
  clearTimeout(liveTimer);
  liveTimer = undefined;
  if (!liveInitialized || document.hidden || byId("dashboard").hidden || liveBusy) return;
  liveTimer = setTimeout(liveTick, delay);
}
document.addEventListener("visibilitychange", () => scheduleLive(0));
function clearTracePreviews() {
  for (const cell of document.querySelectorAll("[data-trace-preview]")) {
    cell.textContent = cell.dataset.safeSummary || "";
    delete cell.dataset.tracePreview;
  }
  if (byId("detail-dialog").open && byId("detail-json").textContent.includes('"local_trace"')) {
    byId("detail-dialog").close();
  }
}
function commandPreview(record) {
  if (typeof record?.target_preview === "string") return record.target_preview;
  const args = record?.arguments;
  if (!args) return null;
  if (typeof args.command === "string") return args.command;
  if (Array.isArray(args.argv)) return JSON.stringify(args.argv);
  if (typeof args.profile === "string") return "Profile: " + args.profile;
  if (typeof args.job_id === "string") return "Job " + args.job_id;
  if (Array.isArray(args.sections)) return args.sections.join(", ");
  return null;
}
function renderTraceControl(message="",busy=false) {
  const control=byId("trace-toggle");
  const label=message|| (traceEnabled?"Clear local trace":"Enable local trace");
  control.title=label;
  control.setAttribute("aria-label",label);
  control.setAttribute("aria-pressed",String(traceEnabled));
  control.disabled=busy;
  byId("trace-state").textContent=message;
}
function updateTraceState(trace, requested) {
  clearTimeout(traceExpiryTimer);
  traceEnabled = trace.enabled === true && Number.isFinite(trace.remaining_ms) &&
    trace.remaining_ms > performance.now() - requested;
  if (!traceEnabled) clearTracePreviews();
  else traceExpiryTimer = setTimeout(() => {
    traceEnabled = false;
    clearTracePreviews();
    renderTraceControl("Trace expired");
  }, Math.max(0, trace.remaining_ms - (performance.now() - requested)));
}
byId("trace-controls").hidden = remote;
byId("diagnostics-nav").hidden = remote;
byId("goals-nav").hidden = remote;
const diagnosticNames = {resources:"Resources",gpu:"Graphics",storage:"Storage",network:"Network",audio:"Audio",bluetooth:"Bluetooth",desktop:"Display connectors",sway:"Sway",services:"Services"};
const fieldNames = {cpu:"CPU",io:"I/O",mtu:"MTU",pci_address:"PCI address",vendor_id:"Vendor ID",device_id:"Device ID",rx_bytes:"Received (total)",tx_bytes:"Sent (total)",busy_percent:"GPU busy",capacity_percent:"Capacity",temperature_millicelsius:"Temperature",memory_available_kib:"Available RAM",memory_total_kib:"Total RAM",swap_free_kib:"Free swap",swap_total_kib:"Total swap",MainPID:"PID",MemoryCurrent:"Memory",TasksCurrent:"Tasks",NRestarts:"Restarts",UnitFileState:"Startup",ActiveState:"State",SubState:"Service state",LoadState:"Load state"};
function diagLabel(key) { return fieldNames[key] || key.replace(/([a-z])([A-Z])/g,"$1 $2").replaceAll("_"," ").replace(/^./,c=>c.toUpperCase()); }
function diagBytes(n) {
  if (!Number.isFinite(n) || n < 0) return "Unavailable";
  const units=["B","KiB","MiB","GiB","TiB"];
  let i=0; while(n>=1024 && i<units.length-1){n/=1024;i++;}
  return n.toFixed(i===0?0:2)+" "+units[i];
}
function diagDuration(n) {
  if (!Number.isFinite(n) || n<0) return "Unavailable";
  n=Math.floor(n);
  return [Math.floor(n/86400)?Math.floor(n/86400)+"d":"",Math.floor(n%86400/3600)+"h",Math.floor(n%3600/60)+"m"].filter(Boolean).join(" ");
}
function diagValue(key,value) {
  if(value===null || value===undefined || value==="") return "Unavailable";
  if(typeof value==="boolean") return value?"Yes":"No";
  if(key==="online" && (value===0||value===1)) return value?"Online":"Offline";
  if(key==="temperature_millicelsius" && Number.isFinite(value)) return (value/1000).toFixed(1)+" °C";
  if(key.endsWith("_kib") && Number.isFinite(value)) return diagBytes(value*1024);
  if((key.endsWith("_bytes") || key==="MemoryCurrent") && value!=="" && Number.isFinite(Number(value))) return diagBytes(Number(value));
  if(key.endsWith("_percent") && Number.isFinite(value)) return value+"%";
  if(key==="uptime_seconds") return diagDuration(value);
  if(key==="load_average" && Array.isArray(value)) return value.join(" / ");
  if(key==="current_mode" && value && typeof value==="object" && Number.isFinite(value.width) && Number.isFinite(value.height)) return value.width+" × "+value.height+(Number.isFinite(value.refresh)?" · "+(value.refresh/1000).toFixed(2)+" Hz":"");
  return String(value);
}
function diagCard(grid,title,tag) {
  const card=add(grid,"article","");card.className="diag-card";
  if (title === "Memory" || title === "Swap") card.dataset.kind = "metric";
  const header=add(card,"div","");header.className="diag-card-heading";
  add(header,"h3",title);
  if(tag) add(header,"span",tag).className="diag-tag";
  return card;
}
function diagFields(card,record,exclude=[]) {
  const list=add(card,"dl","");list.className="diag-fields";
  function field(key,value,label,depth) {
    if(value && typeof value==="object" && !Array.isArray(value) && key!=="current_mode" && depth<5) {
      for(const [k,v] of Object.entries(value)) field(k,v,label+" / "+diagLabel(k),depth+1);
      return;
    }
    const row=add(list,"div","");add(row,"dt",label);
    const display=Array.isArray(value)?(value.length?value.map(x=>typeof x==="object"?JSON.stringify(x):String(x)).join(", "):"None"):diagValue(key,value);
    const fieldValue = add(row,"dd",display);
    if (key === "temperature_millicelsius" && Number.isFinite(value)) {
      const badge = add(fieldValue,"span",display);
      // A semantic, non-interactive indicator: no polling or threshold API.
      fieldValue.replaceChildren(badge);
      badge.className = "temperature-pill";
      badge.dataset.level = value > 70000 ? "warm" : "normal";
    }
  }
  for(const [key,value] of Object.entries(record||{})) {
    if(["source","items","truncated","available","reason",...exclude].includes(key)) continue;
    field(key,value,diagLabel(key),0);
  }
  if(!list.children.length) list.remove();
}
function diagMeter(card,label,used,total,format=diagBytes) {
  if(!Number.isFinite(used)||!Number.isFinite(total)||total<=0||used<0||used>total) return;
  const top=add(card,"div","");top.className="diag-meter-label";
  add(top,"span",label);add(top,"strong",Math.round(used/total*100)+"%");
  const meter=add(card,"progress","");meter.max=total;meter.value=used;meter.setAttribute("aria-label",label);
  add(card,"p",format(used)+" / "+format(total)).className="diag-caption";
}
function diagInventory(grid,title,inventory,identify,decorate) {
  if(!inventory || inventory.available===false) {
    const card=diagCard(grid,title);add(card,"p",inventory?.reason||"Unavailable").className="diag-caption";return;
  }
  const items=Array.isArray(inventory.items)?inventory.items:[];
  const group=add(grid,"section","");group.className="diag-group";
  const heading=add(group,"h3",title+" · "+items.length+(inventory.truncated?"+":""));
  heading.className="diag-group-title";
  const inner=add(group,"div","");inner.className="diagnostic-grid";
  if(!items.length){add(inner,"p","None detected").className="diag-caption";return;}
  for(const item of items) {
    const [name,tag,exclude]=identify(item);
    const card=diagCard(inner,name,tag);
    if(decorate) decorate(card,item);
    diagFields(card,item,exclude);
  }
}
function renderDiagnostics(section,v) {
  const grid=byId("diagnostics-summary");grid.replaceChildren();
  if(!v||v.available===false){add(diagCard(grid,diagnosticNames[section]),"p",v?.reason||"Unavailable");return;}
  const identity=(key,tag)=>item=>[String(item[key]??"Unknown"),item[tag]===undefined||item[tag]===null?"":diagValue(tag,item[tag]),[key,tag]];
  const inventory=(title,data,key,tag,decorate)=>diagInventory(grid,title,data,identity(key,tag),decorate);
  const simple=(title,data)=>{const card=diagCard(grid,title);if(data&&typeof data==="object")diagFields(card,data);else add(card,"p",data??"Unavailable");return card;};
  if(section==="resources"){
    const cpu=diagCard(grid,"Processor");add(cpu,"strong",v.cpu_model??"Unavailable").className="diag-value";
    diagFields(cpu,{logical_cpus:v.logical_cpus,load_average:v.load_average,architecture:v.architecture});
    const memory=diagCard(grid,"Memory");add(memory,"strong",diagValue("memory_total_kib",v.memory_total_kib)).className="diag-value";
    if(Number.isFinite(v.memory_total_kib)&&Number.isFinite(v.memory_available_kib)) diagMeter(memory,"Used",(v.memory_total_kib-v.memory_available_kib)*1024,v.memory_total_kib*1024);
    diagFields(memory,{memory_available_kib:v.memory_available_kib});
    const swap=diagCard(grid,"Swap");add(swap,"strong",diagValue("swap_total_kib",v.swap_total_kib)).className="diag-value";
    if(Number.isFinite(v.swap_total_kib)&&Number.isFinite(v.swap_free_kib)) diagMeter(swap,"Used",(v.swap_total_kib-v.swap_free_kib)*1024,v.swap_total_kib*1024);
    diagFields(swap,{swap_free_kib:v.swap_free_kib});
    simple("System",{platform:v.platform,uptime_seconds:v.uptime_seconds});
    if(v.pressure){
      const card=diagCard(grid,"Resource pressure","10s average");card.classList.add("diag-wide");
      for(const [key,raw] of Object.entries(v.pressure)){
        const match=typeof raw==="string"?raw.match(/(?:^|\n)some\s+avg10=([\d.]+)/):null;
        const full=typeof raw==="string"?raw.match(/(?:^|\n)full\s+avg10=([\d.]+)/):null;
        const row=add(card,"div","");row.className="pressure-row";
        add(row,"span",diagLabel(key));add(row,"strong",match?match[1]+"% stalled":"Unavailable");
        if(full)add(row,"small","Full: "+full[1]+"%");
      }
      add(card,"p","Linux PSI: time stalled, not utilization. Full averages in Raw JSON.").className="diag-caption";
    }
    if(v.workspace_filesystem) simple("Workspace filesystem",v.workspace_filesystem);
    inventory("Thermal sensors",v.thermal,"type","id");
    inventory("Power supplies",v.power,"name","type",(c,x)=>{if(Number.isFinite(x.capacity_percent))diagMeter(c,"Charge",x.capacity_percent,100,n=>n+"%");});
  }else if(section==="gpu"){
    inventory("Graphics devices",v,"pci_address","runtime_status",(c,x)=>{if(Number.isFinite(x.busy_percent))diagMeter(c,"GPU busy",x.busy_percent,100,n=>n+"%");diagMeter(c,"VRAM",x.vram_used_bytes,x.vram_total_bytes);});
  }else if(section==="storage"){
    if(v.workspace_filesystem) {
      const card=simple("Workspace filesystem",v.workspace_filesystem);
      const {total_bytes,available_bytes}=v.workspace_filesystem;
      if(Number.isFinite(total_bytes)&&Number.isFinite(available_bytes)) diagMeter(card,"Used",total_bytes-available_bytes,total_bytes);
    }
    inventory("Block devices",v.devices,"name","model");
  }else if(section==="network"){
    inventory("Network interfaces",v,"interface","state");
  }else if(section==="audio"){
    inventory("Sound cards",v,"card","id");
    if(v.session?.available===false) simple("Audio session",v.session.reason||"Unavailable");
    else {
      inventory("Output devices",v.session?.sinks,"description","state");
      inventory("Input devices",v.session?.sources,"description","state");
    }
  }else if(section==="bluetooth"){
    inventory("Adapters",v,"adapter","driver");
    const connected=diagCard(grid,"Connected devices");
    if(v.session?.available===true){
      const names=v.session.connected_names||[];
      if(!names.length)add(connected,"p","No connected devices");
      else for(const name of names)add(connected,"p",name).className="diag-device";
    }else add(connected,"p",v.session?.reason||"Unavailable");
  }else if(section==="desktop"){
    inventory("Display connectors",v,"connector","status");
  }else if(section==="sway"){
    inventory("Outputs",v.outputs,"name","active");
    inventory("Workspaces",v.workspaces,"name","focused");
  }else if(section==="services"){
    simple("Veyl gateway",v.veyl);
    inventory("Failed user units",v.user_failed,"unit","sub");
    inventory("Failed system units",v.system_failed,"unit","sub");
  }
  if(!grid.children.length)add(diagCard(grid,diagnosticNames[section]||section),"p","No data available");
}
async function loadDiagnostics() {
  if (remote || activeTab !== "diagnostics" || byId("dashboard").hidden || document.hidden) return;
  const section = byId("diagnostics-section").value;
  const generation = ++diagnosticsRequest;
  diagnosticsBusy = true;
  byId("diagnostics-state").textContent = "Updating…";
  try {
    const data = await request("diagnostics?section=" + encodeURIComponent(section));
    if (generation !== diagnosticsRequest || activeTab !== "diagnostics" || byId("dashboard").hidden) return;
    byId("diagnostics-output").textContent = JSON.stringify(data, null, 2);
    renderDiagnostics(section, data.sections?.[section]);
    byId("diagnostics-state").textContent = "Updated " + new Date().toLocaleTimeString();
    diagnosticsSample = performance.now();
  } catch (error) {
    if (generation === diagnosticsRequest && activeTab === "diagnostics") byId("diagnostics-state").textContent = error.message;
  } finally {
    if (generation === diagnosticsRequest) diagnosticsBusy = false;
  }
}
byId("diagnostics-form").addEventListener("submit", event => event.preventDefault());
byId("diagnostics-section").addEventListener("change", () => {
  byId("diagnostics-summary").replaceChildren();
  byId("diagnostics-output").textContent = "Loading…";
  loadDiagnostics();
});
byId("trace-toggle").addEventListener("click", async () => {
  const enable = !traceEnabled;
  if (enable && !window.confirm("Capture command arguments and responses for 10 minutes in this local session? They may contain secrets. No trace is written to disk.")) return;
  traceRequest++;
  if (!enable) {
    traceEnabled = false;
    clearTimeout(traceExpiryTimer);
    clearTracePreviews();
  }
  try {
    const state = await request("trace", {enabled: enable, confirm:true});
    traceEnabled = state.enabled;
    renderTraceControl();
    if (activeTab === "jobs") await loadJobs(currentJobCursor, true);
    else await loadActivity();
    scheduleLive(0);
  } catch(error) { notice.textContent=error.message; }
});
const themeModes = ["system", "dark", "light"];
let theme = "dark";
try { const saved = localStorage.getItem("veyl-theme"); if (themeModes.includes(saved)) theme = saved; } catch {}
function applyTheme() {
  document.documentElement.dataset.theme = theme;
  const dark=theme==="dark" || (theme==="system" && matchMedia("(prefers-color-scheme: dark)").matches);
  byId("theme-glyph").setAttribute("d",dark?"M12 4V2 M12 22v-2 M4 12H2 M22 12h-2 M6.3 6.3 4.9 4.9 M19.1 19.1l-1.4-1.4 M6.3 17.7l-1.4 1.4 M19.1 4.9l-1.4 1.4 M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0":"M20 15a9 9 0 0 1-11-11 9 9 0 1 0 11 11z");
  const label="Switch to "+(dark?"light":"dark")+" theme";
  byId("theme").title=label;
  byId("theme").setAttribute("aria-label",label);
}
applyTheme();
matchMedia("(prefers-color-scheme: dark)").addEventListener("change",()=>{if(theme==="system")applyTheme();});
byId("theme").addEventListener("click", () => {
  const dark = theme === "dark" || (theme === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  theme = dark ? "light" : "dark";
  try { localStorage.setItem("veyl-theme", theme); } catch {}
  applyTheme();
});
function showDetails(value) {
  byId("detail-json").textContent = JSON.stringify(value, null, 2);
  if (!byId("detail-dialog").open) byId("detail-dialog").showModal();
}
byId("detail-close").addEventListener("click", () => byId("detail-dialog").close());
byId("detail-dialog").addEventListener("close", () => {
  if (!byId("detail-dialog").open) byId("detail-json").replaceChildren();
});
document.addEventListener("keydown", event => {
  if (event.key !== "/" || event.ctrlKey || event.altKey || event.metaKey || byId("dashboard").hidden || byId("detail-dialog").open || ["INPUT","TEXTAREA","SELECT"].includes(event.target.tagName)) return;
  const field = activeTab === "audit" ? "audit-filter" : activeTab === "jobs" ? "job-filter" : activeTab === "clients" && byId("client-grants-card").open ? "grant-search" : null;
  if (field) { event.preventDefault(); byId(field).focus(); }
});
function selectTab(id, focus = false) {
  const available = tabs.filter(tab => !tab.hidden);
  if (!available.some(tab => tab.hash === "#" + id)) id = "health";
  const changed = activeTab !== id;
  activeTab = id;
  if(changed&&id!=="goals")closeBrowserEvents();
  if (changed) { diagnosticsRequest++; diagnosticsBusy = false; }
  for (const tab of tabs) {
    const key = tab.hash.slice(1);
    const selected = key === id;
    const page = byId(key).closest("section");
    tab.id = tab.id || "tab-" + key;
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-selected", String(selected));
    tab.tabIndex = selected ? 0 : -1;
    page.id = page.id || "page-" + key;
    tab.setAttribute("aria-controls", page.id);
    page.setAttribute("role", "tabpanel");
    page.setAttribute("aria-labelledby", tab.id);
    page.classList.toggle("inactive-tab", !selected);
    if (selected && focus) tab.focus();
    if (selected && changed && matchMedia("(max-width:650px)").matches) {
      tab.scrollIntoView({block:"nearest", inline:"nearest"});
    }
  }
  if (id === "servers" && !remote && !extensionInventoryLoaded) loadExtensionInventory().catch(extensionError);
  if (id === "diagnostics") loadDiagnostics();
  if (id === "goals" && changed) loadGoals().catch(goalError);
  if (id === "clients" && changed) loadOAuthClients().catch(error => byId("client-message").textContent = error.message);
  if (id === "oauth" && changed) loadOAuth().catch(error => byId("oauth-message").textContent = error.message);
  if (changed) scheduleLive(0);
}
for (const tab of tabs) {
  tab.addEventListener("click", event => {
    event.preventDefault();
    history.replaceState(null, "", "/dashboard" + tab.hash);
    selectTab(tab.hash.slice(1));
  });
  tab.addEventListener("keydown", event => {
    const visible = tabs.filter(item => !item.hidden);
    const index = visible.indexOf(tab);
    const next = { ArrowRight: (index + 1) % visible.length, ArrowDown: (index + 1) % visible.length, ArrowLeft: (index + visible.length - 1) % visible.length, ArrowUp: (index + visible.length - 1) % visible.length, Home: 0, End: visible.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    history.replaceState(null, "", "/dashboard" + visible[next].hash);
    selectTab(visible[next].hash.slice(1), true);
  });
}

async function request(path, body) {
  if (remote && body !== undefined && (["servers","skills","clients/grants","extensions"].includes(path) || path.startsWith("marketplace/"))) {
    throw new Error("Extension and permission changes require the paired local dashboard.");
  }
  const response = await fetch(api + path, body === undefined ? {
    headers: csrf ? { "X-CSRF-Token": csrf } : {}
  } : {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-CSRF-Token": csrf || "" },
    body: JSON.stringify(body)
  });
  if (!response.ok) {
    if (response.status === 401 && path !== "pair") showPair();
    const message = response.headers.get("content-type")?.includes("application/json")
      ? (await response.json()).error : await response.text();
    throw Object.assign(new Error(message), { status: response.status });
  }
  return response.json();
}

function showPair() {
  closeBrowserEvents();
  browserEventResume=null;
  oauthGeneration++;
  goalGeneration++;
  clearProjectOverview();
  goalSelection = undefined;
  renderedGoalRevision = undefined;
  oauthClients = [];
  oauthClientsLoaded = 0;
  clientRowsKey = undefined;
  grantsKey = undefined;
  byId("oauth-handle").value = "";
  byId("oauth-review").replaceChildren();
  byId("oauth-registrations").replaceChildren();
  byId("oauth-message").textContent = "";
  byId("oauth-nav").hidden = true;
  diagnosticsRequest++;
  diagnosticsBusy = false;
  byId("diagnostics-summary").replaceChildren();
  byId("diagnostics-output").textContent="Loading diagnostics…";
  if (byId("detail-dialog").open) byId("detail-dialog").close();
  activityRequest++;
  jobRequest++;
  logRequest++;
  openJobLog = undefined;
  traceRequest++;
  byId("job-rows").replaceChildren();
  byId("logs").hidden = true;
  byId("audit-ledger").open = false;
  byId("audit-rows").replaceChildren();
  liveInitialized = false;
  clearTimeout(liveTimer);
  liveTimer = undefined;
  liveGeneration++;
  refreshGeneration++;
  activityRenderKey = jobRenderKey = protectedRenderKey = undefined;
  jobsActive = activityActive = false;
  liveFailures = 0;
  clearTimeout(traceExpiryTimer);
  traceEnabled = false;
  renderTraceControl();
  clearTracePreviews();
  resetExtensionSession();
  csrf = undefined;
  if (remote) sessionStorage.removeItem(proofKey);
  byId("dashboard").hidden = true;
  byId("controls").hidden = true;
  byId("pair").hidden = false;
  byId("output").textContent = "";
}

function add(parent, tag, value) {
  const element = document.createElement(tag);
  element.textContent = value;
  parent.append(element);
  return element;
}

function table(id, rows) {
  const body = byId(id);
  body.replaceChildren();
  for (const row of rows) {
    const tr = add(body, "tr", "");
    for (const value of row) add(tr, "td", value);
  }
}

function filterRows(id, value) {
  const query = value.trim().toLowerCase();
  for (const row of byId(id).children) row.hidden = !(row.dataset.search || row.textContent).toLowerCase().includes(query);
}
byId("job-filter").addEventListener("input", event => filterRows("job-rows", event.target.value));
byId("audit-filter").addEventListener("input", event => filterRows("audit-rows", event.target.value));

function button(parent, label, action) {
  const element = add(parent, "button", label);
  element.type = "button";
  element.addEventListener("click", () => action().catch(error => notice.textContent = error.message));
  return element;
}

// Catalog entries are metadata, never executable installation instructions.
let catalog = [];
let catalogLoaded = false;
let catalogPage = 0;
const catalogPageSize = 20;
let registeredIds = new Set();
const probedTools = new Map();
const providerHealth = new Map();
let lastStatus = null;
let marketplaceState = { recipes: [], installedById: new Map(), operations: [] };
let marketplacePollDue = false;
const catalogFields = {
  "catalog-category": entry => [entry.category],
  "catalog-type": entry => [entry.type],
  "catalog-maintainer": entry => [entry.maintainer],
  "catalog-platform": entry => entry.platforms || [],
};
function openTab(id) {
  history.replaceState(null, "", "/dashboard#" + id);
  selectTab(id, true);
}
for (const shortcut of document.querySelectorAll("[data-overview-tab]")) {
  shortcut.addEventListener("click", () => openTab(shortcut.dataset.overviewTab));
}
// Bundled decorative category icons; never load third-party image URLs.
function catalogIcon(entry) {
  const ns = "http://www.w3.org/2000/svg";
  const key = [entry.category, entry.name, entry.id].join(" ").toLowerCase();
  const shape = entry.type === "skill" ? "M4 4h7a3 3 0 0 1 3 3v13a4 4 0 0 0-4-2H4z M14 7a3 3 0 0 1 3-3h3v14h-2a4 4 0 0 0-4 2" :
    /reverse|debug/.test(key) ? "M4 7h16 M7 4v6 M17 4v6 M6 14l3 3-3 3 M18 14l-3 3 3 3 M10 17h4" :
    /browser|web|playwright/.test(key) ? "M3 5h18v14H3z M3 9h18 M6 7h1 M9 7h1 M12 7h1" :
    /filesystem|file|storage/.test(key) ? "M3 7h7l2 2h9v11H3z M3 7V5h7l2 2h7" :
    /database|memory|vector/.test(key) ? "M4 6c0-4 16-4 16 0s-16 4-16 0v12c0 4 16 4 16 0V6 M4 12c0 4 16 4 16 0" :
    /git|github|version control/.test(key) ? "M7 3a2 2 0 1 0 0 4 2 2 0 0 0 0-4 M7 7v10 M7 17a2 2 0 1 0 0 4 2 2 0 0 0 0-4 M17 3a2 2 0 1 0 0 4 2 2 0 0 0 0-4 M17 7v3c0 4-3 5-10 5" :
    /search|research/.test(key) ? "M15 10a5 5 0 1 1-10 0 5 5 0 0 1 10 0 M14 14l6 6" :
    /terminal|code|developer|programming/.test(key) ? "M3 5h18v14H3z M7 9l3 3-3 3 M13 15h4" :
    "M9 3v5 M15 3v5 M7 8h10v3a5 5 0 0 1-10 0z M12 16v5";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");
  svg.setAttribute("class", "catalog-icon");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", shape);
  svg.append(path);
  return svg;
}
function renderCatalog() {
  const query = byId("catalog-query").value.trim().toLowerCase();
  const status = byId("catalog-status").value;
  const matches = catalog.filter(entry => {
    if (query && ![entry.name, entry.id, entry.description, entry.maintainer, entry.category].join(" ").toLowerCase().includes(query)) return false;
    for (const [id, values] of Object.entries(catalogFields)) {
      const value = byId(id).value;
      if (value && !values(entry).includes(value)) return false;
    }
    return !status || (status === "registered") === registeredIds.has(entry.id);
  });
  const pages = Math.max(1, Math.ceil(matches.length / catalogPageSize));
  catalogPage = Math.min(catalogPage, pages - 1);
  const grid = byId("catalog-cards");
  grid.replaceChildren();
  byId("catalog-count").textContent = matches.length + " matching resources · " + catalog.length + " in bundled snapshot · metadata only";
  for (const entry of matches.slice(catalogPage * catalogPageSize, (catalogPage + 1) * catalogPageSize)) {
    const card = add(grid, "article", "");
    card.className = "catalog-card";
    card.dataset.entry = entry.id;
    const top = add(card, "div", "");
    top.className = "catalog-heading";
    const mark = add(top, "div", "");
    mark.className = "catalog-mark";
    mark.append(catalogIcon(entry));
    const heading = add(top, "div", "");
    heading.className = "catalog-title";
    add(heading, "span", entry.type).className = "catalog-kind";
    add(heading, "h3", entry.name);
    add(card, "span", registeredIds.has(entry.id) ? "Matching registered ID — verify identity" : "Not registered").className = "catalog-meta";
    add(card, "p", entry.description || "");
    if (entry.integration_review) {
      const review = add(card,"p",entry.integration_review);
      review.className = "catalog-review";
    }
    if (entry.installation?.mechanism === "manual") {
      const badge = add(card,"span","Manual setup · review required");
      badge.className = "status-pill";
      badge.dataset.status = "interrupted";
    }
    add(card, "p", [entry.category,entry.maintainer,entry.version].filter(Boolean).join(" · ")).className = "catalog-meta";
    const footer = add(card, "div", "");
    footer.className = "row catalog-footer";
    add(footer, "span", "Source checked " + (entry.verified_at || "Unknown")).className = "catalog-meta";
    const actions = add(footer, "div", "");
    actions.className = "catalog-actions";
    button(actions, "Details", async () => showDetails(entry));
    if (entry.type === "mcp") button(actions, "Configure", async () => {
      const form = byId("server-add");
      form.reset();
      const id = entry.recipe_id || entry.id.replace(/[^a-z0-9_-]/g,"").slice(0,24);
      form.elements.namedItem("id").value = id;
      byId("server-transport").value = "add-stdio";
      byId("server-transport").dispatchEvent(new Event("change"));
      byId("catalog-selection").textContent = entry.name + " · " + (entry.installation?.source || entry.source) + ". Enter a reviewed compatible executable/endpoint. " + (entry.id === "rea" ? "REA launcher: rea mcp. Existing Veyl stdio isolation does not mount Node package trees; compatibility must be verified." : "No installation or registration has occurred.");
      if (entry.id === "rea") form.elements.namedItem("argv").value = '["mcp"]';
      openTab("custom");
    });
    else if (entry.type === "skill") button(actions, "Import local skill", async () => openTab("skills"));
    const installId = entry.recipe_id || entry.id;
    const shortId = installId.replace(/[^a-z0-9_-]/g,"").slice(0,24);
    const receipt = marketplaceState.installedById.get(installId) || marketplaceState.installedById.get(shortId);
    if (receipt) {
      button(actions, "Update", () => runMarketplaceInstall({ id: installId, update: true }));
      button(actions, "Uninstall", () => runMarketplaceUninstall(receipt.id));
    } else if (entry.type === "mcp" || entry.type === "skill") {
      if (entry.installation?.mechanism === "manual") {
        const control = add(actions,"button","Install");
        control.type = "button";
        control.disabled = true;
        control.title = "Review dependencies, integrity and runtime isolation; use Configure for a reviewed endpoint or bundle.";
      } else {
        button(actions, "Install", () => runMarketplaceInstall({ id: installId }));
      }
    }
  }
  if (!matches.length) add(grid,"p","No matching resources.");
  byId("catalog-page").textContent = (catalogPage + 1) + " / " + pages;
  byId("catalog-prev").disabled = catalogPage === 0;
  byId("catalog-next").disabled = catalogPage + 1 >= pages;
}

async function runMarketplaceInstall(payload) {
  const action = payload.update ? "update" : "install";
  if (!window.confirm("Confirm marketplace " + action + " for " + payload.id + "?")) return;
  const result = await request("marketplace/install", { ...payload, confirm: true });
  marketplacePollDue = true;
  scheduleLive(0);
  notice.textContent = "Started " + action + " (" + result.op_id + ")";
  await loadMarketplaceState();
}

async function runMarketplaceUninstall(id) {
  if (!window.confirm("Uninstall " + id + " and remove its bundle and client grants?")) return;
  await request("marketplace/uninstall", { id, confirm: true });
  notice.textContent = "Uninstalled " + id;
  await refresh();
}

async function configureVerifiedProvider(id, current) {
  if (id === "rea") {
    const families = window.prompt(
      "REA tool families (comma-separated, e.g. artifact or direct,enhanced,artifact):",
      current?.tool_families || "artifact"
    );
    if (families === null) return;
    await request("marketplace/configure", { id, tool_families: families.trim(), confirm: true });
  } else {
    const toggle = !(current?.enabled ?? true);
    if (!window.confirm((toggle ? "Enable " : "Disable ") + id + "?")) return;
    await request("marketplace/configure", { id, enabled: toggle, confirm: true });
  }
  await refresh();
}

function renderMarketplaceState() {
  const opsEl = byId("marketplace-operations");
  if (opsEl) {
    opsEl.replaceChildren();
    const visible = marketplaceState.operations.filter(op => !op.done || Date.now() / 1000 - (op.updated_at || 0) < 30);
    opsEl.hidden = visible.length === 0;
    marketplacePollDue = marketplaceState.operations.some(op => !op.done);
    for (const op of visible) {
      const row = add(opsEl, "div", "");
      row.className = "op-row";
      add(row, "strong", op.id + " (" + op.kind + ")");
      const phase = add(row, "span", op.phase);
      phase.className = "status-pill";
      phase.dataset.status = op.phase;
      if (!op.done && Number.isFinite(op.percent)) {
        const bar = document.createElement("progress");
        bar.max = 100;
        bar.value = op.percent;
        row.append(bar);
      }
      add(row, "span", op.message || "");
      if (!op.done) {
        button(row, "Cancel", async () => {
          if (!window.confirm("Cancel active operation " + op.op_id + "?")) return;
          await request("marketplace/cancel", { op_id: op.op_id, confirm: true });
          await loadMarketplaceState();
        });
      }
    }
  }
  const grid = byId("verified-providers");
  if (!grid) return;
  grid.replaceChildren();
  for (const recipe of marketplaceState.recipes) {
    const card = add(grid, "article", "");
    card.className = "catalog-card";
    card.dataset.recipe = recipe.id;
    const top = add(card, "div", "");
    top.className = "catalog-heading";
    const mark = add(top, "div", "");
    mark.className = "catalog-mark";
    mark.append(catalogIcon(recipe));
    const heading = add(top, "div", "");
    heading.className = "catalog-title";
    add(heading, "span", "Verified " + recipe.type).className = "verified-badge";
    add(heading, "h3", recipe.name || recipe.id);
    const receipt = marketplaceState.installedById.get(recipe.id);
    add(card, "span", receipt ? "Installed v" + receipt.version + (receipt.enabled ? " · Active" : " · Disabled") : "Not installed · v" + recipe.version).className = "catalog-meta";
    if (recipe.summary) add(card, "p", recipe.summary);
    const footer = add(card, "div", "");
    footer.className = "catalog-actions";
    button(footer, "Details", async () => showDetails({ ...recipe, installed: receipt || null }));
    if (receipt) {
      button(footer, "Update", () => runMarketplaceInstall({ id: recipe.id, update: true }));
      button(footer, "Configure", () => configureVerifiedProvider(recipe.id, receipt));
      button(footer, "Uninstall", () => runMarketplaceUninstall(recipe.id));
    } else {
      button(footer, "Install", () => runMarketplaceInstall({ id: recipe.id }));
    }
  }
}

async function loadMarketplaceState() {
  const wasPolling = marketplacePollDue;
  const data = await request("marketplace/state");
  const byIdMap = new Map();
  if (Array.isArray(data.installed)) {
    for (const item of data.installed) byIdMap.set(item.id, item);
  }
  marketplaceState = {
    recipes: Array.isArray(data.recipes) ? data.recipes : [],
    installedById: byIdMap,
    operations: Array.isArray(data.operations) ? data.operations : [],
  };
  renderMarketplaceState();
  if (wasPolling && !marketplacePollDue) {
    await refresh();
    return;
  }
  if (catalogLoaded) renderCatalog();
}
async function loadCatalog(force = false) {
  if (catalogLoaded && !force) return;
  const data = await request("marketplace");
  if (data.version !== 1 || !Array.isArray(data.entries)) throw new Error("Invalid marketplace snapshot");
  catalog = data.entries;
  catalogLoaded = true;
  for (const [id, values] of Object.entries(catalogFields)) {
    const select = byId(id), previous = select.value;
    select.replaceChildren();
    add(select,"option","Any " + id.slice(8)).value = "";
    for (const value of [...new Set(catalog.flatMap(values).filter(Boolean))].sort()) add(select,"option",value).value = value;
    if ([...select.options].some(option => option.value === previous)) select.value = previous;
  }
  renderCatalog();
}
for (const id of ["catalog-query","catalog-status",...Object.keys(catalogFields)]) {
  byId(id).addEventListener(id === "catalog-query" ? "input" : "change", () => { catalogPage = 0; renderCatalog(); });
}
byId("catalog-prev").addEventListener("click", () => { catalogPage--; renderCatalog(); });
byId("catalog-next").addEventListener("click", () => { catalogPage++; renderCatalog(); });
byId("catalog-refresh").addEventListener("click", () => loadCatalog(true).catch(error => notice.textContent = error.message));
byId("open-custom").addEventListener("click", () => openTab("custom"));
byId("open-marketplace").addEventListener("click", () => openTab("marketplace"));
byId("custom-skills").addEventListener("click", () => {
  if (byId("skills-nav").hidden) notice.textContent = "Skills store is not configured.";
  else openTab("skills");
});
function updateProbedTools() {
  const list = byId("server-tool-options");
  list.replaceChildren();
  for (const name of probedTools.get(byId("server-grant-server").value) || []) add(list,"option",name).value = name;
}
byId("server-grant-server").addEventListener("change", updateProbedTools);

function summary(id, entries) {
  const list = byId(id);
  // Update existing cells in place. Stable metrics retain their nodes,
  // even while CPU, RSS or active calls change.
  const existing = Array.from(list.children);
  const reusable = existing.length === entries.length && entries.every(([label], i) =>
    existing[i].firstElementChild?.tagName === "DT" &&
    existing[i].firstElementChild.textContent === String(label) &&
    existing[i].lastElementChild?.tagName === "DD");
  if (!reusable) list.replaceChildren();
  entries.forEach(([label,value], i) => {
    const box = reusable ? existing[i] : add(list, "div", "");
    if (!reusable) { add(box, "dt", label); add(box, "dd", value); }
    else {
      const cell = box.lastElementChild;
      const display = String(value ?? "");
      if (cell.textContent !== display) cell.textContent = display;
    }
    if (id === "metrics" && label === "Audit" && value === "available") box.dataset.tone = "success";
    else if (box.dataset.tone) delete box.dataset.tone;
  });
}

async function loadIntegrations() {
  summary("integrations-summary", [["Integrations", "Checking…"]]);
  try {
    const { service, tailscale } = await request("integrations");
    summary("integrations-summary", [
      ["Systemd unit", service.Unit || "Unavailable"],
      ["Systemd", service.ActiveState || service.LoadState || "Unavailable"],
      ["Tailscale", tailscale.state || "Unconfigured"],
      ["MCP HTTPS", tailscale.mcp || "Unavailable"],
      ["Public route", tailscale.public === true ? "Enabled" : "Not active"],
      ["Dashboard", tailscale.dashboard || "Unavailable"],
    ]);
  } catch (error) {
    summary("integrations-summary", [["Integrations", "Unavailable"]]);
    throw error;
  }
}

function renderStatus(state) {
  byId("oauth-nav").hidden = remote || state.oauth_preview !== true;
  summary("metrics", [
    ["MCP listener", state.listener], ["MCP sessions", state.sessions], ["TCP connections", state.connections], ["Active MCP calls", state.active_calls],
    ["Memory", state.rss_kib == null ? "Unavailable" : (state.rss_kib / 1024).toFixed(1) + " MiB"],
    ["CPU", state.cpu_percent == null ? "Waiting for sample" : state.cpu_percent.toFixed(2) + "%"],
    ["Audit", state.audit || "Unconfigured"]
  ]);
  const config = state.configuration;
  const paths = state.protected_paths;
  summary("configuration-summary", [
    ["Version", state.version],
    ["Authorization", config.authorization],
    ["Native YOLO", config.native_yolo ? "Enabled · host-user access includes Veyl state" : "Inactive"],
    ["Privileged host jobs", config.host_approval_helper || "Unavailable"],
    ["Job profiles", config.configured_job_profiles ? "Configured" : "Unconfigured"],
    ["Skills store", config.configured_skills_store ? "Configured" : "Unconfigured"],
  ]);
  summary("protected-summary", [
    ["YOLO state access", "Host-user permissions"],
    ["Skill store", paths.skills_directory || "Unconfigured"],
    ["Legacy mask rules", ((paths.default_masked || []).length + (paths.extra_masked || []).length) + " rules"],
    ["Legacy read-only rules", ((paths.default_readonly || []).length + (paths.extra_readonly || []).length) + " rules"],
  ]);
  const pathsKey = JSON.stringify(paths);
  if (protectedRenderKey !== pathsKey) {
    protectedRenderKey = pathsKey;
  const maskedBody = byId("protected-masked-rows");
  if (maskedBody && paths) {
    maskedBody.replaceChildren();
    const allMasked = [
      ...(paths.default_masked || []).map(p => ["~/" + p, "Masked (hidden)", "Default preset"]),
      ...(paths.extra_masked || []).map(p => [p, "Masked (hidden)", "Configured rule"])
    ];
    for (const [p, enf, scope] of allMasked) {
      const tr = add(maskedBody, "tr", "");
      add(tr, "td", p);
      add(tr, "td", enf);
      add(tr, "td", scope);
    }
  }
  const readonlyBody = byId("protected-readonly-rows");
  if (readonlyBody && paths) {
    readonlyBody.replaceChildren();
    const allReadonly = [
      ...(paths.default_readonly || []).map(p => ["~/" + p, "Read-Only", "Default preset"]),
      ...(paths.extra_readonly || []).map(p => [p, "Read-Only", "Configured rule"])
    ];
    for (const [p, enf, scope] of allReadonly) {
      const tr = add(readonlyBody, "tr", "");
      add(tr, "td", p);
      add(tr, "td", enf);
      add(tr, "td", scope);
    }
  }
  }
  renderClients(state);
  renderNativeGrants(state);
}

let oauthClients = [];
let oauthClientsLoaded = 0;
let clientRowsKey;
let grantsKey;

function actionButton(parent, label, action) {
  const button = add(parent, "button", label);
  button.type = "button";
  button.onclick = async () => {
    button.disabled = true;
    try { await action(); }
    catch (error) { byId("client-message").textContent = error.message; }
    finally { button.disabled = false; }
  };
  return button;
}

async function changeClient(action, client, mode, oauth = false) {
  const label = modeLabels[mode] || mode;
  const message = action === "revoke"
    ? "Disconnect " + client + "? Existing credentials will be revoked."
    : action === "remove"
      ? "Permanently remove the disabled static registration " + client + "? Audit history is retained."
    : action === "default"
      ? "Switch all enabled clients and new connections to " + label + "?"
      : "Change " + client + " to " + label + "?";
  const warning = mode === "yolo"
    ? "\n\nYOLO allows full Linux user access. Existing persistent clients stay paired."
    : "";
  if (!window.confirm(message + warning)) return;
  if (oauth) await request("oauth", {action, client_id:client, ...(mode && {mode}), confirm:true});
  else await request("clients/mode", {action, client, mode, confirm:true});
  byId("client-message").textContent = action === "revoke" ? "Client disconnected." : action === "remove" ? "Client removed." : "Client permissions updated.";
  const state = await request("status");
  lastStatus = state;
  clientRowsKey = undefined;
  renderStatus(state);
  if (oauth) await loadOAuthClients(true);
}

byId("ssh-projects-refresh").onclick = async (event) => {
  const button = event.currentTarget;
  const message = byId("ssh-projects-message");
  const list = byId("ssh-projects-list");
  button.disabled = true;
  list.replaceChildren();
  message.textContent = "";
  try {
    const {projects} = await request("ssh-projects");
    for (const project of projects) {
      const row = document.createElement("li");
      row.textContent = project.id + " · " + (project.inspect ? "Read and inspect" : "Read")
        + " · " + project.clients.join(", ")
        + (project.writers?.length ? " · Write: " + project.writers.join(", ") : "")
        + (project.job_clients?.length ? " · Jobs: " + project.job_clients.join(", ") : "")
        + (project.oauth_readers ? " · OAuth readers: " + project.oauth_readers : "")
        + (project.oauth_writers ? " · OAuth writers: " + project.oauth_writers : "")
        + (project.oauth_jobs ? " · OAuth job clients: " + project.oauth_jobs : "");
      list.append(row);
    }
    if (!projects.length) message.textContent = "No external projects configured.";
  } catch (error) {
    message.textContent = error.message;
  } finally {
    button.disabled = false;
  }
};

function renderClients(state) {
  byId("ssh-projects-card").hidden = remote;
  const visibleOAuth = !remote && state.oauth_preview;
  const all = state.clients.map(client => ({
    ...client, name:client.id, auth:"Bearer",
    status:client.disabled ? "Revoked" : client.expired ? "Expired" : client.connections ? "Connected" : "Idle",
  }));
  if (visibleOAuth) {
    for (const registration of oauthClients) {
      const count = registration.active_families ? (state.oauth_sessions?.[registration.client_id] || 0) : 0;
      all.push({id:registration.client_id, name:registration.client_name || registration.client_id,
        auth:"OAuth", mode:registration.mode, connections:count,
        status:count ? "Connected" : registration.active_families ? "Authorized" : "Awaiting consent",
        eligible:registration.eligible, nativeSupported:registration.nativeSupported,
        callback:registration.redirect_uris});
    }
  }
  byId("client-default").hidden = remote || !state.unified;
  if (document.activeElement !== byId("client-default-mode") && !byId("client-default-mode").dataset.dirty) {
    byId("client-default-mode").value = state.default_mode || "standard";
  }
  byId("client-empty").hidden = all.length !== 0;
  byId("client-grants-card").hidden = state.clients.length === 0;
  all.sort((a, b) => Number(!!a.disabled) - Number(!!b.disabled) || Number(b.auth === "OAuth") - Number(a.auth === "OAuth") || a.name.localeCompare(b.name));
  const key = JSON.stringify(all);
  if (clientRowsKey === key) return;
  const rows = byId("client-rows");
  if (rows.contains(document.activeElement) && clientRowsKey !== undefined) return;
  clientRowsKey = key;
  rows.replaceChildren();
  for (const client of all) {
    const row = add(rows, "tr", "");
    const addCell = (label, text) => {
      const cell = add(row, "td", text);
      cell.dataset.label = label;
      return cell;
    };
    const name = addCell("Client", client.name);
    if (client.auth === "OAuth") name.title = "Unverified OAuth display name · " + client.id;
    addCell("Auth", client.auth);
    addCell("Mode", modeLabels[client.mode] || client.mode);
    const status = addCell("Connection", client.status);
    status.className = client.status === "Connected" ? "client-connected" : "muted";
    addCell("Sessions", String(client.connections)).className = "client-sessions";
    const actions = addCell("Actions", "");
    const group = add(actions, "div", "");
    group.className = "client-actions";
    const oauth = client.auth === "OAuth";
    if (!remote && !client.disabled && !client.expired) {
      const target = client.mode === "yolo" ? "standard" : "yolo";
      if (!oauth || target === "standard" || client.eligible && client.nativeSupported) {
        actionButton(group, modeLabels[target], () => changeClient("mode", client.id, target, oauth));
      }
      actionButton(group, "Disconnect", () => changeClient("revoke", client.id, undefined, oauth));
    }
    if (!remote && !oauth && client.disabled) {
      actionButton(group, "Remove", () => changeClient("remove", client.id, undefined, false));
    }
    if (oauth) {
      actionButton(group, "Details", () => showDetails({id:client.id, display_name:client.name,
        authentication:"OAuth", mode:client.mode, sessions:client.connections, callbacks:client.callback}));
    } else if (!client.disabled) {
      actionButton(group, "Grants", () => {
        const panel = byId("client-grants-card");
        panel.open = true;
        byId("grant-client").value = client.id;
        renderNativeGrants(lastStatus);
        byId("grant-search").focus();
      });
    }
  }
}

async function loadOAuthClients(force = false) {
  if (remote || !lastStatus?.oauth_preview || !force && performance.now() - oauthClientsLoaded < 15000 && oauthClientsLoaded) return;
  const generation = oauthGeneration;
  const result = await request("oauth", {action:"list"});
  if (generation !== oauthGeneration || byId("dashboard").hidden) return;
  oauthClients = result.registrations.map(client => ({...client, eligible:result.eligible, nativeSupported:result.supports_yolo}));
  oauthClientsLoaded = performance.now();
  if (lastStatus) renderClients(lastStatus);
}

function grantGroup(tool, name) {
  if (tool.git) return "Git";
  if (tool.process || /^(job_|task_|exec_|list_jobs|start_job|cancel_job|run_command)/.test(name)) return "Jobs and processes";
  if (name.startsWith("goal_")) return "Goals";
  if (tool.extension || /^(skills_|mcp_|extensions_)/.test(name)) return "Skills and extensions";
  if (name.startsWith("rewind")) return "TimeShift";
  if (/^(system_|project_|network_|diagnostics_)/.test(name)) return "Context and diagnostics";
  return "Workspace";
}

function filterGrants() {
  const query = byId("grant-search").value.trim().toLowerCase();
  let shown = 0;
  for (const section of byId("native-grant-grid").querySelectorAll("details")) {
    let matches = 0;
    for (const label of section.querySelectorAll("label")) {
      label.hidden = query !== "" && !label.textContent.toLowerCase().includes(query);
      matches += Number(!label.hidden);
    }
    section.hidden = query !== "" && !matches;
    if (query && matches) section.open = true;
    shown += matches;
  }
  byId("grant-empty").hidden = shown !== 0;
}

function renderNativeGrants(state) {
  const select = byId("grant-client");
  const grid = byId("native-grant-grid");
  const clients = state.clients.filter(client => !client.disabled).map(client => client.id);
  if (clients.join("|") !== [...select.options].map(option => option.value).join("|")) {
    const previous = select.value;
    select.replaceChildren();
    for (const id of clients) add(select, "option", id).value = id;
    if (clients.includes(previous)) select.value = previous;
  }
  const client = state.clients.find(c => c.id === select.value);
  if (!client || !Array.isArray(state.all_tools)) {
    grid.replaceChildren();
    grantsKey = undefined;
    return;
  }
  const key = JSON.stringify([client.id, client.mode, client.grants, client.native_tool_preset,
    client.timeshift_retention_count, state.all_tools]);
  if (key === grantsKey) return;
  if (grid.dataset.dirty && grid.dataset.client === client.id && grantsKey !== undefined) {
    byId("client-message").textContent = "The saved grants changed. Switch clients or refresh before applying this draft.";
    byId("grant-native-save").disabled = true;
    return;
  }
  grantsKey = key;
  grid.dataset.client = client.id;
  delete grid.dataset.dirty;
  byId("grant-native-save").disabled = false;
  grid.replaceChildren();
  byId("timeshift-retention").value = client.timeshift_retention_count || 64;
  byId("timeshift-retention-save").disabled = remote;
  const granted = new Set(client.grants || []);
  const sections = new Map();
  for (const t of state.all_tools) {
    const name = typeof t === "string" ? t : t.name;
    const preset = typeof t === "object" && t.yolo_preset && client.mode === "yolo" && client.native_tool_preset;
    const group = grantGroup(t, name);
    if (!sections.has(group)) {
      const details = add(grid, "details", "");
      add(details, "summary", group);
      const fields = add(details, "div", "");
      fields.className = "grant-grid";
      sections.set(group, fields);
    }
    const label = add(sections.get(group), "label", "");
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.value = name;
    cb.checked = granted.has(name) || !!preset;
    // Preset access follows the native grant. Do not write it into the explicit list.
    cb.disabled = !!preset;
    cb.dataset.explicit = granted.has(name) ? "1" : "0";
    if (typeof t === "object") {
      cb.dataset.git = t.git ? "1" : "0";
      cb.dataset.ext = t.extension ? "1" : "0";
      cb.dataset.proc = t.process ? "1" : "0";
    }
    label.append(cb, " " + name + (preset ? " (preset)" : ""));
  }
  filterGrants();
}

function renderUpstreamBulkGrid() {
  const clientSel = byId("bulk-grant-client");
  const serverSel = byId("bulk-grant-server");
  const grid = byId("upstream-grant-grid");
  if (!clientSel || !serverSel || !grid || !lastStatus) return;
  grid.replaceChildren();
  const client = lastStatus.clients.find(c => c.id === clientSel.value);
  const serverId = serverSel.value;
  if (!client || !serverId) return;
  const discovered = probedTools.get(serverId) || [];
  const current = (client.upstream_tools && client.upstream_tools[serverId]) || [];
  const union = [...new Set([...discovered, ...current])].sort();
  if (!union.length) {
    add(grid, "span", "No discovered tools cached yet. Click 'Probe health and tools' on " + serverId + ".").className = "muted";
    return;
  }
  const activeSet = new Set(current);
  for (const toolName of union) {
    const label = add(grid, "label", "");
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.value = toolName;
    cb.checked = activeSet.has(toolName) || client.upstream_tools === null && (client.upstreams || []).includes(serverId);
    label.append(cb, " " + toolName);
  }
}

let defaultWorkspace = null;
async function loadDefaultWorkspace() {
  const card = byId("default-workspace-card");
  card.hidden = remote || !lastStatus?.workspace || !lastStatus?.unified;
  if (card.hidden) { defaultWorkspace = null; return; }
  try {
    defaultWorkspace = await request("workspace");
    byId("default-workspace-current").textContent = "Current: " + (defaultWorkspace.workspace || "Unconfigured");
    byId("default-workspace-pending").textContent = defaultWorkspace.pending
      ? "Staged: " + defaultWorkspace.pending.path + " — restart Veyl locally to apply; reconnect and approve OAuth clients."
      : "No staged workspace change.";
    byId("default-workspace-stage").disabled = !defaultWorkspace.supported || !!defaultWorkspace.pending || defaultWorkspace.transaction_pending;
    byId("default-workspace-cancel").hidden = !defaultWorkspace.pending;
    byId("default-workspace-cancel").disabled = defaultWorkspace.transaction_pending;
  } catch (error) {
    defaultWorkspace = null;
    byId("default-workspace-stage").disabled = true;
    byId("default-workspace-cancel").hidden = true;
    byId("default-workspace-result").textContent = error.message;
  }
}
byId("default-workspace-refresh").addEventListener("click", loadDefaultWorkspace);
byId("default-workspace-form").addEventListener("submit", async event => {
  event.preventDefault();
  const state = defaultWorkspace;
  const path = byId("default-workspace-path").value.trim();
  if (remote || !state?.supported || state.pending || !path.startsWith("/")) return;
  if (!window.confirm("Stage default workspace change?\nCurrent: " + state.workspace + "\nNew: " + path + "\nApplies on the next gateway start. Existing OAuth tokens will no longer authorize access; reconnect and approve clients. Earlier private checkpoints are retained but will not transfer to new grant families. Preview and save any needed snapshots first.")) return;
  try {
    const result = await request("workspace", {action:"stage",path,confirm:true,
      expected_policy_sha256:state.policy_sha256,expected_generation:state.generation});
    byId("default-workspace-result").textContent = result.changed === false
      ? "Workspace unchanged." : "Change staged. Restart Veyl locally when your work is idle.";
    await loadDefaultWorkspace();
  } catch (error) { byId("default-workspace-result").textContent = error.message; }
});
byId("default-workspace-cancel").addEventListener("click", async () => {
  const id = defaultWorkspace?.pending?.id;
  if (remote || !id || !window.confirm("Cancel the staged workspace change?")) return;
  try {
    await request("workspace", {action:"cancel",expected_id:id,confirm:true});
    byId("default-workspace-result").textContent = "Staged change cancelled.";
    await loadDefaultWorkspace();
  } catch (error) { byId("default-workspace-result").textContent = error.message; }
});

let refreshGeneration = 0;
async function refresh() {
  const generation = ++refreshGeneration;
  const session = csrf;
  notice.textContent = "Loading gateway status…";
  const state = await request("status");
  if (generation !== refreshGeneration || (session && csrf && csrf !== session)) return;
  csrf = state.csrf;
  byId("pair").hidden = true;
  byId("dashboard").hidden = false;
  if (location.pathname === "/dashboard/login") history.replaceState(null, "", "/dashboard");
  byId("controls").hidden = false;
  notice.textContent = "";
  lastStatus = state;
  renderStatus(state);
  const select = byId("job-client");
  const selected = select.value;
  select.replaceChildren();
  for (const client of state.clients) add(select, "option", client.id).value = client.id;
  if (state.oauth_preview && !state.clients.some(client => client.id === "oauth-preview" || client.id === "oauth")) {
    add(select, "option", "OAuth connections").value = "oauth";
  }
  if (selected && (state.clients.some(client => client.id === selected) || (selected === "oauth" && state.oauth_preview))) select.value = selected;
  const serverClient = byId("server-client");
  const previousServerClient = serverClient.value;
  serverClient.replaceChildren();
  for (const client of state.clients) add(serverClient, "option", client.id).value = client.id;
  if (state.clients.some(client => client.id === previousServerClient)) serverClient.value = previousServerClient;
  const bulkClient = byId("bulk-grant-client");
  if (bulkClient) {
    const prevBulk = bulkClient.value;
    bulkClient.replaceChildren();
    for (const client of state.clients) add(bulkClient, "option", client.id).value = client.id;
    if (state.clients.some(client => client.id === prevBulk)) bulkClient.value = prevBulk;
  }
  renderWorkspaceClients(state);
  const tasks = [loadServers(), loadIntegrations(), loadCatalog(), loadMarketplaceState(), loadDefaultWorkspace()];
  byId("job-controls").hidden = !state.jobs_configured;
  if (state.jobs_configured) {
    tasks.push(loadJobs());
  } else {
    byId("job-rows").replaceChildren();
    add(byId("job-rows"), "li", "Job supervision is unavailable.");
    byId("logs").hidden = true;
  }
  tasks.push(loadActivity());
  byId("skill-panel").hidden = !state.skills_configured;
  byId("skills-nav").hidden = !state.skills_configured;
  selectTab(location.hash.slice(1) || activeTab);
  if (state.skills_configured) {
    const skillClient = byId("skill-client");
    const previous = skillClient.value;
    skillClient.replaceChildren();
    for (const client of state.clients) add(skillClient, "option", client.id).value = client.id;
    if (state.clients.some(client => client.id === previous)) skillClient.value = previous;
    tasks.push(loadSkills());
  }
  await Promise.allSettled(tasks).then(results => {
    if (generation !== refreshGeneration || byId("dashboard").hidden) return;
    for (const result of results) if (result.status === "rejected") notice.textContent = result.reason.message;
  });
  if (generation === refreshGeneration && !liveInitialized && !byId("dashboard").hidden) {
    lastSlowRefresh = performance.now();
    liveInitialized = true;
    startLive();
  }
}

async function loadJobs(cursor = "", preserveLogs = false) {
  currentJobCursor = cursor;
  const generation = ++jobRequest;
  const client = byId("job-client").value;
  const list = byId("job-rows");
  if (!preserveLogs) {
    openJobLog = undefined;
    byId("logs").hidden = true;
  }
  if (!client) { jobsActive = false; jobRenderKey = undefined; list.replaceChildren(); byId("more-jobs").hidden = true; return; }
  const { jobs, next_cursor: next } = await request("jobs?client=" + encodeURIComponent(client) + "&cursor=" + cursor);
  const trace = traceEnabled ? await localTrace() : [];
  if (jobRequest !== generation || byId("dashboard").hidden) return;
  if (preserveLogs && openJobLog && byId("logs").open && openJobLog.client === client) {
    await readJobLog(openJobLog, false);
  }
  jobsActive = jobs.some(job => ["starting","running","uncertain"].includes(job.state));
  if (preserveLogs && list.contains(document.activeElement)) return;
  // Do not retain trace payloads in a render cache. Trace expiry/revocation
  // continues to clear previews even when metadata has not changed.
  const key = traceEnabled ? undefined : JSON.stringify([client,cursor,next,jobs]);
  if (preserveLogs && key !== undefined && jobRenderKey === key) return;
  jobRenderKey = key;
  list.replaceChildren();
  if (jobs.length === 0) add(list, "li", "No job records.");
  for (const job of jobs) {
    const row = add(list, "li", "");
    row.dataset.search = JSON.stringify(job);
    add(row, "code", job.job_id.slice(0, 8)).title = job.job_id;
    const failure = job.exit_code != null && job.exit_code !== 0 || job.signal != null && job.signal !== 0;
    const state = job.state === "completed" && failure ? "failed" : job.state;
    const status = add(row, "span", state + (job.exit_code != null ? " · exit " + job.exit_code : ""));
    status.className = "job-state";
    status.dataset.state = state;
    const details = add(row, "div", "");
    details.className = "job-details";
    const cwd = job.cwd?.split("/").filter(Boolean).slice(-3).join("/");
    const commandName = job.executable?.split("/").pop();
    add(details, "strong", commandName && commandName !== "sh" ? commandName : job.profile || "Command");
    if (job.privileged === true) add(details, "span", " · Privileged host job");
    if (job.local_approval === "required" && typeof job.approval_command === "string") {
      add(details, "code", job.approval_command).title = "Review and approve in a local terminal";
    }
    if (cwd) {
      const directory = add(details, "code", "…/" + cwd);
      directory.title = job.cwd;
    }
    const elapsed = job.execution_duration_ms ?? job.live_elapsed_ms;
    const metadata = [job.created_at ? new Date(job.created_at * 1000).toLocaleString() : "",
      elapsed != null ? formatDuration(elapsed) : ""].filter(Boolean).join(" · ");
    if (metadata) add(details, "small", metadata);
    const preview = traceEnabled && commandPreview(jobTrace(trace, job));
    if (preview) {
      const command = add(row, "code", preview);
      command.className = "job-command";
      command.dataset.tracePreview = "true";
      command.dataset.safeSummary = "Command preview expired";
    }
    button(row, "Details", async () => {
      const capture = await localTrace();
      const record = traceEnabled && jobTrace(capture, job);
      if (!byId("dashboard").hidden) showDetails(record ? {...job, local_trace:record} : {...job, trace_note:"No captured launch arguments; enable local trace before starting a new job."});
    });
    button(row, "Logs", async () => {
      openJobLog = {client, id:job.job_id};
      await readJobLog(openJobLog, true);
    });
    if (["starting", "running", "uncertain"].includes(job.state)) {
      button(row, "Cancel", async () => {
        if (!window.confirm("Cancel this job and its child processes?")) return;
        const result = await request("jobs/cancel", { client, job_id: job.job_id, confirm: true });
        await loadJobs();
        notice.textContent = "Job state: " + result.state;
      });
    }
  }
  nextPage = next;
  filterRows("job-rows", byId("job-filter").value);
  byId("more-jobs").hidden = !next;
}

async function readJobLog(selection, show) {
  const requestId = ++logRequest;
  const logs = await request("jobs/" + selection.id + "/logs?client=" + encodeURIComponent(selection.client));
  if (requestId !== logRequest || openJobLog !== selection || activeTab !== "jobs" || byId("dashboard").hidden) return;
  const text = "STDOUT\n" + (logs.stdout || "(empty)") + "\n\nSTDERR\n" + (logs.stderr || "(empty)")
    + (logs.stdout_truncated || logs.stderr_truncated ? "\n\n[Output truncated]" : "");
  if (byId("output").textContent !== text) byId("output").textContent = text;
  if (show) {
    byId("logs").hidden = false;
    byId("logs").open = true;
  }
}

async function editSkill(action, fields) {
  if (!window.confirm("Confirm skill action: " + action + "?")) return;
  await request("skills", { action, ...fields, confirm: true });
  await refresh();
}

async function loadSkills() {
  const { skills } = await request("skills");
  const list = byId("skill-rows");
  list.replaceChildren();
  byId("skill-document").hidden = true;
  if (!skills.length) add(list, "li", "No skills found.");
  for (const skill of skills) {
    const row = add(list, "li", "");
    row.dataset.search = JSON.stringify(skill);
    const mark = add(row,"span","");
    mark.className = "catalog-mark";
    mark.append(catalogIcon({type:"skill", name:skill.name}));
    add(row, "strong", skill.name);
    const description = add(row, "span", " · " + (skill.validation_error || skill.description) + " · " + (skill.enabled ? "Enabled" : "Disabled"));
    description.className = "skill-description";
    button(row,"Details",async () => showDetails(skill));
    if (skill.validation_error) continue;
    button(row, "Read", async () => {
      const skillText = await request("skills/read?name=" + encodeURIComponent(skill.name));
      byId("skill-document").textContent = skillText.document;
      byId("skill-document").hidden = false;
      showDetails({name:skill.name,document:skillText.document});
    });
    const toggle = skill.enabled ? "disable" : "enable";
    const enabledAction = button(row, skill.enabled ? "Disable" : "Enable", () => editSkill(toggle, { name: skill.name }));
    enabledAction.className = "toggle-action";
    enabledAction.dataset.enabled = String(skill.enabled);
    if (byId("skill-client").options.length) {
      for (const action of ["grant", "revoke"]) {
        button(row, action === "grant" ? "Grant" : "Revoke", () =>
          editSkill(action, { name: skill.name, client: byId("skill-client").value }));
      }
    }
  }
  byId("skill-count").textContent = skills.length + " configured skills";
  filterRows("skill-rows",byId("skill-filter").value);
}
byId("skill-filter").addEventListener("input",event => filterRows("skill-rows",event.target.value));

byId("import-skill").addEventListener("submit", event => {
  event.preventDefault();
  editSkill("import", { source: byId("skill-source").value }).catch(error => notice.textContent = error.message);
});

async function editServer(action, fields) {
  if (!window.confirm("Confirm upstream action: " + action + " " + fields.id + "?")) return;
  const result = await request("servers", { action, ...fields, confirm: true });
  if (action === "probe") {
    const row = Array.from(byId("server-rows").children).find(row => row.dataset.server === fields.id);
    if (row) {
      const output = row.querySelector("output");
      output.dataset.health = result.health;
      output.textContent = result.health + (result.tools.length ? " · " + result.tools.length + " discovered tools" : "");
    }
    providerHealth.set(fields.id, result.health);
    probedTools.set(fields.id, result.health === "ready" ? result.tools : []);
    updateProbedTools();
    renderUpstreamBulkGrid();
    showDetails(result);
    return;
  }
  await refresh();
}

function renderWorkspaceClients(state) {
  const select = byId("workspace-client");
  const previous = select.value;
  select.replaceChildren();
  for (const client of state.clients) add(select, "option", client.id).value = client.id;
  if (state.clients.some(client => client.id === previous)) select.value = previous;
  renderWorkspaceCurrent();
}
function renderWorkspaceProviders(servers) {
  const select = byId("workspace-provider");
  const previous = select.value;
  select.replaceChildren();
  for (const server of servers.filter(s => ["rea","rust-anything"].includes(s.id))) {
    add(select, "option", server.id === "rea" ? "REA" : "Rust Anything").value = server.id;
  }
  if ([...select.options].some(option => option.value === previous)) select.value = previous;
  renderWorkspaceCurrent();
}
function renderWorkspaceCurrent() {
  const client = lastStatus?.clients.find(c => c.id === byId("workspace-client").value);
  const provider = byId("workspace-provider").value;
  const grant = client?.upstream_workspaces?.[provider];
  byId("workspace-current").textContent = grant ? "Current folder: " + grant.root + (grant.provider_only ? " · Provider-only" : " · Client scope") : "No workspace folder granted.";
  byId("workspace-revoke").disabled = remote || !grant;
  const canGrant = !!client && !!provider && (client.upstreams || []).includes(provider) && !remote;
  byId("workspace-form").querySelector('[type="submit"]').disabled = !canGrant;
  if (!canGrant && provider) byId("workspace-result").textContent = remote ? "Folder changes require the local dashboard." : "Grant this provider's tools to the selected client first.";
  else byId("workspace-result").textContent = "";
}
function loadWorkspaceSelection() {
  const client = lastStatus?.clients.find(c => c.id === byId("workspace-client").value);
  const grant = client?.upstream_workspaces?.[byId("workspace-provider").value];
  byId("workspace-path").value = grant?.root || "";
  byId("workspace-scope").value = grant?.provider_only ? "workspace-folder" : "workspace";
  renderWorkspaceCurrent();
}
byId("workspace-client").addEventListener("change", loadWorkspaceSelection);
byId("workspace-provider").addEventListener("change", loadWorkspaceSelection);
byId("custom-workspaces").addEventListener("click", () => {
  openTab("servers");
  byId("workspace-card").scrollIntoView({block:"start"});
  byId("workspace-client").focus();
});
byId("workspace-form").addEventListener("submit", async event => {
  event.preventDefault();
  const data = Object.fromEntries(new FormData(event.currentTarget));
  if (remote || !data.root.startsWith("/")) { byId("workspace-result").textContent = "Enter an absolute local folder path."; return; }
  if (!window.confirm("Allow " + data.id + " to read selected files under " + data.root + " for " + data.client + "?")) return;
  try {
    await request("servers", { ...data, confirm: true });
    await refresh();
    byId("workspace-result").textContent = "Folder access granted.";
  } catch (error) { byId("workspace-result").textContent = error.message; }
});
byId("workspace-revoke").addEventListener("click", async () => {
  const client = byId("workspace-client").value;
  const id = byId("workspace-provider").value;
  if (remote || !window.confirm("Revoke folder access for " + client + " on " + id + "?")) return;
  try {
    await request("servers", {action:"unworkspace", client, id, confirm:true});
    await refresh();
    byId("workspace-path").value = "";
    byId("workspace-result").textContent = "Folder access revoked.";
  } catch (error) { byId("workspace-result").textContent = error.message; }
});

async function loadServers() {
  const { servers } = await request("servers");
  const list = byId("server-rows");
  const select = byId("server-grant-server");
  const bulkSelect = byId("bulk-grant-server");
  const prevBulkServer = bulkSelect ? bulkSelect.value : "";
  list.replaceChildren();
  select.replaceChildren();
  if (bulkSelect) bulkSelect.replaceChildren();
  for (const id of providerHealth.keys()) {
    if (!servers.some(server => server.id === id && server.enabled)) {
      providerHealth.delete(id);
      probedTools.delete(id);
    }
  }
  renderWorkspaceProviders(servers);
  registeredIds = new Set(servers.map(server => server.id));
  if (catalogLoaded) renderCatalog();
  if (!servers.length) add(list, "li", "No upstream servers configured.");
  for (const server of servers) {
    add(select, "option", server.id).value = server.id;
    if (bulkSelect) add(bulkSelect, "option", server.id).value = server.id;
    const row = add(list, "li", "");
    row.dataset.server = server.id;
    const receipt = marketplaceState.installedById.get(server.id);
    const mark = add(row,"span","");
    mark.className = "catalog-mark";
    mark.append(catalogIcon({id:server.id, name:server.id, type:"server"}));
    add(row, "strong", server.id + " · " + server.transport + (receipt ? " · Marketplace v" + receipt.version : ""));
    const healthState = server.enabled ? providerHealth.get(server.id) || "unprobed" : "disabled";
    const health = add(row, "output", healthState + (healthState === "ready" ? " · " + probedTools.get(server.id).length + " tools" : ""));
    health.className = "provider-health";
    health.dataset.health = healthState;
    const actions = add(row,"div","");
    actions.className = "provider-actions";
    button(actions, "Details", async () => showDetails({...server, receipt: receipt || null, probed_tools: probedTools.get(server.id) || null}));
    if (server.native_identity && !remote && !server.enabled) {
      button(actions, "Review native tools", async () => extensionSelect("native probe", [server.id]));
    }
    if (server.enabled) button(actions, "Probe health and tools", () => editServer("probe", { id: server.id }));
    if (server.bundle_sha256) {
      if (!remote) {
        button(actions,"Review package tools",async()=>extensionSelect("package probe",[server.id]));
        if (server.enabled) button(actions,"Disable",()=>editServer("disable",{id:server.id}));
        button(actions,"Update / rollback",async()=>extensionSelect("package update",["","",receipt?.digest || ""]));
        button(actions,"Uninstall",async()=>extensionSelect("package uninstall",[server.id,receipt?.digest || ""]));
      }
    } else if (receipt) {
      button(actions, "Update", () => runMarketplaceInstall({ id: server.id, update: true }));
      button(actions, "Configure", () => configureVerifiedProvider(server.id, receipt));
      button(actions, "Uninstall", () => runMarketplaceUninstall(server.id));
    } else {
      if (!server.native_identity || server.enabled) {
        const enabledAction = button(actions, server.enabled ? "Disable" : "Enable", () => editServer(server.enabled ? "disable" : "enable", { id: server.id }));
        enabledAction.className = "toggle-action";
        enabledAction.dataset.enabled = String(server.enabled);
      }
      button(actions, "Remove", () => editServer("remove", { id: server.id }));
    }
  }
  if (bulkSelect && servers.some(s => s.id === prevBulkServer)) bulkSelect.value = prevBulkServer;
  updateProbedTools();
  renderUpstreamBulkGrid();
}

byId("marketplace-custom-form")?.addEventListener("submit", async event => {
  event.preventDefault();
  const fields = Object.fromEntries(new FormData(event.currentTarget));
  const payload = { id: fields.id.trim(), kind: fields.kind };
  if (fields.version?.trim()) payload.version = fields.version.trim();
  if (fields.url?.trim()) payload.url = fields.url.trim();
  const d = fields.digest?.trim() || "";
  if (d.startsWith("sha512-")) payload.sha512 = d;
  else if (d) payload.sha256 = d;
  if (fields.entrypoint?.trim()) {
    if (fields.kind === "binary") payload.binary_member = fields.entrypoint.trim();
    else payload.entrypoint = fields.entrypoint.trim();
  }
  if (fields.tool_families?.trim()) payload.tool_families = fields.tool_families.trim();
  runMarketplaceInstall(payload).catch(error => notice.textContent = error.message);
});
byId("marketplace-recover")?.addEventListener("click", async () => {
  if (!window.confirm("Recover any interrupted marketplace installations?")) return;
  await request("marketplace/recover", { confirm: true });
  await refresh();
});
byId("grant-client")?.addEventListener("change", () => lastStatus && renderNativeGrants(lastStatus));
byId("grant-search").addEventListener("input", filterGrants);
byId("native-grant-grid").addEventListener("change", () => byId("native-grant-grid").dataset.dirty = "1");
byId("client-default-mode").addEventListener("change", event => event.target.dataset.dirty = "1");
byId("client-default-save").onclick = async () => {
  const input = byId("client-default-mode");
  try {
    await changeClient("default", undefined, input.value);
    delete input.dataset.dirty;
  } catch (error) { byId("client-message").textContent = error.message; }
};
byId("grant-all-safe")?.addEventListener("click", () => {
  for (const cb of byId("native-grant-grid").querySelectorAll('input[type="checkbox"]')) {
    // Snapshot and orchestration grants require an explicit selection.
    if (!cb.disabled && !['rewind','rewind_restore','rewind_clear',
      'worker_inbox','review_run','batch_read'].includes(cb.value)) cb.checked = true;
  }
  byId("native-grant-grid").dataset.dirty = "1";
});
byId("grant-git-all")?.addEventListener("click", () => {
  const cbs = [...byId("native-grant-grid").querySelectorAll('input[data-git="1"]:enabled')];
  const anyUnchecked = cbs.some(cb => !cb.checked);
  for (const cb of cbs) cb.checked = anyUnchecked;
  byId("native-grant-grid").dataset.dirty = "1";
});
byId("grant-ext-all")?.addEventListener("click", () => {
  const cbs = [...byId("native-grant-grid").querySelectorAll('input[data-ext="1"]:enabled')];
  const anyUnchecked = cbs.some(cb => !cb.checked);
  for (const cb of cbs) cb.checked = anyUnchecked;
  byId("native-grant-grid").dataset.dirty = "1";
});
byId("grant-proc-all")?.addEventListener("click", () => {
  const cbs = [...byId("native-grant-grid").querySelectorAll('input[data-proc="1"]:enabled')];
  const anyUnchecked = cbs.some(cb => !cb.checked);
  for (const cb of cbs) cb.checked = anyUnchecked;
  byId("native-grant-grid").dataset.dirty = "1";
});
byId("timeshift-retention-save")?.addEventListener("click", async () => {
  const client = byId("grant-client").value;
  const input = byId("timeshift-retention");
  if (remote || !client || !input.reportValidity() || !Number.isInteger(Number(input.value)) || !window.confirm("Save TimeShift retention for " + client + "? Existing history will not be deleted.")) return;
  try {
    await request("clients/grants", { client, timeshift_retention_count: Number(input.value), confirm: true });
    notice.textContent = "Updated TimeShift retention for " + client;
    await refresh();
  } catch (error) { notice.textContent = error.message; }
});
byId("grant-native-save")?.addEventListener("click", async () => {
  const client = byId("grant-client").value;
  if (!client || !window.confirm("Save native tool grants for " + client + "?")) return;
  const grid = byId("native-grant-grid");
  const tools = [...grid.querySelectorAll('input[type="checkbox"]:checked')]
    .filter(cb => !cb.disabled || cb.dataset.explicit === "1").map(cb => cb.value);
  try {
    await request("clients/grants", { client, tools, confirm: true });
    delete grid.dataset.dirty;
    byId("client-message").textContent = "Updated tool grants for " + client;
    await refresh();
  } catch (error) { byId("client-message").textContent = error.message; }
});
byId("bulk-grant-client")?.addEventListener("change", renderUpstreamBulkGrid);
byId("bulk-grant-server")?.addEventListener("change", renderUpstreamBulkGrid);
byId("bulk-upstream-all")?.addEventListener("click", () => {
  for (const cb of byId("upstream-grant-grid").querySelectorAll('input[type="checkbox"]')) cb.checked = true;
});
byId("bulk-upstream-none")?.addEventListener("click", () => {
  for (const cb of byId("upstream-grant-grid").querySelectorAll('input[type="checkbox"]')) cb.checked = false;
});
byId("bulk-upstream-save")?.addEventListener("click", async () => {
  const client = byId("bulk-grant-client").value;
  const server = byId("bulk-grant-server").value;
  if (!client || !server || !window.confirm("Apply upstream tool grants for " + client + " on " + server + "?")) return;
  const selected = [...byId("upstream-grant-grid").querySelectorAll('input[type="checkbox"]:checked')].map(cb => cb.value);
  const current = lastStatus?.clients.find(c => c.id === client);
  const map = { ...(current?.upstream_tools || {}) };
  map[server] = selected;
  await request("clients/grants", { client, allowed_server_tools: map, confirm: true });
  notice.textContent = "Updated upstream grants for " + client + " (" + server + ")";
  await refresh();
});

byId("server-transport").addEventListener("change", event => {
  const stdio = event.target.value !== "add-http";
  byId("server-stdio-fields").hidden = !stdio;
  byId("server-http-fields").hidden = stdio;
  byId("bundle-help").hidden = event.target.value !== "add-bundle";
});

byId("server-add").addEventListener("submit", async event => {
  event.preventDefault();
  const fields = Object.fromEntries(new FormData(event.currentTarget));
  const { action, id, url, connect_ip, command, argv } = fields;
  try {
    const data = action !== "add-http" ? { id, command, arguments: JSON.parse(argv) } : { id, url, connect_ip };
    await editServer(action, data);
  } catch (error) { notice.textContent = error.message; }
});

byId("server-grant").addEventListener("submit", event => {
  event.preventDefault();
  const { action, client, id, tool } = Object.fromEntries(new FormData(event.currentTarget));
  editServer(action, { client, id, tool }).catch(error => notice.textContent = error.message);
});

function formatDuration(ms) {
  if (ms == null) return "—";
  if (ms === 0) return "<1 ms";
  if (ms < 1000) return ms + " ms";
  if (ms < 60000) return (ms / 1000).toFixed(3) + " s";
  return Math.floor(ms / 60000) + "m " + ((ms % 60000) / 1000).toFixed(3) + "s";
}

const activityClock = new Intl.DateTimeFormat("en-US", {
  hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: true
});

function formatLocalTime(unixSec) {
  return Number.isFinite(unixSec) ? activityClock.format(unixSec * 1000) : "—";
}

let activityRequest = 0;
async function loadActivity() {
  const generation = ++activityRequest;
  const funnel = byId("show-funnel-admission").checked;
  const data = await request(funnel ? "activity?funnel=1" : "activity");
  const trace = await localTrace();
  const previews = new Map(trace.map(event => [event.call_id, commandPreview(event)]));
  if (generation !== activityRequest || byId("dashboard").hidden) return;
  activityActive = data.active_calls > 0;
  byId("activity-active").textContent = data.active_calls + " active calls";
  byId("audit-empty").hidden = data.events.length !== 0;
  const body = byId("audit-rows");
  const key = traceEnabled ? undefined : JSON.stringify([funnel,data.events]);
  if (key !== undefined && activityRenderKey === key) return;
  activityRenderKey = key;
  body.replaceChildren();

  for (const event of data.events) {
    const tr = add(body, "tr", "");
    if (event.call_id) tr.dataset.callId = event.call_id;
    tr.dataset.search = JSON.stringify(event);
    const status = event.status === "failure" ? "failed" : event.status;
    add(tr, "td", formatLocalTime(event.time));
    add(tr, "td", event.tool);
    add(tr, "td", event.client || "—");

    const pill = add(add(tr, "td", ""), "span", status.toUpperCase());
    pill.className = "status-pill";
    pill.dataset.status = status;
    add(tr, "td", formatDuration(event.duration_ms));
    const preview = traceEnabled && previews.get(event.call_id);
    const summaryCell = add(tr, "td", preview || event.target_summary);
    if (preview) {
      summaryCell.dataset.tracePreview = "true";
      summaryCell.dataset.safeSummary = event.target_summary;
    }
    button(add(tr, "td", ""), "Details", async () => {
      let trace;
      if (!remote && traceEnabled && event.call_id) {
        const capture = await localTrace();
        trace = traceEnabled && capture.find(record => record.call_id === event.call_id);
      }
      if (!byId("dashboard").hidden) showDetails(trace ? { ...event, local_trace: trace } : {...event, trace_note:"Metadata only; enable local trace to capture future calls."});
    });
  }
  filterRows("audit-rows", byId("audit-filter").value);
}

byId("show-funnel-admission").addEventListener("change", () =>
  loadActivity().catch(error => notice.textContent = error.message));
byId("audit-ledger").addEventListener("toggle", async (event) => {
  const output = byId("audit-ledger-records");
  if (!event.target.open) {
    output.textContent = "";
    return;
  }
  try {
    const ledger = await request("audit");
    if (event.target.open) output.textContent = JSON.stringify(ledger.events, null, 2);
  } catch (error) { output.textContent = error.message; }
});

const modeLabels = { standard: "Standard", yolo: "YOLO" };
function modeSummary(clients) {
  const groups = new Map();
  for (const c of clients) {
    const mode = c.disabled ? "Disabled" : c.expired ? "Expired" : modeLabels[c.mode] || c.mode;
    if (!groups.has(mode)) groups.set(mode, []);
    groups.get(mode).push(c.id);
  }
  return Array.from(groups, ([mode, ids]) => mode + ": " + ids.join(", ")).join(" · ") || "No clients";
}
let traceRequest = 0;
async function localTrace() {
  if (remote || byId("dashboard").hidden) return [];
  const generation = ++traceRequest;
  try {
    const requested = performance.now();
    const trace = await request(traceEnabled ? "trace" : "trace?metadata=1");
    if (generation !== traceRequest || byId("dashboard").hidden) return [];
    updateTraceState(trace, requested);
    renderTraceControl(trace.busy?"Trace in another session":traceEnabled?"Clear local trace":"Enable local trace",trace.busy);
    byId("job-trace-state").textContent = traceEnabled ? "Command previews from this local trace; historical jobs may not have captured arguments." : "Enable local trace to capture future job command arguments.";
    return traceEnabled ? trace.events : [];
  } catch (error) {
    if (generation === traceRequest) {
      traceEnabled = false;
      clearTracePreviews();
      renderTraceControl("Trace unavailable");
    }
    return [];
  }
}
function jobTrace(events, job) {
  return events.find(event => event.job_id === job.job_id && event.client === job.client);
}
function startLive() {
  scheduleLive();
}
async function liveTick() {
    liveTimer = undefined;
    if (document.hidden || byId("dashboard").hidden || liveBusy || !liveInitialized) return;
    const generation = liveGeneration;
    const now = performance.now();
    const tab = activeTab;
    const statusInterval = ["audit","jobs","clients","goals"].includes(tab) ? 5000 : 10000;
    const statusDue = now - lastSlowRefresh >= statusInterval;
    const diagnosticsDue = tab === "diagnostics" && !diagnosticsBusy && now - diagnosticsSample >= 10000;
    if (!statusDue && !diagnosticsDue && !marketplacePollDue && tab !== "audit" && tab !== "jobs") {
      scheduleLive();
      return;
    }
    liveBusy = true;
    try {
      if (marketplacePollDue) await loadMarketplaceState();
      if (statusDue) {
        lastSlowRefresh = now;
        const state = await request("status");
        if (generation !== liveGeneration || byId("dashboard").hidden) return;
        lastStatus = state;
        renderStatus(state);
      }
      if (generation === liveGeneration && tab === activeTab && !document.hidden && !byId("dashboard").hidden) {
        if (tab === "clients" && statusDue) await loadOAuthClients();
        if (tab === "audit") await loadActivity();
        else if (tab === "jobs" && !byId("job-controls").hidden) await loadJobs(currentJobCursor, true);
        else if (tab === "goals" && statusDue) {
          if (goalSelection) await refreshGoalAutonomy();
          if (goalSelection && !byId("goal-detail").contains(document.activeElement)) {
            await showGoal(goalSelection, true);
          } else if (!goalSelection && !byId("goals-list").contains(document.activeElement)) {
            await loadGoals(goalPage);
          }
        } else if (diagnosticsDue) await loadDiagnostics();
      }
      liveFailures = 0;
    } catch (error) {
      if (generation === liveGeneration) {
        notice.textContent = error.message;
        liveFailures = Math.min(4, liveFailures + 1);
      }
    } finally {
      liveBusy = false;
      scheduleLive(Math.max(tab !== activeTab ? 0 : liveDelay(), liveFailures ? 2000 * 2 ** liveFailures : 0));
    }
}

let pairingInFlight = false;
async function pairBrowser(token) {
  if (pairingInFlight) return;
  pairingInFlight = true;
  try {
    const pairing = await request("pair", { pairing_token: token });
    csrf = pairing.csrf;
    if (remote) sessionStorage.setItem(proofKey, csrf);
    byId("pairing-code").value = "";
    history.replaceState(null, "", "/dashboard");
    await refresh();
  } catch (error) {
    showPair();
    notice.textContent = error.message;
  } finally {
    pairingInFlight = false;
  }
}
byId("pair").addEventListener("submit", event => {
  event.preventDefault();
  pairBrowser(byId("pairing-code").value.trim());
});
byId("job-client").addEventListener("change", () => loadJobs().catch(error => notice.textContent = error.message));
byId("more-jobs").addEventListener("click", () => loadJobs(nextPage).catch(error => notice.textContent = error.message));
byId("logout").addEventListener("click", async () => {
  try {
    await request("logout", {});
    showPair();
    notice.textContent = "Signed out.";
  } catch (error) { notice.textContent = error.message; }
});
let oauthGeneration = 0;
async function loadOAuth() {
  if (remote || byId("dashboard").hidden || byId("oauth-nav").hidden) return;
  const generation = oauthGeneration;
  const result = await request("oauth", {action:"list"});
  if (generation !== oauthGeneration || byId("dashboard").hidden) return;
  const list = byId("oauth-registrations");
  list.replaceChildren();
  add(list,"p","Global mode: " + (result.default_mode === "yolo" ? "YOLO (preselected; explicit confirmation still required)" : "Standard (workspace-scoped)"));
  if (!result.registrations.length) add(list,"p","No registered OAuth clients.");
  for (const registration of result.registrations) {
    const card = add(list,"div","");
    card.className = "section-card";
    const regMode = registration.mode === "yolo" ? "YOLO" : "Standard";
    add(card,"strong",registration.client_name + " (unverified) — Mode: " + regMode);
    add(card,"p","Client ID: " + registration.client_id);
    if (typeof registration.active_families === "number") {
      add(card,"p","Active token families: " + registration.active_families + (registration.active_yolo_families ? " (" + registration.active_yolo_families + " YOLO)" : ""));
    }
    for (const uri of registration.redirect_uris) add(card,"p","Callback: " + uri);
    const actions = add(card,"div",""); actions.className = "row";
    if (registration.mode !== "yolo" && result.supports_yolo) {
      const toYolo = add(actions,"button","Switch to YOLO");
      toYolo.type = "button";
      toYolo.disabled = !result.eligible;
      toYolo.onclick = async () => {
        if (!window.confirm("Switch OAuth client " + registration.client_id + " to YOLO?\n\nExisting persistent connections will acquire native access immediately; older expiring grants require reauthorization. Native commands can access Veyl state and any data available to the gateway user.")) return;
        toYolo.disabled = true;
        try {
          const switched = await request("oauth",{action:"mode",client_id:registration.client_id,mode:"yolo",confirm:true});
          oauthGeneration++;
          byId("oauth-review").replaceChildren();
          byId("oauth-message").textContent = switched.reauthorization_required
            ? "Switched to YOLO. Existing grants revoked; fresh OAuth authorization is required."
            : "Switched to YOLO. Persistent connections remain paired.";
          await loadOAuth();
        } catch(error) { byId("oauth-message").textContent=error.message; }
        finally { toYolo.disabled=false; }
      };
    }
    if (registration.mode === "yolo") {
      const toStandard = add(actions,"button","Downgrade to Standard");
      toStandard.type = "button";
      toStandard.onclick = async () => {
        if (!window.confirm("Downgrade OAuth client " + registration.client_id + " to Standard?\n\nElevated YOLO capabilities will be denied immediately.")) return;
        toStandard.disabled = true;
        try {
          await request("oauth",{action:"mode",client_id:registration.client_id,mode:"standard",confirm:true});
          oauthGeneration++;
          byId("oauth-review").replaceChildren();
          byId("oauth-message").textContent="Downgraded to Standard. Elevated capabilities denied immediately.";
          await loadOAuth();
        } catch(error) { byId("oauth-message").textContent=error.message; }
        finally { toStandard.disabled=false; }
      };
    }
    const revoke = add(actions,"button","Revoke registration and all tokens");
    revoke.type = "button";
    revoke.onclick = async () => {
      if (!window.confirm("Revoke OAuth client " + registration.client_id + " and every token family?")) return;
      revoke.disabled = true;
      try {
        await request("oauth",{action:"revoke",client_id:registration.client_id,confirm:true});
        oauthGeneration++;
        byId("oauth-review").replaceChildren();
        byId("oauth-handle").value="";
        byId("oauth-message").textContent="Registration revoked.";
        await loadOAuth();
      } catch(error) { byId("oauth-message").textContent=error.message; }
      finally { revoke.disabled=false; }
    };
  }
  if (!result.eligible) byId("oauth-message").textContent="Native policy unavailable or changed. Approval disabled; revocation remains available.";
}
byId("oauth-refresh").onclick = () => loadOAuth().catch(error => byId("oauth-message").textContent=error.message);
byId("oauth-handle").addEventListener("input",() => {
  oauthGeneration++;
  byId("oauth-review").replaceChildren();
});
function renderOAuthReview(handle, info, generation) {
  const review=byId("oauth-review");
  review.replaceChildren();
  if (generation!==oauthGeneration || byId("dashboard").hidden) return;
  const card=add(review,"div","");
  card.className="section-card";
  add(card,"h3","Review authorization");
  add(card,"p","Unverified client name: "+info.unverified_client_name);
  const binding={client_id:info.client_id,redirect_uri:info.redirect_uri,resource:info.resource,local_client:info.local_client};
  for (const [label,value] of Object.entries(binding)) add(card,"p",label+": "+value);
  const scope=info.native_scope;
  if (info.supports_yolo) {
    const modeRow=add(card,"div",""); modeRow.className="row";
    const modeLabel=add(modeRow,"label","Approval mode ");
    const modeSelect=add(modeRow,"select","");
    modeSelect.id="oauth-approve-mode";
    modeLabel.htmlFor="oauth-approve-mode";
    const stdOpt=add(modeSelect,"option","Standard (workspace-scoped)"); stdOpt.value="standard";
    const yoloOpt=add(modeSelect,"option","YOLO (native host-user access)"); yoloOpt.value="yolo";
    modeSelect.value=info.mode || info.default_mode || "standard";
    if (info.default_mode === "yolo") {
      add(card,"p","Default policy is YOLO (preselected below; remote access still requires local confirmation).");
    }
    modeSelect.onchange=async () => {
      const nextGeneration=++oauthGeneration;
      try {
        const nextInfo=await request("oauth",{action:"inspect",request:handle,mode:modeSelect.value});
        renderOAuthReview(handle, nextInfo, nextGeneration);
      } catch(error) {
        if (nextGeneration===oauthGeneration) byId("oauth-message").textContent=error.message;
      }
    };
  }
  const modeDesc=scope.mode==="yolo"?"YOLO native host-user access, including Veyl state":(scope.workspace_interactive?"Standard interactive-session preview":scope.workspace_commands?"Standard dynamic-command preview":scope.workspace_jobs?"Standard named-job preview":scope.workspace_edit?"Standard workspace-edit preview":"Standard read-only preview");
  add(card,"p","Scope: "+info.scope+" · "+modeDesc);
  add(card,"p","Workspace root: "+scope.root);
  add(card,"p","Granted tools: "+scope.tools.join(", "));
  if(scope.mode==="yolo" && scope.warning) add(card,"p",scope.warning);
  if(scope.mode==="yolo" && scope.resource_ceilings) {
    add(card,"p","Job resource ceilings: "+JSON.stringify(scope.resource_ceilings));
  }
  if(scope.funnel_advanced) add(card,"p","Public HTTPS advanced capabilities: local approval required. Trusted providers can have side effects outside workspace limits.");
  if(scope.bounded_workspace) add(card,"p","Volatile bounded workspace: "+JSON.stringify(scope.bounded_workspace));
  if(scope.workspace_jobs) add(card,"p","Named jobs run offline with write access to the workspace and bounded resources: "+JSON.stringify(scope.job_profiles));
  if(scope.workspace_interactive) add(card,"p","Interactive pipe/PTY sessions send bounded stdin/resize operations to approved workspace jobs.");
  if(scope.workspace_commands) add(card,"p","Arbitrary command execution in the offline writable workspace sandbox: "+JSON.stringify(scope.dynamic_command_scope));
  if(scope.workspace_upstreams) add(card,"p","Trusted upstream providers may have side effects and shared state across grants. Explicit provider/tool definitions: "+JSON.stringify(scope.upstream_providers));
  const controls=add(card,"div",""); controls.className="row";
  for (const action of ["approve","deny"]) {
    const control=add(controls,"button",action==="approve"?"Approve exact binding":"Deny request");
    control.type="button";
    control.disabled=action==="approve"&&!info.eligible;
    control.onclick=async () => {
      const selectedMode=(info.mode==="yolo"?"YOLO":"Standard");
      if(generation!==oauthGeneration||!window.confirm(action.toUpperCase()+" ("+selectedMode+") client "+binding.client_id+"\nCallback: "+binding.redirect_uri+"\nResource: "+binding.resource+"\nNative client: "+binding.local_client+"\nWorkspace: "+scope.root+"\nTools: "+scope.tools.join(", ")+(scope.mode==="yolo"?"\nWARNING: YOLO grants host-user access and normal networking, including access to Veyl state.":"")+(scope.funnel_advanced?"\nPublic HTTPS advanced capabilities; trusted providers may have side effects outside workspace limits.":"")+(scope.workspace_jobs?"\nJobs may write within the workspace. Profiles: "+JSON.stringify(scope.job_profiles):"")+(scope.workspace_interactive?"\nInteractive stdin/PTY sessions allowed for approved profiles.":"")+(scope.workspace_upstreams?"\nUpstreams may have side effects and shared state: "+JSON.stringify(scope.upstream_providers):""))) return;
      for(const b of controls.querySelectorAll("button")) b.disabled=true;
      try {
        await request("oauth",{action,request:handle,confirm:true,...binding,...(action==="approve"?{mode:info.mode||"standard",scope_fingerprint:info.scope_fingerprint}:{})});
        if (generation!==oauthGeneration) return;
        oauthGeneration++;
        review.replaceChildren();
        byId("oauth-handle").value="";
        byId("oauth-message").textContent=action==="approve"?"Approved ("+selectedMode+"). Return to the authorization page.":"Denied.";
        await loadOAuth();
      } catch(error) {
        if (generation===oauthGeneration) {
          review.replaceChildren();
          byId("oauth-message").textContent=error.message+" Inspect again before retrying.";
        }
      }
    };
  }
}
byId("oauth-inspect").addEventListener("submit",async event => {
  event.preventDefault();
  const handle=byId("oauth-handle").value.trim();
  const generation=++oauthGeneration;
  const review=byId("oauth-review");
  review.replaceChildren();
  try {
    const info=await request("oauth",{action:"inspect",request:handle});
    renderOAuthReview(handle, info, generation);
  } catch(error) {
    if(generation===oauthGeneration) byId("oauth-message").textContent=error.message;
  }
});
const automaticPair = location.hash.match(/^#pair=([a-f0-9]{48})$/);
if (automaticPair) {
  // Remove the fragment before any request or session navigation.
  history.replaceState(null, "", "/dashboard/login");
  pairBrowser(automaticPair[1]);
} else {
  refresh().catch(error => notice.textContent = error.status === 401 ? "" : error.message);
}

let goalPage;
let nextGoalPage;
let goalSelection;
let goalGeneration = 0;
let projectOverviewGeneration = 0;
let renderedGoalRevision;
function goalError(error) {
  byId("goal-message").textContent = error.message;
}
async function refreshGoalAutonomy() {
  const controls = byId("goal-autonomy-controls");
  if (remote) { controls.hidden = true; return; }
  try {
    const status = await request("goal-autonomy");
    controls.hidden = false;
    byId("goal-autonomy-status").textContent = status.disabled
      ? "Autonomy disabled" : "Managed controllers " + status.active.length + "/" + status.limit;
    const button = byId("goal-autonomy-toggle");
    button.textContent = status.disabled ? "Enable autonomy" : "Disable autonomy";
    button.onclick = async () => {
      if (!window.confirm(status.disabled
        ? "Enable autonomy for new approved runs and eligible pending schedules?"
        : "Disable autonomy and stop managed runs and active scheduled jobs?")) return;
      button.disabled = true;
      try {
        await request("goal-autonomy", {operation:status.disabled ? "enable" : "disable", confirm:true});
        await loadGoals(goalPage);
      } catch (error) { goalError(error); }
      finally { button.disabled = false; }
    };
  } catch (error) {
    controls.hidden = true;
    if (error.status !== 404) throw error;
  }
}
function renderAutonomyForm(parent, goal) {
  const human = goal.execution?.human_request;
  const awaiting = human && human.answer === null;
  if (remote || !goal.require_review || goal.controller
      || !["pending", "running", "paused", "blocked"].includes(goal.state)
      || (goal.blockers?.length && !awaiting) || (goal.state === "blocked" && !awaiting)) return;
  const existing = goal.execution?.budget;
  const pendingReview = goal.state === "paused" && existing?.managed?.review?.ready_revision
    && (goal.review?.automatic || goal.revision === existing.managed.review.ready_revision);
  const recovery = Boolean(existing?.managed && (goal.state === "running" || awaiting || pendingReview));
  const section = add(parent, "details", "");
  add(section, "summary", awaiting ? "Answer and resume" : recovery ? "Recover managed run" : "Start autonomous run");
  add(section, "p", "Local operator only. Confined mode uses a dedicated Standard owner and offline workspace; native mode trusts the executable with existing host-user authority. No automatic permission upgrade. Independent review is required.");
  const form = add(section, "form", "");
  const field = (label, type, value, min, max) => {
    const row = add(form, "label", label + " ");
    const input = add(row, "input", "");
    input.type = type;
    input.value = value;
    input.required = true;
    if (min !== undefined) input.min = min;
    if (max !== undefined) input.max = max;
    return input;
  };
  let answer;
  if (awaiting) {
    add(form, "p", human.question);
    add(form, "p", "Your answer supplies context only. It cannot grant new tools or authorize commands.");
    answer = field("Answer", "text", "");
    answer.maxLength = 1024;
  }
  const runner = field("Approved absolute executable", "text", existing?.runner || "");
  const digest = field("Exact SHA-256", "text", existing?.digest || "");
  digest.pattern = "[0-9a-f]{64}";
  const iterations = field("Turn budget", "number", "8", 1, 16);
  const seconds = field("Wall seconds", "number", "900", 1, 86400);
  const retries = field("Retry budget", "number", "2", 0, 5);
  const restartLabel = add(form, "label", "Allow same-boot gateway restart recovery ");
  const restart = add(restartLabel, "input", "");
  restart.type = "checkbox";
  const confinedLabel = add(form, "label", "Confined offline adapter (dedicated Standard owner) ");
  const confined = add(confinedLabel, "input", "");
  confined.type = "checkbox";
  confined.checked = existing?.managed?.confined === true;
  confined.disabled = recovery;
  const confirmLabel = add(form, "label", "I authorize this exact executable, isolation mode, budget and goal revision ");
  const confirm = add(confirmLabel, "input", "");
  confirm.type = "checkbox";
  confirm.required = true;
  if (recovery) {
    for (const input of [runner, digest, iterations, seconds, retries, restart]) input.disabled = true;
    add(form, "p", "Recovery reuses the existing signed generation and remaining budget; it cannot authorize a new run.");
  }
  let renew;
  if (awaiting) {
    const row = add(form, "label", "Explicitly authorize a new budget if the original has expired or was revoked ");
    renew = add(row, "input", "");
    renew.type = "checkbox";
    renew.onchange = () => {
      for (const input of [runner, digest, iterations, seconds, retries, restart, confined]) input.disabled = !renew.checked;
    };
  }
  let reviewer, profile, expected;
  if (!recovery || awaiting) {
    reviewer = field("Automatic reviewer (optional)", "text", "");
    profile = field("Check profile", "text", "");
    expected = field("Expected check stdout SHA-256", "text", "");
    for (const input of [reviewer, profile, expected]) input.required = false;
    expected.pattern = "[0-9a-f]{64}";
  }
  const start = add(form, "button", awaiting ? "Answer and resume" : recovery ? "Recover" : "Start");
  start.type = "submit";
  form.onsubmit = async event => {
    event.preventDefault();
    if (!confirm.checked) return;
    start.disabled = true;
    try {
      const recover = recovery && !renew?.checked;
      await request("goal-autonomy", {
        operation: recover ? "recover" : "start",
        request: {
          goal_id: goal.id, revision: goal.revision, runner:runner.value,
          runner_sha256:digest.value, iterations:Number(iterations.value),
          seconds:Number(seconds.value), retries:Number(retries.value), recover,
          confirm_native_runner:!confined.checked, confirm_confined_runner:confined.checked,
          resume_on_restart:restart.checked,
          ...(!recover && (reviewer?.value || profile?.value || expected?.value) ? {
            auto_review:{reviewer:reviewer.value,profile:profile.value,stdout_sha256:expected.value}
          } : {}),
          ...(awaiting ? {answer:{request_id:human.id,text:answer.value}} : {})
        }
      });
      await loadGoals(goalPage);
    } catch (error) { goalError(error); start.disabled = false; }
  };
}
// Local-only, explicit, bounded snapshot across all retained enrolled
// project conversations, independent of the current goals-list page.
function clearProjectOverview() {
  projectOverviewGeneration++;
  byId("project-overview-refresh").hidden = true;
  byId("project-overview-refresh").disabled = false;
  byId("project-overview").hidden = true;
  byId("project-overview-list").replaceChildren();
  byId("project-overview-status").textContent = "";
}
async function mutateProjectCatalog(project,change) {
  if(remote||byId("project-overview-refresh").disabled||
    byId("project-overview").hidden||!project||
    !/^[0-9a-f]{64}$/.test(project.catalog_token||""))return;
  const message=change.kind==="delete"?
    "Remove this local group and ungroup its chats? No provider chats will be deleted.":
    "Change the local project group? Provider projects and continuation authority are unchanged.";
  if(!confirm(message))return;
  const refresh=byId("project-overview-refresh");
  const generation=++projectOverviewGeneration;
  refresh.disabled=true;
  byId("project-overview-list").replaceChildren();
  byId("project-overview-status").textContent="Updating local groups…";
  try{
    await request("goal-browser",{action:"group_catalog",project_scope:project.project_scope,
      expected:project.catalog_token,change,confirm:true});
    if(generation!==projectOverviewGeneration)return;
    const result=await request("goal-browser?view=organization");
    if(generation===projectOverviewGeneration)renderProjectOverview(result);
  }catch(error){
    if(generation===projectOverviewGeneration)byId("project-overview-status").textContent=error.message;
  }finally{
    if(generation===projectOverviewGeneration)refresh.disabled=false;
  }
}
function addRelatedFolderControls(projectRow, scope) {
  const open=add(projectRow,"button","Related folders");
  open.type="button";
  const editor=add(projectRow,"section","");
  const status=add(editor,"p","");
  status.setAttribute?.("role","status");
  const form=add(editor,"div","");
  const snapshot=projectOverviewGeneration;
  const current=()=>snapshot===projectOverviewGeneration;
  const validPath=path=>typeof path==="string"&&path.startsWith("/")&&
    path.length<1024&&!/[\x00-\x1f\x7f-\x9f]/.test(path);
  function render(result) {
    form.replaceChildren();
    if(!/^[0-9a-f]{64}$/.test(result?.token||"")||
      !Array.isArray(result.available)||result.available.length>16||
      !result.available.every(validPath)||!Array.isArray(result.folders)||result.folders.length>10||
      !result.folders.every(row=>validPath(row?.path)&&typeof row.available==="boolean"))
      throw Error("Invalid related folders");
    const selected=new Map(result.folders.map(row=>[row.path,row.available]));
    const choices=new Set([...result.available,...selected.keys()]);
    if(!choices.size){status.textContent="No approved related folders for this project.";return;}
    const group=add(form,"fieldset","");
    add(group,"legend","Approved workspace folders");
    const checks=[];
    for(const path of choices){
      const option=add(group,"div","");
      const label=add(option,"label","");
      const check=add(label,"input","");
      check.type="checkbox";check.value=path;check.checked=selected.has(path);
      add(label,"span",path+(selected.get(path)===false?" (saved folder unavailable)":""));
      checks.push(check);
    }
    const save=add(form,"button","Save related folders");
    save.type="button";
    save.onclick=async()=>{
      if(!current()||save.disabled)return;
      const folders=checks.filter(check=>check.checked).map(check=>check.value);
      if(folders.length>10){status.textContent="Choose at most ten related folders.";return;}
      if(!confirm("Save related folders for this project?"))return;
      save.disabled=open.disabled=true;
      try{
        const updated=await request("goal-browser",{action:"update_related_folders",
          project_scope:scope,expected:result.token,folders,confirm:true});
        if(current()){render(updated);status.textContent="Related folders saved.";}
      }catch(error){if(current())status.textContent=error.message;}
      finally{if(current())open.disabled=false;}
    };
    status.textContent="Choose related folders from the owner's approved workspace roots.";
  }
  open.onclick=async()=>{
    if(!current()||open.disabled)return;
    open.disabled=true;form.replaceChildren();
    try{
      const data=await request("goal-browser?related_folders="+encodeURIComponent(scope));
      if(current())render(data);
    }catch(error){if(current())status.textContent=error.message;}
    finally{if(current())open.disabled=false;}
  };
}
function renderProjectOverview(result) {
  const list=byId("project-overview-list");
  const status=byId("project-overview-status");
  list.replaceChildren();
  if(!Array.isArray(result?.projects)||result.projects.length>8)throw Error("Invalid project overview");
  let count=0;
  const ids=new Set(),scopes=new Set();
  // Validate the bounded projection in full before displaying any entries.
  for(const project of result.projects){
    if(!/^g-p-[0-9a-f]{32}$/.test(project?.project_scope||"")||
      scopes.has(project.project_scope)||!Array.isArray(project.groups)||!project.groups.length||project.groups.length>24||
      (project.catalog_token!==undefined&&!/^[0-9a-f]{64}$/.test(project.catalog_token)))
      throw Error("Invalid project overview");
    scopes.add(project.project_scope);
    const names=new Set();
    for(const group of project.groups){
      if(!group||(group.group!==null&&(typeof group.group!=="string"||!group.group||[...group.group].length>60))||
        names.has(group.group)||!Array.isArray(group.chats)||
        (group.group===null&&!group.chats.length)||group.chats.length>8)
        throw Error("Invalid project overview");
      names.add(group.group);
      for(const row of group.chats){
        if(++count>8||!row||!/^[0-9a-f]{32}$/.test(row.goal_id||"")||ids.has(row.goal_id)||
          typeof row.description!=="string"||[...row.description].length>256||
          !["stopped","uncertain","exhausted","paused","prepared","armed"].includes(row.status))
          throw Error("Invalid project overview");
        ids.add(row.goal_id);
      }
    }
  }
  for(const project of result.projects){
    const projectRow=add(list,"li","");
    add(projectRow,"h3","Project "+project.project_scope);
    if(!remote&&project.related_folders_supported===true)addRelatedFolderControls(projectRow,project.project_scope);
    if(!remote&&/^[0-9a-f]{64}$/.test(project.catalog_token||"")){
      const editor=add(projectRow,"section","");
      const nameLabel=add(editor,"label","New group name ");
      const name=add(nameLabel,"input","");
      name.type="text";name.maxLength=120;
      const create=add(editor,"button","Create group");create.type="button";
      const groupLabel=add(editor,"label","Existing group ");
      const select=add(groupLabel,"select","");
      for(const entry of project.groups){
        if(entry.group===null)continue;
        const option=add(select,"option",entry.group);option.value=entry.group;
      }
      const rename=add(editor,"button","Rename group");rename.type="button";
      const remove=add(editor,"button","Delete group");remove.type="button";
      const selected=()=>project.groups.some(g=>g.group!==null&&g.group===select.value);
      const validName=()=>{
        const value=String(name.value||"").trim();
        if(!value||[...value].length>60||/[\x00-\x1f\x7f-\x9f]/.test(value)){
          status.textContent="Enter a valid group name of 1–60 characters.";return null;
        }
        return value;
      };
      create.onclick=()=>{const value=validName();if(value)void mutateProjectCatalog(project,{kind:"create",name:value});};
      rename.onclick=()=>{const value=validName();if(value&&selected())void mutateProjectCatalog(project,{kind:"rename",group:select.value,name:value});};
      remove.onclick=()=>{if(selected())void mutateProjectCatalog(project,{kind:"delete",group:select.value});};
      rename.disabled=remove.disabled=!project.groups.some(g=>g.group!==null);
    }
    const groups=add(projectRow,"ul","");
    for(const group of project.groups){
      const groupRow=add(groups,"li","");
      add(groupRow,"h4",group.group===null?"Ungrouped":group.group);
      if(!group.chats.length)add(groupRow,"p","Empty group");
      const chats=add(groupRow,"ul","");
      for(const row of group.chats){
        const item=add(chats,"li","");
        const button=add(item,"button",row.description);
        button.type="button";
        button.onclick=()=>showGoal(row.goal_id).catch(goalError);
        add(item,"span"," · "+row.status);
      }
    }
  }
  status.textContent=count?count+" retained project enrollments. Refresh to inspect current membership.":"No retained project enrollments.";
}
async function inspectProjectOverview() {
  if(remote)return;
  const refresh=byId("project-overview-refresh");
  if(refresh.disabled||refresh.hidden)return;
  const generation=++projectOverviewGeneration;
  refresh.disabled=true;
  byId("project-overview").hidden=false;
  byId("project-overview-list").replaceChildren();
  byId("project-overview-status").textContent="Inspecting project groups…";
  try{
    const result=await request("goal-browser?view=organization");
    if(generation===projectOverviewGeneration)renderProjectOverview(result);
  }catch(error){
    if(generation===projectOverviewGeneration)byId("project-overview-status").textContent=error.message;
  }finally{
    if(generation===projectOverviewGeneration)refresh.disabled=false;
  }
}
async function loadGoals(cursor) {
  const generation = ++goalGeneration;
  const page = await request("goals" + (cursor ? "?cursor=" + encodeURIComponent(cursor) : ""));
  if (generation !== goalGeneration) return;
  goalPage = cursor;
  nextGoalPage = page.next_cursor;
  byId("goals-next").hidden = !nextGoalPage;
  byId("project-overview-refresh").hidden = remote;
  const list = byId("goals-list");
  list.replaceChildren();
  const retention = page.retention;
  byId("goal-message").textContent = retention
    ? `${page.goals.length ? "" : "No goals. "}${retention.used} of ${retention.capacity} slots used · ${retention.terminal} terminal · Keeps ${retention.keep} recent terminal goals and archives older eligible goals`
    : page.goals.length ? "" : "No goals.";
  for (const goal of page.goals) {
    const item = add(list, "li", "");
    const button = add(item, "button", goal.description);
    if (goal.id === goalSelection) button.setAttribute("aria-current", "true");
    button.type = "button";
    button.onclick = () => showGoal(goal.id).catch(goalError);
    add(item, "span", " " + goalDisplayState(goal) + " · " + goal.completed_milestones + "/" + goal.milestones + " milestones"
      + (goal.iterations ? " · " + goal.iterations + " iterations" : ""));
  }
  await refreshGoalAutonomy();
  if (goalSelection) await showGoal(goalSelection);
}
function goalItems(parent, title, values, render) {
  if (!values?.length) return;
  add(parent, "h3", title);
  renderGoalItems(parent, values, render);
}
function renderGoalItems(parent, values, render) {
  const list = add(parent, "ul", "");
  for (const item of values) render(add(list, "li", ""), item);
}
function renderMilestone(row, task) {
  row.textContent = (task.completed ? "Completed · " : "") + task.description;
  if (task.subtasks?.length) renderGoalItems(row, task.subtasks, renderMilestone);
}
// Only show the durable orchestration fields needed by the local operator.
// Dispatching is an intent, not proof that a process is currently running.
// Never display claim tokens, credential bindings, nonces or request keys.
function renderGoalOrchestration(parent, goal) {
  const workers = goal.workers?.offers;
  const review = goal.review;
  const continuation = goal.execution?.active?.continuation;
  if (continuation) {
    add(parent, "h3", "Continuation");
    add(parent, "p", "Generation " + continuation.generation + " · " + continuation.phase);
    if (continuation.phase === "uncertain") {
      add(parent, "p", "Outcome uncertain. Reconcile or explicitly abandon locally; do not replay automatically.");
    }
  }
  if (goal.require_review) {
    add(parent, "h3", "Independent review");
    if (!review) {
      add(parent, "p", "Required · awaiting local operator preparation");
    } else {
      const status = review.proof ? "Accepted by operator" :
        review.dispatching ? "Dispatch recorded · awaiting verified evidence and operator acceptance" :
        "Prepared · awaiting reviewer dispatch";
      add(parent, "p", status);
      add(parent, "p", "Reviewer: " + review.reviewer + " · Profile: " + review.profile.name);
      add(parent, "p", "Pinned commit: " + review.commit);
      add(parent, "p", "Pinned tree: " + review.tree);
      add(parent, "p", "Expected stdout SHA-256: " + review.expected_stdout_sha256);
      if (review.proof) {
        add(parent, "p", "Accepted job: " + review.proof.job_id);
        add(parent, "p", "Receipt SHA-256: " + review.proof.receipt_sha256);
      }
    }
  }
  if (workers?.length) {
    const active = workers.filter(offer =>
      ["offered", "claimed", "dispatching"].includes(offer.phase)).length;
    add(parent, "h3", "Worker inbox · " + active + " active offers");
    add(parent, "p", "Durable offer phases, not live process status. Admitted jobs retain their own lifecycle.");
    renderGoalItems(parent, workers, (row, offer) => {
      row.textContent = "#" + offer.sequence + " · " + offer.worker + " · " + offer.phase;
      add(row, "p", offer.message);
      if (offer.operation) {
        add(row, "p", "Scoped profile: " + offer.operation.profile.name +
          " · Commit: " + offer.operation.commit);
      } else {
        add(row, "p", "Context only · no job admission");
      }
      if (offer.result) add(row, "p", "Reported result: " + offer.result);
      if (offer.proof) {
        add(row, "p", "Acknowledged job: " + offer.proof.job_id);
        add(row, "p", "Receipt SHA-256: " + offer.proof.receipt_sha256);
      }
    });
  }
}
function goalDisplayState(goal) {
  const continuation = goal.client_continuation;
  if (continuation?.driver === "client" && !["completed","cancelled","failed","paused","blocked"].includes(goal.state)) {
    return "Client-driven · " + continuation.status.replaceAll("_", " ");
  }
  return goal.live_state || goal.state;
}
function renderClientContinuation(parent, goal) {
  const continuation = goal.client_continuation;
  if (continuation?.driver !== "client" || ["completed","failed","cancelled"].includes(goal.state)) return;
  const section = add(parent, "section", "");
  add(section, "h3", "Continue in ChatGPT");
  add(section, "p", "ChatGPT supplies reasoning through the connected MCP tools. Veyl cannot start a model turn.");
  add(section, "p", continuation.next_action);
  const brief = add(section, "textarea", "");
  brief.readOnly = true;
  brief.rows = 4;
  brief.value = "Resume Veyl goal " + goal.id + " via the existing authorized MCP connection. Call goal_get and goal_next, inspect linked jobs before retrying, use applicable project context and skills, keep working within the approved scope, and persist progress with a handoff. Respect pause, cancellation, review gates and provider limits. Stop only when verified complete or genuinely blocked.";
  const button = add(section, "button", "Select resume prompt");
  button.type = "button";
  button.onclick = () => { brief.focus(); brief.select(); };
  add(section, "p", "Copy into ChatGPT or Work. The prompt contains the goal ID, not your private checkpoint or credentials.");
}
function renderSessionSummary(parent, goal) {
  if(remote)return;
  const section=add(parent,"section","");
  add(section,"h3","Session history");
  add(section,"p","Inspect one consistent snapshot of retained goal, browser, worker and native execution records. This is not a transcript or a live job receipt verification.");
  const status=add(section,"p","No session snapshot loaded.");
  status.setAttribute("role","status");
  const button=add(section,"button","Inspect session history");button.type="button";
  const timeline=add(section,"button","Show chronological events");timeline.type="button";
  const transcript = add(section, "button", "Read saved visible turns");
  transcript.type = "button";
  const transcriptResult = add(section, "section", "");
  transcript.onclick = async () => {
    const path = "goal-session/transcript?goal_id=" + encodeURIComponent(goal.id);
    transcript.disabled = true;
    transcriptResult.replaceChildren();
    try {
      const view = await request(path);
      if (view?.goal_id !== goal.id || !Array.isArray(view.turns) || view.turns.length > 16
          || typeof view.sequence !== "string" || !/^[0-9]{1,20}$/.test(view.sequence)) {
        throw Error("Invalid transcript response");
      }
      if (view.turns.length === 0) {
        add(transcriptResult, "p", "No saved visible turns.");
        return;
      }
      for (const turn of view.turns) {
        if (turn?.source !== "chatgpt_visible_turn" || !Number.isSafeInteger(turn.captured_at)
            || typeof turn.user_text !== "string" || turn.user_text.length > 1536
            || typeof turn.assistant_text !== "string" || turn.assistant_text.length > 1536) {
          throw Error("Invalid transcript entry");
        }
        add(transcriptResult, "h4", new Date(turn.captured_at * 1000).toLocaleString());
        add(transcriptResult, "p", "User");
        add(transcriptResult, "pre", turn.user_text);
        add(transcriptResult, "p", "Assistant");
        add(transcriptResult, "pre", turn.assistant_text);
      }
      const clear = add(transcriptResult, "button", "Clear this goal’s saved turns");
      clear.type = "button";
      clear.onclick = async () => {
        if (!confirm("Clear all saved visible turns for this goal?")) return;
        clear.disabled = true;
        try {
          await request(path, {confirm:true, sequence:view.sequence});
          transcriptResult.replaceChildren();
          add(transcriptResult, "p", "Saved turns cleared.");
        } catch (error) {
          add(transcriptResult, "p", error.message || "Unable to clear saved turns.");
          clear.disabled = false;
        }
      };
    } catch (error) {
      transcriptResult.replaceChildren();
      add(transcriptResult, "p", error.message || "Saved turns unavailable.");
    } finally {
      transcript.disabled = false;
    }
  };
  const result=add(section,"section","");
  let pending=false;
  const decimal=value=>typeof value==="string"&&/^(0|[1-9][0-9]{0,19})$/.test(value)&&BigInt(value)<=18446744073709551615n;
  const count=value=>Number.isSafeInteger(value)&&value>=0;
  const rows=(value,total)=>Array.isArray(value)&&value.length<=16&&count(total)&&value.length<=total;
  const timestamp=value=>Number.isSafeInteger(value)&&value>0;
  const jobId=value=>value===null||typeof value==="string"&&/^[a-f0-9]{32}$/.test(value);
  const bounded=value=>typeof value==="string"&&value.length<=256;
  const phase=value=>value===null||bounded(value);
  const state=value=>["pending","running","paused","blocked","completed","failed","cancelled"].includes(value);
  const enrollment=row=>row&&decimal(row.revision)&&bounded(row.status)&&count(row.remaining)&&row.remaining<=32&&
    (row.project_scope===null||bounded(row.project_scope))&&typeof row.generation_held==="boolean";
  button.onclick=async()=>{
    if(pending)return;
    pending=true;button.disabled=true;timeline.disabled=true;result.replaceChildren();
    status.textContent="Reading session history…";
    try{
      const view=await request("goal-session?goal_id="+encodeURIComponent(goal.id));
      if(!view||view.goal_id!==goal.id||!decimal(view.revision)||!state(view.state)||
        !timestamp(view.created_at)||!timestamp(view.updated_at))throw Error("Invalid session snapshot");
      const c=view.checkpoints,j=view.linked_jobs,n=view.native,w=view.workers,b=view.browser;
      if(!c||!j||!n||!w||!b||!rows(c.recent,c.total)||!rows(j.recent,j.total)||
        !rows(n.recent,n.total)||!rows(w.recent,w.retained)||!rows(b.archived_recent,b.archived_retained)||
        !decimal(w.high_watermark)||!count(w.active)||w.active>w.retained||
        typeof n.managed!=="boolean"||typeof n.awaiting_answer!=="boolean"||
        !(b.current===null||enrollment(b.current))||
        b.archived_recent.some(row=>!enrollment(row))||
        c.recent.some(row=>!count(row?.index)||row.index===0||!timestamp(row.at))||
        j.recent.some(row=>!row||!jobId(row.job_id)||row.job_id===null||typeof row.has_retained_receipt!=="boolean")||
        n.recent.some(row=>!row||!count(row.number)||!timestamp(row.started_at)||!timestamp(row.ended_at)||
          !jobId(row.job_id)||!phase(row.phase)||!bounded(row.outcome))||
        !(n.active===null||(n.active&&count(n.active.number)&&timestamp(n.active.started_at)&&jobId(n.active.job_id)&&phase(n.active.phase)))||
        w.recent.some(row=>!row||!decimal(row.sequence)||!bounded(row.worker)||!bounded(row.phase)||
          !(row.follow_up_of===null||decimal(row.follow_up_of))||
          typeof row.has_profile!=="boolean"||typeof row.has_retained_proof!=="boolean"))
        throw Error("Invalid retained session records");
      const events=b.events;
      if(!events||events.goal_id!==goal.id||!decimal(events.next_after)||!decimal(events.high_watermark)||
        typeof events.history_gap!=="boolean"||typeof events.has_more!=="boolean"||
        !Array.isArray(events.events)||events.events.length>16)throw Error("Invalid session event page");
      let previous=0n;
      for(const row of events.events){
        if(!row||row.goal!==goal.id||!decimal(row.sequence)||BigInt(row.sequence)<=previous||
          BigInt(row.sequence)>BigInt(events.next_after)||!timestamp(row.at)||!bounded(row.kind))
          throw Error("Invalid session event row");
        previous=BigInt(row.sequence);
      }
      const group=(heading,lines)=>{
        add(result,"h4",heading);
        const list=add(result,"ul","");
        for(const line of lines)add(list,"li",line);
        if(!lines.length)add(list,"li","No retained records");
      };
      const date=at=>new Date(at*1000).toLocaleString();
      status.textContent="Goal revision "+view.revision+" · "+view.state+" · updated "+date(view.updated_at)+". Refresh explicitly for current state.";
      group("Native iterations ("+n.total+")",[
        ...(n.active?["Active iteration #"+n.active.number+" · "+(n.active.phase||"running")]:[]),
        ...n.recent.map(row=>"#"+row.number+" · "+row.outcome+" · "+date(row.ended_at)+(row.job_id?" · job "+row.job_id:""))]);
      if(n.awaiting_answer)add(result,"p","Native execution awaits operator input.");
      group("Worker assignments ("+w.retained+" retained)",w.recent.map(row=>
        "#"+row.sequence+" · "+row.worker+" · "+row.phase+(row.follow_up_of?" · follows #"+row.follow_up_of:"")));
      group("Browser enrollments",[
        ...(b.current?["Current: "+b.current.status+" · "+b.current.remaining+" turns left"]:[]),
        ...b.archived_recent.map(row=>"Archived: "+row.status+" · "+row.remaining+" turns left")]);
      group("Retained browser transitions",events.events.map(row=>"#"+row.sequence+" · "+row.kind.replaceAll("_"," ")+" · "+date(row.at)));
      if(events.history_gap||events.has_more)add(result,"p","History is partial. Use browser event replay for cursor-based navigation.");
      group("Linked jobs ("+j.total+")",j.recent.map(row=>row.job_id+(row.has_retained_receipt?" · retained receipt summary":" · no retained receipt summary")));
      group("Goal checkpoints ("+c.total+")",c.recent.map(row=>"#"+row.index+" · "+date(row.at)));
    }catch(error){result.replaceChildren();status.textContent=error.message||"Session history unavailable.";}
    finally{pending=false;button.disabled=false;timeline.disabled=false;}
  };
  timeline.onclick=async()=>{
    if(pending)return;
    pending=true;button.disabled=true;timeline.disabled=true;result.replaceChildren();
    status.textContent="Reading chronological events…";
    try{
      const view=await request("goal-session/timeline?goal_id="+encodeURIComponent(goal.id));
      if(view?.goal_id!==goal.id||typeof view.older_retained!=="boolean"||
        !Array.isArray(view.events)||view.events.length>32||
        view.events.some((row,i)=>!row||!timestamp(row.at)||
          i>0&&row.at<view.events[i-1].at||!decimal(row.sequence)||
          !["goal","checkpoint","native","browser"].includes(row.source)||!bounded(row.kind)))
        throw Error("Invalid session timeline");
      const list=add(result,"ol","");
      for(const row of view.events)add(list,"li",new Date(row.at*1000).toLocaleString()+
        " · "+row.source+" · "+row.kind.replaceAll("_"," "));
      status.textContent=view.older_retained?"Showing the latest 32 events.":"Showing timestamped goal, checkpoint, native and browser events.";
    }catch(error){result.replaceChildren();status.textContent=error.message||"Session timeline unavailable.";}
    finally{pending=false;button.disabled=false;timeline.disabled=false;}
  };
}

function renderBrowserControls(parent, goal) {
  if (remote || goal.client_continuation?.driver !== "client") return;
  const section = add(parent, "section", "");
  add(section, "h3", "Browser continuation");
  add(section, "p", "Use the Veyl Goal Companion extension in your existing authorized ChatGPT session. No separate model API key.");
  const status = add(section, "p", "Inspect the current enrollment.");
  status.setAttribute("role", "status");
  const ticket = add(section, "input", "");
  ticket.readOnly = true;
  ticket.hidden = true;
  ticket.setAttribute("aria-label", "Prepared goal ticket");
  const refresh = add(section, "button", "Inspect browser status");
  refresh.type = "button";
  const pause = add(section,"button","Pause browser continuation");pause.type="button";
  const resume = add(section,"button","Resume paused continuation");resume.type="button";
  const stop = add(section, "button", "Stop browser continuation");
  stop.type = "button";
  const release=add(section,"button","Reconcile generation slot");release.type="button";
  release.onclick=()=>{
    if(confirm("Confirm the provider has no active generation for this conversation. This frees capacity only; it does not replay or refund the reserved turn. Pause or stop first."))
      void perform(async()=>{await request("goal-browser",{action:"release_generation",goal_id:goal.id,confirm:true});return inspect();});
  };
  const recovery=add(section,"section","");
  add(recovery,"h4","Recovery and recent transitions");
  const reason=add(recovery,"p","Inspect browser status to see durable recovery information.");
  reason.setAttribute("role","status");
  const timeline=add(recovery,"ol","");
  const replay=add(recovery,"section","");
  add(replay,"h4","Retained browser event history");
  const replayStatus=add(replay,"p","Read a bounded page of durable browser transitions. No live polling.");
  replayStatus.setAttribute("role","status");
  const replayFirst=add(replay,"button","Read retained events");replayFirst.type="button";
  const replayNext=add(replay,"button","Read next event page");replayNext.type="button";replayNext.disabled=true;
  const replayList=add(replay,"ol","");
  let replayCursor=null,replayPending=false;
  const validCursor=value=>typeof value==="string"&&/^(0|[1-9][0-9]{0,19})$/.test(value)&&BigInt(value)<=18446744073709551615n;
  const readReplay=async after=>{
    if(replayPending||!validCursor(after))return;
    replayPending=true;replayFirst.disabled=true;replayNext.disabled=true;
    replayStatus.textContent="Reading retained events…";
    try{
      const page=await request("goal-browser?view=events&goal_id="+encodeURIComponent(goal.id)+"&after="+after+"&limit=16");
      if(!page||page.goal_id!==goal.id||!Array.isArray(page.events)||page.events.length>16||
         !validCursor(page.next_after)||!validCursor(page.high_watermark)||
         (page.retained_from!==null&&!validCursor(page.retained_from))||
         BigInt(page.next_after)<BigInt(after)||BigInt(page.high_watermark)<BigInt(page.next_after)||
         typeof page.has_more!=="boolean"||typeof page.history_gap!=="boolean")throw Error("Invalid event replay page");
      let previous=BigInt(after);
      for(const event of page.events){
        if(!event||event.goal!==goal.id||!validCursor(event.sequence)||BigInt(event.sequence)<=previous||
           BigInt(event.sequence)>BigInt(page.next_after)||!Number.isSafeInteger(event.at)||event.at<=0||
           typeof event.kind!=="string"||!Number.isInteger(event.remaining)||event.remaining<0||event.remaining>32||
           (event.park_reason!==undefined&&typeof event.park_reason!=="string"))throw Error("Invalid event replay page");
        previous=BigInt(event.sequence);
      }
      if(page.has_more&&(page.events.length!==16||previous!==BigInt(page.next_after)))throw Error("Invalid event replay cursor");
      replayList.replaceChildren();
      for(const event of page.events){
        add(replayList,"li","#"+event.sequence+" · "+new Date(event.at*1000).toLocaleString()+" · "+
          event.kind.replaceAll("_"," ")+(event.park_reason?": "+event.park_reason.replaceAll("_"," "):"")+" · "+event.remaining+" turns left");
      }
      replayCursor=page.next_after;
      replayStatus.textContent=(page.history_gap?"Older events have rolled out; history may be incomplete. ":"")+
        (page.events.length?page.events.length+" retained events. ":"No newer retained events. ")+
        (page.has_more?"More retained events available. ":"")+"Cursor "+replayCursor+".";
    }catch(error){replayCursor=null;replayList.replaceChildren();replayStatus.textContent=error.message||"Event replay unavailable. Read from beginning.";}
    finally{replayPending=false;replayFirst.disabled=false;replayNext.disabled=replayCursor===null;}
  };
  replayFirst.onclick=()=>readReplay("0");
  replayNext.onclick=()=>{if(replayCursor!==null)return readReplay(replayCursor);};
  const liveEvents=add(recovery,"section","");
  add(liveEvents,"h4","Live browser transitions");
  const liveStatus=add(liveEvents,"p","Open a live stream only when needed. Closing or leaving this goal stops the connection.");
  liveStatus.setAttribute("role","status");
  const startLive=add(liveEvents,"button","Follow live events");startLive.type="button";
  const stopLive=add(liveEvents,"button","Stop live events");stopLive.type="button";stopLive.disabled=true;
  const liveList=add(liveEvents,"ol","");
  let liveCursor=browserEventResume?.goal===goal.id?browserEventResume.cursor:"0",liveGap=false;
  const rememberCursor=cursor=>{
    liveCursor=cursor;
    browserEventResume={goal:goal.id,cursor};
  };
  startLive.onclick=()=>{
    if(typeof EventSource!=="function"||!validCursor(liveCursor)){
      liveStatus.textContent="Live events unavailable.";return;
    }
    closeBrowserEvents();
    if(liveCursor==="0"&&replayCursor!==null)rememberCursor(replayCursor);
    let source;
    try{
      source=new EventSource(api+"goal-browser/events/stream?goal_id="+encodeURIComponent(goal.id)+"&after="+liveCursor+"&limit=16");
    }catch(error){liveStatus.textContent=error.message||"Live events unavailable.";return;}
    startLive.disabled=true;stopLive.disabled=false;
    liveStatus.textContent="Connecting from cursor "+liveCursor+"…";
    browserEventStream={source,finish:message=>{
      liveStatus.textContent=message+" Resume from cursor "+liveCursor+".";
      startLive.disabled=false;stopLive.disabled=true;
    }};
    const current=()=>browserEventStream?.source===source;
    const fail=()=>{if(current())closeBrowserEvents("Invalid live event; disconnected.");};
    const decode=event=>{try{return JSON.parse(event.data);}catch{return null;}};
    const connected=()=>{liveStatus.textContent=(liveGap?"Earlier history may be incomplete. ":"")+"Live at cursor "+liveCursor+".";};
    source.addEventListener("browser_transition",event=>{
      if(!current())return;
      const row=decode(event);
      if(!row||row.goal!==goal.id||!validCursor(row.sequence)||event.lastEventId!==row.sequence||
         BigInt(row.sequence)<=BigInt(liveCursor)||!Number.isSafeInteger(row.at)||row.at<=0||
         typeof row.kind!=="string"||!Number.isInteger(row.remaining)||row.remaining<0||row.remaining>32||
         (row.park_reason!==undefined&&typeof row.park_reason!=="string")){fail();return;}
      rememberCursor(row.sequence);
      add(liveList,"li","#"+row.sequence+" · "+row.kind.replaceAll("_"," ")+" · "+row.remaining+" turns left");
      if(liveList.children.length>128)liveList.firstElementChild.remove();
      connected();
    });
    source.addEventListener("cursor",event=>{
      if(!current())return;
      const row=decode(event);
      if(!row||!validCursor(row.next_after)||!validCursor(row.high_watermark)||
        event.lastEventId!==row.next_after||BigInt(row.next_after)<BigInt(liveCursor)||
        BigInt(row.high_watermark)<BigInt(row.next_after)||typeof row.history_gap!=="boolean"||
        typeof row.has_more!=="boolean"){fail();return;}
      rememberCursor(row.next_after);
      liveGap=liveGap||row.history_gap;
      connected();
    });
    source.addEventListener("history_gap",event=>{
      if(!current())return;
      const row=decode(event);
      if(!row||!validCursor(row.retained_from)){fail();return;}
      liveGap=true;connected();
    });
    source.addEventListener("end",event=>{
      if(!current())return;
      const row=decode(event);
      closeBrowserEvents("Stream ended: "+(typeof row?.reason==="string"?row.reason:"unknown")+".");
    });
    // Explicit reconnect only: a revoked or unavailable session cannot
    // create an unbounded automatic EventSource retry loop.
    source.onerror=()=>{if(current())closeBrowserEvents("Live connection closed.");};
  };
  stopLive.onclick=()=>closeBrowserEvents();
  const organization = add(section,"section","");
  organization.hidden = true;
  add(organization,"h4","Local project group");
  const groupStatus=add(organization,"p","");
  groupStatus.setAttribute("role","status");
  const groupName=add(organization,"textarea","");
  groupName.rows=1;groupName.maxLength=120;groupName.setAttribute("aria-label","Project group name");
  const moveGroup=add(organization,"button","Move to group");
  const clearGroup=add(organization,"button","Remove from group");
  const undoGroup=add(organization,"button","Undo group change");
  for(const button of [moveGroup,clearGroup,undoGroup]){button.type="button";button.disabled=true;}
  let groupSnapshot=null;
  const describeGroup=result=>{
    const o=result?.organization;
    groupSnapshot=null;
    organization.hidden=true;
    for(const button of [moveGroup,clearGroup,undoGroup])button.disabled=true;
    if(!o||!/^g-p-[0-9a-f]{32}$/.test(result.project_scope||"")||
      !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(result.conversation||"")||
      !Number.isSafeInteger(o.revision)||o.revision<0||
      (o.group!==null&&typeof o.group!=="string")||typeof o.undo_available!=="boolean")return;
    organization.hidden=false;
    groupStatus.textContent=o.group===null?"Ungrouped":"Group: "+o.group;
    groupName.value=o.group||"";
    if(result.status==="uncertain")return;
    groupSnapshot={conversation:result.conversation,project_scope:result.project_scope,revision:o.revision};
    moveGroup.disabled=false;clearGroup.disabled=o.group===null;undoGroup.disabled=!o.undo_available;
  };
  const outbox=add(section,"section","");
  outbox.hidden=true;
  add(outbox,"h4","Queued operator input");
  const outboxStatus=add(outbox,"p","");
  outboxStatus.setAttribute("role","status");
  add(outbox,"p","Queued text is added to authorized turns in order. After a goal checkpoint, review the current goal and confirm the remaining inputs before they can be used.");
  const outboxText=add(outbox,"textarea","");
  outboxText.rows=3;outboxText.maxLength=2048;outboxText.setAttribute("aria-label","Next continuation input");
  const queueInput=add(outbox,"button","Append operator input");queueInput.type="button";
  const cancelInput=add(outbox,"button","Cancel next input");cancelInput.type="button";
  const confirmInputs=add(outbox,"button","Confirm remaining inputs");confirmInputs.type="button";
  let outboxSnapshot=null;
  const describeOutbox=result=>{
    outboxSnapshot=null;outbox.hidden=true;
    queueInput.disabled=true;cancelInput.disabled=true;confirmInputs.disabled=true;
    const row=result?.outbox;
    if(!row||!validCursor(row.revision)||!validCursor(row.goal_revision)||
      !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(row.conversation)||
      !["empty","queued","stale","reserved","delivered"].includes(row.phase)||
      !Number.isSafeInteger(row.bytes)||row.bytes<0||row.bytes>2048||
      !Number.isSafeInteger(row.pending_count)||row.pending_count<0||row.pending_count>8||
      typeof row.can_append!=="boolean"||typeof row.can_cancel!=="boolean"||
      typeof row.can_revalidate!=="boolean")return;
    outbox.hidden=false;
    outboxStatus.textContent=row.pending_count+" pending · "+row.phase+
      (row.bytes?" · "+row.bytes+" bytes":"");
    outboxSnapshot={conversation:row.conversation,revision:row.revision,goal_revision:row.goal_revision};
    queueInput.disabled=!row.can_append;cancelInput.disabled=!row.can_cancel;
    confirmInputs.disabled=!row.can_revalidate;
  };
  const changeInput=async change=>{
    if(pending||!outboxSnapshot)return;
    const prompts={
      append:"Append this text to the authorized turns for this conversation?",
      cancel:"Cancel the next unsent input?",
      revalidate:"Confirm the remaining queued inputs for the current goal revision?"
    };
    if(!confirm(prompts[change.kind]))return;
    const snapshot=outboxSnapshot;
    describeOutbox(null);
    await perform(async()=>{
      await request("goal-browser",{action:"outbox",goal_id:goal.id,...snapshot,change,confirm:true});
      if(change.kind==="append")outboxText.value="";
      return inspect();
    });
  };
  queueInput.onclick=()=>{
    if(queueInput.disabled)return;
    const text=String(outboxText.value||"");
    if(!text.trim()||new TextEncoder().encode(text).length>2048){
      outboxStatus.textContent="Enter 1–2048 UTF-8 bytes of input.";return;
    }
    return changeInput({kind:"append",text});
  };
  cancelInput.onclick=()=>{if(!cancelInput.disabled)return changeInput({kind:"cancel"});};
  confirmInputs.onclick=()=>{if(!confirmInputs.disabled)return changeInput({kind:"revalidate"});};
  const describe = result => {
    describeOutbox(result);
    describeGroup(result);
    const parts = [result.status.replaceAll("_", " ")];
    if (Number.isInteger(result.remaining)) parts.push("Remaining turns: " + result.remaining);
    if(result.generation_held)parts.push("Generation slot held");
    if(result.generation_waiting)parts.push("Waiting for generation slot");
    if (Number.isSafeInteger(result.deadline)) parts.push("Deadline: " + new Date(result.deadline * 1000).toLocaleString());
    if (result.conversation && result.status !== "prepared") parts.push("Conversation: " + result.conversation);
    if (result.status === "prepared") parts.push("Paste the ticket into Veyl Goal Companion and select Launch prepared goal.");
    status.textContent = parts.join(" · ");
    ticket.hidden = !result.ticket;
    ticket.value = result.ticket || "";
    timeline.replaceChildren();
    const view=result.recovery;
    if(!view){reason.textContent="No recorded recovery state.";return;}
    const parts2=[String(view.reason||"unknown").replaceAll("_"," ")];
    if(Number.isSafeInteger(view.age_seconds))parts2.push("Last transition "+view.age_seconds+" seconds ago");
    if(view.receipt_recovery_available)parts2.push("Open the enrolled tab and use Recover missing send receipt. Exact proof required; no resend.");
    if(view.last_reported_park)parts2.push("Last reported browser park: "+view.last_reported_park.replaceAll("_"," "));
    if(view.rotation_recovery_available)parts2.push("Open the actual destination tab and select Recover missing rotation receipt. Exact first message required; no resend.");
    if(view.history_truncated)parts2.push("Older diagnostic events have rolled out; receipts are retained separately.");
    reason.textContent=parts2.join(" · ");
    for(const event of (view.timeline||[]).slice().reverse()){
      add(timeline,"li",new Date(event.at*1000).toLocaleString()+" · "+event.kind.replaceAll("_"," ")+(event.park_reason?": "+event.park_reason.replaceAll("_"," "):"")+" · "+event.remaining+" turns left");
    }

  };
  let pending = false;
  const perform = async operation => {
    if (pending) return;
    pending = true;
    try { describe(await operation()); }
    catch (error) { status.textContent = error.message || "Browser control unavailable"; }
    finally { pending = false; }
  };
  const inspect = () => request("goal-browser?goal_id=" + encodeURIComponent(goal.id));
  const organize=change=>{
    if(pending||!groupSnapshot)return;
    if(!confirm("Change only this conversation's local project group? Provider project and continuation authority are unchanged."))return;
    const snapshot=groupSnapshot;
    describeGroup(null);
    void perform(async()=>{
      await request("goal-browser",{action:"organize",goal_id:goal.id,...snapshot,change,confirm:true});
      return inspect();
    });
  };
  moveGroup.onclick=()=>{
    const group=String(groupName.value||"").trim();
    if(!group||[...group].length>60||/[\x00-\x1f\x7f-\x9f]/.test(group)){
      groupStatus.textContent="Enter a valid group name of 1–60 characters.";return;
    }
    organize({kind:"move",group});
  };
  clearGroup.onclick=()=>organize({kind:"clear"});
  undoGroup.onclick=()=>organize({kind:"undo"});
  refresh.onclick = () => {describeGroup(null);return perform(inspect);};
  pause.onclick=()=>{
    if(confirm("Pause future browser turns? Already authorized sends and MCP jobs may finish."))
      void perform(async()=>{await request("goal-browser",{action:"pause",goal_id:goal.id,confirm:true});return inspect();});
  };
  resume.onclick=()=>{
    if(confirm("Resume the existing budget and deadline? Start the extension in the enrolled tab if parked."))
      void perform(async()=>{
        const result=await request("goal-browser",{action:"resume",goal_id:goal.id,confirm:true});
        if(result.status==="active_limit_reached"||result.status==="policy_changed"||result.status==="goal_not_actionable")return result;
        return inspect();
      });
  };

  stop.onclick = () => {
    if (confirm("Stop browser continuation for this goal? Existing MCP jobs are not cancelled."))
      void perform(async () => { await request("goal-browser", {action:"stop",goal_id:goal.id,confirm:true}); return inspect(); });
  };
  if (["completed","failed","cancelled","paused","blocked"].includes(goal.state)) return;
  const field = (label, type, value) => {
    const wrapper = add(section, "label", label + " ");
    const input = add(wrapper, "input", "");
    input.type = type; input.value = value;
    return input;
  };
  const conversation = field("Existing conversation URL or UUID", "text", "");
  const turns = field("Maximum continuation turns", "number", "8");
  turns.min = 1; turns.max = 32;
  const minutes = field("Time budget (minutes)", "number", "30");
  minutes.min = 1; minutes.max = 240;
  const compact = field("Rotate after turns (0 = off)", "number", "3");
  compact.min = 0; compact.max = 32;
  add(section,"p","Recognized project IDs can rotate only through a visible link to the same project. Otherwise set rotation to 0.");
  const enroll = action => {
    const n = Number(turns.value), seconds = Number(minutes.value)*60, rotation = Number(compact.value);
    if (!Number.isInteger(n) || n<1 || n>32 || !Number.isInteger(seconds) || seconds<60 || seconds>14400 || !Number.isInteger(rotation) || rotation<0 || rotation>32) {
      status.textContent = "Check the turn, time and rotation budgets."; return;
    }
    const body = {action,goal_id:goal.id,turns:n,seconds,compact_every:rotation || null,confirm:true};
    if (action==="arm") {
      const raw = conversation.value.trim();
      const match = raw.match(/^https:\/\/chatgpt\.com(?:\/g\/(g-[A-Za-z0-9_-]{1,160}))?\/c\/([0-9a-f-]+)\/?$/);
      const id = match ? match[2] : raw;
      if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(id)) {
        status.textContent = "Enter an existing ChatGPT conversation or project conversation URL, or UUID."; return;
      }
      if (match?.[1] && rotation !== 0 && !/^g-p-[0-9a-f]{32}(?:-[A-Za-z0-9_-]+)?$/.test(match[1])) {
        status.textContent = "Unrecognized project ID. Set rotation to 0 before enrolling."; return;
      }
      body.conversation = match?.[1] ? raw : id;
    }
    if (!confirm("Authorize this goal for up to " + n + " browser turns? Start or launch explicitly in the extension.")) return;
    void perform(async () => {
      await request("goal-browser",body);
      return inspect();
    });
  };
  const arm = add(section,"button","Enroll existing conversation");
  arm.type = "button"; arm.onclick = () => enroll("arm");
  const prepare = add(section,"button","Prepare fresh chat");
  prepare.type = "button"; prepare.onclick = () => enroll("prepare");
  add(section,"p","Existing sessions are never replaced automatically. Inspect and stop the previous enrollment before creating a new one.");
  const capacity=add(section,"p","Inspect global active-chat capacity.");capacity.setAttribute("role","status");
  const cap=field("Maximum active browser enrollments (1–8)","number","8");cap.min=1;cap.max=8;
  const inspectCap=add(section,"button","Inspect chat capacity");inspectCap.type="button";
  const setCap=add(section,"button","Set active-chat limit");setCap.type="button";setCap.disabled=true;
  const generation=field("Concurrent automatic generations (0 = off, 1–8)","number","0");
  generation.min=0;generation.max=8;
  const setGeneration=add(section,"button","Set generation limit");setGeneration.type="button";setGeneration.disabled=true;
  const showCap=result=>{capacity.textContent="Active: "+result.active+" / "+result.active_limit+
    " · Retained enrollments: "+result.enrolled+" / "+result.enrollment_limit+
    " · Generation slots: "+result.generations_held+" / "+(result.generation_limit||"off")+
    " · Waiting: "+result.generations_waiting;
    cap.value=String(result.active_limit);generation.value=String(result.generation_limit);setCap.disabled=false;setGeneration.disabled=false;};
  inspectCap.onclick=async()=>{try{showCap(await request("goal-browser"));}catch(error){capacity.textContent=error.message;}};
  setCap.onclick=async()=>{
    const n=Number(cap.value);
    if(!Number.isInteger(n)||n<1||n>8){capacity.textContent="Enter a limit of 1–8.";return;}
    if(!confirm("Set the shared active-enrollment limit to "+n+"?"))return;
    setCap.disabled=true;
    try{showCap(await request("goal-browser",{action:"set_capacity",active_limit:n,confirm:true}));}
    catch(error){capacity.textContent=error.message;setCap.disabled=false;}
  };
  setGeneration.onclick=async()=>{
    const n=Number(generation.value);
    if(!Number.isInteger(n)||n<0||n>8){capacity.textContent="Enter a limit of 0–8.";return;}
    if(!confirm("Set the limit for new automatic Veyl generations? Held slots cannot be disabled or silently discarded."))return;
    setGeneration.disabled=true;
    try{showCap(await request("goal-browser",{action:"set_generation_limit",generation_limit:n,confirm:true}));}
    catch(error){capacity.textContent=error.message;setGeneration.disabled=false;}
  };
  add(section,"p","Enable the generation queue before the first automatic send. It bounds Veyl-originated turns, not manual provider chats. Missing receipts retain their slot until reconciled. Waiting tabs must stay visible and may lose their queue position when idle.");


}
function renderWorkerControls(parent, goal) {
  if (remote || !["pending","running"].includes(goal.state)) return;
  const section=add(parent,"section","");
  add(section,"h3","Independent workers");
  add(section,"p","Offer a bounded task to an existing distinct Standard MCP client. No account creation, permission inheritance or automatic model launch.");
  const status=add(section,"p","Inspect eligible workers.");
  status.setAttribute("role","status");
  const refresh=add(section,"button","Find eligible workers");refresh.type="button";
  const worker=add(add(section,"label","Worker "),"select","");
  worker.setAttribute("aria-label","Worker identity");
  const message=add(add(section,"label","Task context "),"textarea","");
  message.maxLength=1024;message.rows=3;
  const profile=add(add(section,"label","Configured job profile (optional) "),"input","");
  profile.maxLength=128;profile.placeholder="Leave blank for context-only offer";
  const followUp=add(add(section,"label","Follow up acknowledged assignment (optional sequence) "),"input","");
  followUp.type="number";followUp.min="1";followUp.step="1";
  followUp.placeholder="Leave blank for an independent assignment";
  const submit=add(section,"button","Offer task");submit.type="button";submit.disabled=true;
  const offers=add(section,"ul","");
  offers.setAttribute("aria-label","Recent worker offers");
  const familySection=add(section,"section","");
  familySection.hidden=true;
  let pending=false,revision=null,catalogRevision=null;
  const inspect=()=>request("goal-worker?goal_id="+encodeURIComponent(goal.id));
  function setFamilyStatus(result) {
    familySection.replaceChildren();
    const catalog=result.families;
    catalogRevision=null;
    familySection.hidden=true;
    if(!catalog||!Number.isSafeInteger(catalog.revision)||catalog.revision<0||
       !Array.isArray(catalog.entries)||catalog.entries.length>16)return;
    catalogRevision=catalog.revision;
    familySection.hidden=false;
    add(familySection,"h4","Reusable worker families");
    add(familySection,"p","Reserve existing distinct Standard clients for this owner and workspace. Limits count active assignments across goals; no provider accounts or credentials are created.");
    const names=add(familySection,"ul","");
    const select=add(add(familySection,"label","Family "),"select","");
    const label=add(add(familySection,"label","Family name "),"input","");
    label.maxLength=120;
    const members=add(add(familySection,"label","Worker IDs (comma separated) "),"input","");
    members.maxLength=1056;
    const limit=add(add(familySection,"label","Concurrent assignments "),"input","");
    limit.type="number";limit.min="1";limit.max="3";limit.value="1";
    const save=add(familySection,"button","Save worker family");save.type="button";
    const remove=add(familySection,"button","Remove idle family");remove.type="button";
    const route=add(familySection,"button","Offer to idle family member");route.type="button";
    const rows=catalog.entries.filter(f=>typeof f?.name==="string"&&Array.isArray(f.members)&&
      Number.isSafeInteger(f.available)&&Number.isSafeInteger(f.active)&&Number.isSafeInteger(f.limit));
    for(const f of rows){
      add(names,"li",f.name+" · "+f.active+"/"+f.limit+" active · "+f.available+" available · "+f.members.join(", "));
      const option=add(select,"option",f.name);option.value=f.name;
    }
    const selected=()=>rows.find(f=>f.name===select.value);
    select.onchange=()=>{
      const f=selected();
      if(!f)return;
      label.value=f.name;members.value=f.members.join(", ");limit.value=String(f.limit);
      remove.disabled=f.active!==0;
      route.disabled=!result.available||f.available===0;
    };
    remove.disabled=!rows.length;
    route.disabled=!result.available||!rows.some(f=>f.available>0);
    const change=async payload=>{
      if(pending||!Number.isSafeInteger(catalogRevision)||!Number.isSafeInteger(revision))return;
      if(!confirm("Confirm local worker family change? Existing client grants will not change."))return;
      pending=true;save.disabled=true;remove.disabled=true;route.disabled=true;submit.disabled=true;
      try{
        await request("goal-worker",{action:"family_change",goal_id:goal.id,catalog_revision:catalogRevision,
          change:payload,confirm:true});
        setStatus(await inspect());
      }catch(error){revision=null;catalogRevision=null;status.textContent=error.message||"Family change failed. Inspect again.";}
      finally{pending=false;}
    };
    save.onclick=()=>{
      const name=label.value.trim(),ids=members.value.split(",").map(x=>x.trim()),capacity=Number(limit.value);
      if(!name||[...name].length>60||ids.length>8||ids.some(id=>!id||id.length>128)||
         new Set(ids).size!==ids.length||!Number.isSafeInteger(capacity)||capacity<1||capacity>Math.min(3,ids.length)){
        status.textContent="Enter a name, distinct eligible worker IDs, and a valid limit (1–3).";return;
      }
      return change({kind:"set",name,members:ids,limit:capacity});
    };
    remove.onclick=()=>{
      const f=selected();
      if(f&&f.active===0)return change({kind:"remove",name:f.name});
    };
    route.onclick=async()=>{
      if(pending||!Number.isSafeInteger(catalogRevision)||!Number.isSafeInteger(revision))return;
      const f=selected(),context=message.value.trim(),selectedProfile=profile.value.trim();
      if(!result.available||!f||f.available===0||!context||context.length>1024||followUp.value.trim()){
        status.textContent="Select an available family and enter task context. Use direct worker offers for explicit follow-ups.";return;
      }
      if(!confirm("Offer one task to an idle eligible member of "+f.name+" using its existing grants?"))return;
      pending=true;route.disabled=true;submit.disabled=true;
      try{
        const offered=await request("goal-worker",{action:"family_offer",goal_id:goal.id,revision,
          family:f.name,catalog_revision:catalogRevision,message:context,profile:selectedProfile||null,confirm:true});
        message.value="";
        setStatus(await inspect());
        status.textContent="Offer #"+offered.sequence+" created for "+offered.worker+". "+status.textContent;
      }catch(error){revision=null;catalogRevision=null;status.textContent=error.message||"Family offer failed. Inspect again.";}
      finally{pending=false;}
    };
  }
  const setStatus=result=>{
    revision=result.revision;
    worker.replaceChildren();
    for(const item of result.workers||[]){
      const option=add(worker,"option",item.id);option.value=item.id;
    }
    submit.disabled=!result.available||!(result.workers||[]).length;
    status.textContent=result.available
      ? "Remaining worker slots: "+result.capacity+". "+((result.workers||[]).length?"Select a distinct worker.":"No eligible unused worker.")
      : "Goal unavailable for new worker offers.";
    setFamilyStatus(result);
    offers.replaceChildren();
    for(const offer of result.offers||[]){
      const item=add(offers,"li","#"+offer.sequence+" · "+offer.worker+" · "+offer.phase+(Number.isSafeInteger(offer.follow_up_of)?" · follows #"+offer.follow_up_of:"")+" ");
      if(offer.phase!=="offered"&&offer.phase!=="claimed")continue;
      const cancel=add(item,"button","Cancel offer #"+offer.sequence);
      cancel.type="button";
      cancel.onclick=async()=>{
        if(pending||!Number.isSafeInteger(revision))return;
        if(!confirm("Cancel offer #"+offer.sequence+" to "+offer.worker+"?"))return;
        pending=true;cancel.disabled=true;submit.disabled=true;
        try{
          await request("goal-worker",{action:"cancel",goal_id:goal.id,revision,
            sequence:offer.sequence,confirm:true});
          setStatus(await inspect());
          status.textContent="Offer #"+offer.sequence+" cancelled. "+status.textContent;
        }catch(error){revision=null;status.textContent=error.message||"Cancellation unavailable. Inspect again.";}
        finally{pending=false;}
      };
    }
  };
  refresh.onclick=async()=>{
    if(pending)return;
    pending=true;submit.disabled=true;
    try{setStatus(await inspect());}
    catch(error){revision=null;status.textContent=error.message||"Worker discovery unavailable";}
    finally{pending=false;}
  };
  submit.onclick=async()=>{
    if(pending||submit.disabled||!Number.isSafeInteger(revision))return;
    const context=message.value.trim(),name=worker.value,selectedProfile=profile.value.trim();
    if(!name||!context||context.length>1024){status.textContent="Select a worker and enter task context.";return;}
    const prior=followUp.value.trim();
    const sequence=prior===""?null:Number(prior);
    if(prior!==""&&(!/^[1-9][0-9]*$/.test(prior)||!Number.isSafeInteger(sequence))){
      status.textContent="Enter a valid acknowledged assignment sequence.";return;
    }
    if(!confirm("Offer this task to "+name+(sequence===null?"":" as a follow-up to #"+sequence)+" using its own existing grants?"))return;
    pending=true;submit.disabled=true;
    try{
      const result=await request("goal-worker",{action:"offer",goal_id:goal.id,revision,
        worker:name,message:context,profile:selectedProfile||null,...(sequence===null?{}:{follow_up_of:sequence}),confirm:true});
      status.textContent="Offer #"+result.sequence+" created for "+result.worker+
        ". The authenticated worker can call worker_inbox with action next.";
      message.value="";followUp.value="";revision=null;
    }catch(error){status.textContent=error.message||"Worker offer failed; inspect again.";}
    finally{pending=false;}
  };
}
function renderGoalSchedule(parent, id) {
  if(remote)return;
  const controls=add(parent,"section","");
  const inspect=add(controls,"button","Inspect schedule");
  inspect.type="button";
  const status=add(controls,"p","");
  status.setAttribute("role","status");
  const cancel=add(controls,"button","Cancel pending schedule");
  cancel.type="button";
  cancel.hidden=true;
  let token;
  function render(schedule) {
    token=undefined;
    cancel.hidden=true;
    if(schedule?.scheduled===false){status.textContent="No schedule.";return;}
    if(schedule?.scheduled!==true||
      !["pending","claimed","finished","held","missed","cancelled"].includes(schedule.state)||
      !Number.isSafeInteger(schedule.at)||schedule.at<1)throw Error("Invalid schedule status");
    status.textContent=schedule.state+" · "+new Date(schedule.at*1000).toLocaleString();
    if(["pending","claimed"].includes(schedule.state)&&schedule.recurrence?.remaining)
      status.textContent+=" · "+schedule.recurrence.remaining+" occurrences remaining";
    if(schedule.state==="pending"&&/^[0-9a-f]{64}$/.test(schedule.token||"")){
      token=schedule.token;cancel.hidden=false;
    }
  }
  async function load(action) {
    if(!controls.isConnected||inspect.disabled)return;
    if(action==="cancel"&&(!token||!confirm("Cancel this pending schedule?")))return;
    inspect.disabled=cancel.disabled=true;
    try{
      const snapshot=action==="cancel"?
        await request("goal-schedule",{action,goal_id:id,expected:token,confirm:true}):
        await request("goal-schedule?goal_id="+encodeURIComponent(id));
      if(controls.isConnected)render(snapshot);
    }catch(error){
      if(controls.isConnected){
        token=undefined;cancel.hidden=true;status.textContent=error.message;
      }
    }finally{inspect.disabled=cancel.disabled=false;}
  }
  inspect.onclick=()=>load("inspect");
  cancel.onclick=()=>load("cancel");
}
async function showGoal(id, live = false) {
  const generation = ++goalGeneration;
  const goal = await request("goals?goal_id=" + encodeURIComponent(id));
  if (generation !== goalGeneration || live && activeTab !== "goals") return;
  const renderKey = JSON.stringify([goal.revision, goal.live_state, goal.controller, goal.continuation_hint, goal.client_continuation]);
  if (live && renderedGoalRevision === renderKey && goalSelection === id) return;
  if (live && byId("goal-detail").contains(document.activeElement)) return;
  renderedGoalRevision = renderKey;
  goalSelection = id;
  const detail = byId("goal-detail");
  closeBrowserEvents();
  detail.replaceChildren();
  add(detail, "h2", goal.description);
  const state = add(detail, "p", goalDisplayState(goal) + " · " + goal.owner + " · " + goal.workspace);
  state.className = "muted";
  if (goal.live_state && goal.live_state !== goal.state) {
    add(detail, "p", "Saved state: " + goal.state + " · Live state: " + goal.live_state);
  }
  renderClientContinuation(detail, goal);
  renderSessionSummary(detail, goal);
  renderBrowserControls(detail, goal);
  renderGoalSchedule(detail, id);
  if (goal.continuation_hint && goal.client_continuation?.driver !== "client") add(detail, "p", goal.continuation_hint);
  const execution = goal.execution;
  if (execution?.active) {
    add(detail, "p", (goal.live_state === "running" ? "Active iteration " : "Unreconciled iteration ") + execution.active.number
      + (execution.active.job_id ? " · Job " + execution.active.job_id.slice(0, 8) : " · No attached receipt"));
  }
  if (execution?.stop_reason) add(detail, "p", execution.stop_reason);
  if (execution?.human_request) {
    add(detail, "h3", "Operator question");
    add(detail, "p", execution.human_request.question);
    if (execution.human_request.answer !== null) add(detail, "p", "Answer: " + execution.human_request.answer);
  }
  if (execution?.budget && !execution.stop_reason) {
    add(detail, "p", "Budget through iteration " + execution.budget.through
      + " · deadline " + new Date(execution.budget.deadline * 1000).toLocaleString());
  }
  renderGoalOrchestration(detail, goal);
  renderWorkerControls(detail, goal);
  if (goal.progress) add(detail, "p", goal.progress);
  if (goal.active_task) {
    const find = tasks => {
      for (const task of tasks) {
        if (task.id === goal.active_task) return task.description;
        const nested = find(task.subtasks || []);
        if (nested) return nested;
      }
      return null;
    };
    add(detail, "p", "Current task · " + (find(goal.roadmap) || goal.active_task));
  }
  const actions = add(detail, "div", "");
  actions.className = "actions";
  if (!["completed", "failed", "cancelled"].includes(goal.state)) {
    const available = goal.state === "paused" || goal.state === "blocked" ? ["resume", "cancel"] : ["pause", "cancel"];
    for (const action of available) {
      const button = add(actions, "button", action[0].toUpperCase() + action.slice(1));
      button.type = "button";
      if (action === "resume" && (goal.blockers.length || execution?.active)) button.disabled = true;
      button.onclick = async () => {
        if (action === "cancel" && !window.confirm("Cancel this goal? Its active runner will stop. Other linked jobs keep their own lifecycle.")) return;
        button.disabled = true;
        try {
          await request("goals", {action, goal_id: id, revision: goal.revision, confirm: action === "cancel"});
          await loadGoals(goalPage);
        } catch (error) {
          goalError(error);
          button.disabled = false;
        }
      };
    }
  }
  renderAutonomyForm(detail, goal);
  goalItems(detail, "Acceptance criteria", goal.acceptance_criteria, (row, value) => {
    row.textContent = value.description;
    if (value.evidence) add(row, "p", value.evidence);
  });
  goalItems(detail, "Roadmap", goal.roadmap, renderMilestone);
  for (const [field, label] of [["blockers","Blockers"], ["evidence","Verification"], ["decisions","Decisions"], ["findings","Findings"]]) {
    goalItems(detail, label, goal[field], (row, value) => row.textContent = value);
  }
  goalItems(detail, "Iteration history", execution?.history?.slice().reverse(), (row, turn) => {
    const seconds = turn.ended_at - turn.started_at;
    row.textContent = "#" + turn.number + " · " + turn.outcome + " · " + seconds + " s · " + turn.detail;
    if (turn.continuation) {
      add(row, "p", "Generation " + turn.continuation.generation + " · " + turn.continuation.phase);
    }
  });
  goalItems(detail, "Jobs", goal.jobs, (row, job) => {
    const proof = goal.job_receipts?.[job];
    if (proof) {
      add(row, "p", "Captured receipt · " + proof.state +
        (proof.exit_code === null ? "" : " · exit " + proof.exit_code));
      add(row, "p", "Receipt SHA-256: " + proof.receipt_sha256);
      if (proof.stdout_sha256) add(row, "p", "Recorded stdout SHA-256: " + proof.stdout_sha256);
      if (proof.output_truncated) add(row, "p", "Output truncated");
      add(row, "p", "Recorded terminal metadata, not independent acceptance. Logs may have expired.");
    }
    const button = add(row, "button", "Logs for " + job.slice(0, 8));
    button.title = job;
    button.type = "button";
    const output = add(row, "pre", "");
    output.hidden = true;
    button.onclick = async () => {
      try {
        const logs = await request("goals?goal_id=" + encodeURIComponent(id) + "&job_id=" + encodeURIComponent(job));
        output.hidden = false;
        output.textContent = "stdout\n" + (logs.stdout || "") + "\nstderr\n" + (logs.stderr || "");
      } catch (error) { goalError(error); }
    };
  });
  goalItems(detail, "Checkpoints", goal.checkpoints.slice().reverse(), (row, value) => {
    const entry = add(row, "details", "");
    add(entry, "summary", new Date(value.at * 1000).toLocaleString() + " · " + value.handoff.next_action);
    add(entry, "pre", JSON.stringify(value.handoff, null, 2));
  });
}
byId("goals-refresh").onclick = () => loadGoals(goalPage).catch(goalError);
byId("goals-next").onclick = () => loadGoals(nextGoalPage).catch(goalError);
byId("project-overview-refresh").onclick = () => inspectProjectOverview();
