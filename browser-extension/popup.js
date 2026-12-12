const status=document.getElementById("status");
const origin="https://chatgpt.com/*";
const permissionStatus=document.getElementById("permission");
const updatePermission=async()=>{
  try{
    const granted=await chrome.permissions.contains({origins:[origin]});
    permissionStatus.textContent=granted?"Fresh-chat access granted.":"Fresh-chat access not granted; ordinary continuation only.";
  }catch{permissionStatus.textContent="Fresh-chat permission unavailable.";}
};
void updatePermission();
let busy=false;
function setBusy(value){
  busy=value;
  for(const id of ["start","fresh-start","pause","reconcile","recover-receipt","recover-rotation","safe-reload","provider-choices","collect-provider-views","pin-selection","capture-transcript","reopen","reopen-background","select-open-chat","select-open-chat-window","compact","launch","status-button","refresh-prepared"])
    document.getElementById(id).disabled=value;
}

function show(result){
  const parts=[result?.status||"No response. Inspect local browser status."];
  if(result?.local_status)parts.push("Local: "+result.local_status);
  if(result?.status==="goal_moved")parts.push("Goal moved to another conversation. Open the newer tab; this tab cannot send.");

  if([result?.status,result?.local_status].includes("project_home_unavailable"))
    parts.push("No unique visible same-project link or fresh-chat permission. No turn reserved.");
  if([result?.status,result?.local_status].includes("project_scope_changed"))
    parts.push("Project identity changed. Continuation stopped; inspect any reserved receipt.");
  if([result?.status,result?.local_status].includes("project_rotation_not_authorized"))
    parts.push("Enroll using the exact project conversation URL in the local Veyl dashboard.");
  if([result?.status,result?.local_status].includes("project_rotation_not_supported"))
    parts.push("Project chat retained. No turn reserved. Fresh-chat rotation is not supported inside projects.");
  if([result?.status,result?.local_status].includes("fresh_chat_permission_required"))
    parts.push("No turn reserved. Select Start + allow fresh chats and grant site access.");
  if([result?.status,result?.local_status].includes("bootstrap_permission_lost"))
    parts.push("Permission changed after reservation. Inspect before rearming.");
  if([result?.status,result?.local_status].includes("provider_selection_changed"))
    parts.push("Visible model or effort changed. Continuation parked. Review the selection and explicitly start again.");
  if([result?.status,result?.local_status].includes("provider_limit_visible"))
    parts.push("Visible provider limit. Continuation parked; no retry or quota bypass.");
  if(result?.observed_state)parts.push("Page: "+result.observed_state);
  if(result?.provider_surface){
    const provider=result.provider_surface;
    parts.push("Model: "+(provider.model||"not visible"));
    parts.push("Effort: "+(provider.effort||"not visible"));
    parts.push(provider.visible_limit_warning?"Provider limit warning — stop":"Provider quota: not exposed by this page");
  }
  if(result?.status==="reopen_requested")parts.push(result.background?
    "Opened beside your active tab. The conversation remains paused.":
    "Opened the requested conversation. It remains paused.");
  if(result?.status==="reopen_already_open")parts.push("This conversation is already open. Select its existing tab.");
  if(result?.status==="open_chat_selected")parts.push("Selected the existing paused chat. No reload or automatic continuation.");
  if(result?.status==="open_chat_selected_unfocused")parts.push("Selected the paused chat in its existing window. Window focus was not confirmed; switch to it manually.");
  if(result?.status==="open_chat_not_found")parts.push("No open matching conversation. Use Reopen if needed.");
  if(result?.status==="open_chat_ambiguous")parts.push("More than one matching tab. Select the correct tab yourself.");
  if(result?.status==="open_chat_other_window")parts.push("The matching chat is in another window. Use the explicit cross-window action.");
  if(result?.status==="open_chat_window_unavailable")parts.push("The target window is unavailable or minimized. Inspect it manually.");
  if(result?.status==="open_chat_route_changed")parts.push("Exact loaded route could not be verified. Inspect the existing tab.");
  if(result?.status==="reopen_already_pending")parts.push("A reopen request is already in progress.");
  if(result?.status==="reload_requested")parts.push("Reload requested. Enrollment remains paused; start explicitly after inspecting the page.");
  if(result?.status==="reload_requires_paused_receipt")parts.push("Pause the enrollment and reconcile all outstanding receipts and generation slots first.");
  if(result?.status==="reload_page_not_settled")parts.push("Reload refused: the page must be visible, settled, and have an empty draft and no alerts or uploads.");
  if(result?.status==="pause_before_reload")parts.push("Pause the controller and wait for its current operation before reloading.");
  if(result?.status==="provider_choices_unavailable")parts.push("Open the provider model picker in this chat to inspect visible choices.");
  if(result?.status==="open_picker_to_inspect")parts.push("Close this popup and open the provider model list within 15 seconds. Return here to inspect the captured choices.");
  if(result?.status==="open_picker_to_pin")parts.push("Close this popup and open the provider model list within 15 seconds to verify and save the current selection. Check Inspect status afterward.");
  if(result?.status==="picker_request_pending")parts.push("A previous picker request is still waiting. Open the model list or wait for the request to expire.");
  if(result?.status==="selection_requires_paused")parts.push("Pause this enrollment and settle any outstanding turn first.");
  if(result?.status==="selection_page_not_settled")parts.push("Close the picker and leave the visible chat settled with an empty composer.");
  if(result?.status==="selection_not_visible")parts.push("The current provider selection could not be read.");
  if(result?.status==="selection_conflict")parts.push("Another action changed the pin. Inspect and confirm again.");
  if(result?.status==="selection_pinned")parts.push("Selection saved. The goal remains paused.");
  if([result?.status,result?.local_status].includes("autonomy_disabled"))
    parts.push("The local operator disabled autonomous turns. Previously authorized sends can still be reconciled.");
  if([result?.status,result?.local_status].includes("autonomy_epoch_changed"))
    parts.push("This reservation belongs to a previous autonomy session. Inspect its receipt before rearming.");
  if(result?.status==="provider_collection_started")parts.push("Close this popup, browse the visible provider picker sections within 30 seconds, then return and select Collect picker views again to finish. No model is changed.");
  if(result?.status==="provider_views_collected")parts.push("Observed picker views only; not a complete account catalog.");
  if(Array.isArray(result?.provider_views)){
    for(const [index,view] of result.provider_views.slice(0,8).entries()){
      if(!Array.isArray(view))continue;
      parts.push("View "+(index+1));
      for(const option of view.slice(0,24)){
        if(typeof option?.label==="string"&&option.label.length<=80)
          parts.push(option.label+(option.selected?" (selected)":"")+(option.available?"":" (unavailable)"));
      }
    }
  }
  if(Array.isArray(result?.provider_choices)){
    for(const option of result.provider_choices.slice(0,24)){
      if(typeof option?.label==="string"&&option.label.length<=80)
        parts.push(option.label+(option.selected?" (selected)":"")+(option.available?"":" (unavailable)"));
    }
  }
  if(result?.selection){
    if(result.selection.model)parts.push("Pinned model: "+result.selection.model);
    if(result.selection.effort)parts.push("Pinned effort: "+result.selection.effort);
  }
  if(result?.status==="rotation_recovered")parts.push("Exact new-chat receipt recovered. Goal moved to this tab and remains paused. No prompt replayed.");
  if(result?.status==="receipt_recovered")parts.push("Exact visible receipt recovered. Continuation remains paused; no turn replayed.");
  if(result?.status==="receipt_not_proven")parts.push("No exact visible matching user turn. Nothing changed; do not resend automatically.");
  if(result?.status==="no_recoverable_receipt")parts.push("No authorized ordinary send to recover. Rotation receipts require separate review.");
  if(result?.status==="pause_before_recovery")parts.push("Pause and let the current controller finish before recovery.");
  if (result?.status === "transcript_captured") parts.push("Saved in this goal’s local transcript.");
  if(result?.generation_held)parts.push("Generation slot held until exact settled turn or local operator reconciliation.");
  if(result?.generation_waiting)parts.push("Waiting for a Veyl generation slot; no turn spent.");
  if(Number.isInteger(result?.queue_position))parts.push("Queue position: "+result.queue_position);
  if(result?.paused)parts.push("Paused. Budget and deadline are unchanged. An already authorized send may finish; inspect uncertain receipts.");
  if(result?.status==="active_limit_reached")parts.push("Active chat limit reached. Pause another enrollment before resuming.");
  if(Number.isInteger(result?.remaining))parts.push("Remaining continuations: "+result.remaining);
  if(Number.isSafeInteger(result?.deadline))parts.push("Deadline: "+new Date(result.deadline*1000).toLocaleString());
  status.textContent=parts.join("\n");
}
async function action(command,grant=false){
  if(busy&&command!=="stop")return;
  // Stop stays available while a launch or compact request is outstanding.
  const ownsBusy=command!=="stop";
  if(ownsBusy)setBusy(true);
  try{
    if(grant&&!await chrome.permissions.request({origins:[origin]})){show({status:"Fresh-chat access declined; no new action requested."});return;}
    if(grant)await updatePermission();
    const [tab]=await chrome.tabs.query({active:true,currentWindow:true});
    if(!tab?.id||!tab.url?.startsWith("https://chatgpt.com/"))throw Error("Select a ChatGPT conversation.");
    if(command==="stop"){
      const stopped=await chrome.runtime.sendMessage({type:"veyl-transfer-stop",tab:tab.id});
      if(stopped?.status!=="no_transfer"){show(stopped);return;}
    }
    await chrome.scripting.executeScript({target:{tabId:tab.id},files:["controller.js"]});
    show(await chrome.tabs.sendMessage(tab.id,{type:"veyl-control",command,...(command==="start"?{resume_paused:true}:command==="pin-selection"?{wait_for_picker:true}:{})}));
  }catch(e){status.textContent=String(e.message||e);}
  finally{if(ownsBusy)setBusy(false);void updatePermission();}
}
for(const [id,command,grant] of [["start","start",false],["fresh-start","start",true],["stop","stop",false],["pause","pause",false],["reconcile","reconcile",false],["recover-receipt","recover-receipt",false],["recover-rotation","recover-rotation",false],["compact","compact",true],["status-button","status",false]])
  document.getElementById(id).onclick=()=>action(command,grant);
document.getElementById("safe-reload").onclick=()=>{
  if(!busy&&confirm("Reload only this paused, settled chat? Veyl will not resume or resend automatically."))return action("safe-reload");
};
document.getElementById("provider-choices").onclick=()=>action("inspect-provider-picker");
document.getElementById("collect-provider-views").onclick=()=>action("collect-provider-views");
document.getElementById("pin-selection").onclick=()=>{
  if(!busy&&confirm("Save the currently visible provider model and effort for this paused goal?"))
    return action("pin-selection");
};
document.getElementById("capture-transcript").onclick = () => {
  if (!busy && confirm("Save the latest visible user and assistant text in this paused goal’s local transcript?")) {
    return action("capture-transcript");
  }
};
async function reopen(background,selectExisting=false,acrossWindows=false){
  if(busy)return;
  const url=document.getElementById("reopen-url").value.trim();
  if(!/^https:\/\/chatgpt\.com\/(?:g\/g-p-[0-9a-f]{32}(?:-[A-Za-z0-9_-]{1,124})?\/)?c\/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\/?$/.test(url)){
    show({status:"Enter the exact existing ChatGPT conversation URL."});return;
  }
  if(!confirm(selectExisting?(acrossWindows?"Focus the window containing this exact paused chat without reloading or resuming?":"Select this existing paused chat without reloading or resuming?"):"Open this paused conversation without sending or resuming?"))return;
  setBusy(true);
  try{
    if(!await chrome.permissions.request({origins:[origin]})){show({status:"ChatGPT access declined"});return;}
    const [tab]=await chrome.tabs.query({active:true,currentWindow:true});
    if(!tab?.id)throw Error("No selected browser window.");
    show(await chrome.runtime.sendMessage(selectExisting?{type:acrossWindows?"veyl-select-open-chat-window":"veyl-select-open-chat",url,tab:tab.id}:{type:"veyl-reopen",url,tab:tab.id,background}));
  }catch(e){status.textContent=String(e.message||e);}
  finally{setBusy(false);void updatePermission();}
}
document.getElementById("reopen").onclick=()=>reopen(false);
document.getElementById("reopen-background").onclick=()=>reopen(true);
document.getElementById("select-open-chat").onclick=()=>reopen(false,true);
document.getElementById("select-open-chat-window").onclick=()=>reopen(false,true,true);
document.getElementById("launch").onclick=async()=>{
  if(busy)return;
  setBusy(true);
  try{
    const ticket=document.getElementById("ticket").value.trim();
    if(!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(ticket))throw Error("Enter a prepared Veyl goal ticket or worker ticket.");
    if(!await chrome.permissions.request({origins:[origin]})){show({status:"Fresh chat permission declined"});return;}
    const [tab]=await chrome.tabs.query({active:true,currentWindow:true});
    if(!tab?.id)throw Error("No selected browser window.");
    show(await chrome.runtime.sendMessage({type:"veyl-launch",ticket,tab:tab.id}));
  }catch(e){status.textContent=String(e.message||e);}
  finally{setBusy(false);void updatePermission();}
};

const preparedList=document.getElementById("prepared-list");
document.getElementById("refresh-prepared").onclick=async()=>{
  if(busy)return;
  setBusy(true);
  try{
    const result=await chrome.runtime.sendMessage({type:"veyl-prepared"});
    if(result?.status!=="prepared_goals"||!Array.isArray(result.entries))throw Error("Prepared goals unavailable.");
    const placeholder=document.createElement("option");
    placeholder.value="";placeholder.textContent="Select a prepared goal or worker";
    preparedList.replaceChildren(placeholder);
    for(const entry of result.entries.slice(0,8)){
      if(!/^[0-9a-f]{32}$/.test(entry.goal_id)||!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(entry.ticket)||!Number.isInteger(entry.remaining))continue;
      const option=document.createElement("option");
      option.value=entry.ticket;option.textContent=entry.goal_id.slice(0,12)+" · "+entry.remaining+" turns";
      preparedList.append(option);
    }
    for(const entry of (Array.isArray(result.worker_entries)?result.worker_entries:[]).slice(0,16)){
      if(!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(entry.ticket)||
         typeof entry.label!=="string"||typeof entry.wake!=="boolean")continue;
      const option=document.createElement("option");
      option.value=entry.ticket;option.textContent=(entry.wake?"Wake worker ":"Start worker ")+entry.label;
      preparedList.append(option);
    }
    document.getElementById("ticket").value="";
    status.textContent=result.worker_entries?.length?"Select a goal or worker, then launch it.":
      preparedList.options.length>1?"Select a goal, then Launch prepared goal.":"No actionable prepared goals. Prepare one in Veyl Dashboard.";
  }catch(e){status.textContent=String(e.message||e);}
  finally{setBusy(false);}
};
preparedList.onchange=()=>{document.getElementById("ticket").value=preparedList.value;};
