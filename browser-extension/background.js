// Only the explicitly granted ChatGPT origin can receive a fresh-chat injection.
importScripts("bootstrap.js");
const HOST="org.veyl.goal_browser";
const origin="https://chatgpt.com/*";
const uuid=/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const rid=/^[0-9a-f]{32}$/;
const transfers=new Map();
const native=req=>new Promise(resolve=>chrome.runtime.sendNativeMessage(HOST,req,result=>{
  if(chrome.runtime.lastError)resolve({ok:false,status:"native_host_unavailable"});
  else resolve(result||{ok:false,status:"native_host_unavailable"});
}));
const denied=status=>({ok:false,status});
function conversation(url){
  try{
    const u=new URL(url);
    if(u.origin!=="https://chatgpt.com")return null;
    const match=u.pathname.match(/^(?:\/g\/g-[A-Za-z0-9_-]+)?\/c\/([0-9a-f-]+)\/?$/);
    return match&&uuid.test(match[1])?match[1]:null;
  }catch{return null;}
}
function projectScope(url,home=false){
  try{
    const u=new URL(url);
    if(u.origin!=="https://chatgpt.com"||u.search||u.hash)return null;
    const match=u.pathname.match(home
      ?/^\/g\/(g-p-[0-9a-f]{32})(?:-[A-Za-z0-9_-]+)?\/project\/?$/
      :/^\/g\/(g-p-[0-9a-f]{32})(?:-[A-Za-z0-9_-]+)?\/c\/([0-9a-f-]+)\/?$/);
    return match&&(home||uuid.test(match[2]))?match[1]:null;
  }catch{return null;}
}
// Chromium may retain the original document URL in MessageSender after
// same-document navigation from a project home into a new conversation.
// Only the current top-frame document may resolve that mismatch. Never
// accept a route asserted by the page, a stale document, or a foreign origin.
async function senderRoute(sender,requested){
  if(!uuid.test(requested))return null;
  try{
    if(new URL(sender.url).origin!=="https://chatgpt.com"||
       (sender.documentLifecycle&&sender.documentLifecycle!=="active"))return null;
    if(conversation(sender.url)===requested&&
       (!sender.tab.url||sender.tab.url===sender.url))return sender.url;
    if(typeof sender.documentId!=="string"||!sender.documentId)return null;
    const tab=await chrome.tabs.get(sender.tab.id);
    if(conversation(tab.url)!==requested)return null;
    const proofs=await chrome.scripting.executeScript({target:{tabId:sender.tab.id,frameIds:[0]},func:()=>location.href});
    const proof=proofs.length===1?proofs[0]:null;
    if(proof?.frameId!==0||proof.documentId!==sender.documentId||proof.result!==tab.url)return null;
    return tab.url;
  }catch{return null;}
}
const standard=url=>{try{return new URL(url).origin==="https://chatgpt.com"&&/^\/c\/[0-9a-f-]+\/?$/.test(new URL(url).pathname);}catch{return false;}};
const permission=()=>chrome.permissions.contains({origins:[origin]});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
// A selection snapshot comes only from a settled isolated-world controller.
// Missing metadata is explicit null; malformed proofs cannot authorize rotation.
function selection(proof){
  const p=proof?.provider_surface;
  if(!p||p.visible_limit_warning!==false)return null;
  if(p.model!==null&&(typeof p.model!=="string"||!p.model.length||p.model.length>80))return null;
  if(p.effort!==null&&!["none","minimal","low","medium","high","extra_high","instant","xhigh","max","ultra","pro"].includes(p.effort))return null;
  // Chrome scripting arguments may omit nested nulls; use explicit string sentinels.
  return {model:p.model??"",effort:p.effort??""};
}
const matches=(a,b)=>!!a&&!!b&&["model","effort"].every(k=>a[k]===""||a[k]===b[k]);

async function bootstrap(source,claim,windowId,expected=null,home=null){
  if(!Number.isInteger(windowId)||windowId<0||claim.status!=="bootstrap_dispatch" || !rid.test(claim.id) ||
    typeof claim.prompt!=="string" || [...claim.prompt].length>8500 || !claim.prompt.endsWith(claim.id+".") ||
    !Number.isSafeInteger(claim.deadline) || !await permission())return denied("bootstrap_permission_lost");
  const scope=claim.project_scope??null;
  if(scope?(projectScope(home,true)!==scope):home!==null)return denied("project_scope_changed");
  const destination=claim.destination??null;
  if(destination!==null&&(claim.kind!=="worker"||!uuid.test(destination)||scope))
    return denied("worker_conversation_unverified");
  let allowQuery="";
  if(!home&&!destination){
    if(typeof claim.reasoning_effort==="string"&&["pro","none","minimal","low","medium","high","xhigh","max","ultra"].includes(claim.reasoning_effort))
      allowQuery="?reasoning_effort="+encodeURIComponent(claim.reasoning_effort);
    else if(typeof claim.model==="string"&&/^[A-Za-z0-9._-]{1,80}$/.test(claim.model))
      allowQuery="?model="+encodeURIComponent(claim.model);
  }
  const target=destination?"https://chatgpt.com/c/"+destination:(home??"https://chatgpt.com/")+allowQuery;
  const blankRoute=url=>scope?projectScope(url,true)===scope:(url===target||(allowQuery!==""&&url==="https://chatgpt.com/"));
  // No retries, even after service worker shutdown. The Rust ledger holds
  // the uncertain intent. Only one explicit transfer can use this source.
  if([...transfers.values()].some(t=>t.source===source))return denied("transfer_active");
  const transfer={source,stopped:false};
  let tab;
  try{
    if(destination){
      const matching=(await chrome.tabs.query({url:origin})).filter(t=>conversation(t.url)===destination);
      if(matching.length>1||matching.some(t=>t.windowId!==windowId||t.url!==target))
        return denied("worker_conversation_unverified");
      if(matching.length===1)tab=await chrome.tabs.update(matching[0].id,{active:true});
    }
    if(!tab)tab=await chrome.tabs.create({windowId,url:target,active:true});
    transfers.set(tab.id,transfer);
    const until=Math.min(Date.now()+8000,claim.deadline*1000);
    let ready=false;
    while(Date.now()<until&&!transfer.stopped){
      const current=await chrome.tabs.get(tab.id);
      if(!current.active || (current.url&&!blankRoute(current.url)&&current.url!=="about:blank"))return denied("fresh_chat_route_changed");
      if(current.status==="complete"&&blankRoute(current.url)){ready=true;break;}
      await delay(150);
    }
    if(!ready||transfer.stopped)return denied("fresh_chat_unavailable");
    const check=await native({action:"bootstrap_check",conversation:source,id:claim.id});
    if(check.status!=="authorized"||transfer.stopped)return denied("bootstrap_not_authorized");
    const [{result}]=await chrome.scripting.executeScript({target:{tabId:tab.id},func:bootstrapPage,args:[claim.prompt,claim.deadline*1000,expected,scope??"",allowQuery,destination??""]});
    if(result?.status!=="observed"||!uuid.test(result.conversation)||!uuid.test(result.user))
      return denied(result?.status||"uncertain_bootstrap");
    const actual=await chrome.tabs.get(tab.id);
    if((destination&&result.conversation!==destination)||conversation(actual.url)!==result.conversation||
       (scope?projectScope(actual.url)!==scope:!standard(actual.url)))return denied("unmatched_bootstrap_route");
    const ack=await native({action:"bootstrap_ack",conversation:source,id:claim.id,destination:result.conversation,user:result.user,...(scope?{project_scope:scope}:{})});
    if(ack.status!=="acknowledged")return denied("uncertain_bootstrap");
    if(transfer.stopped){
      await native({action:"stop",conversation:result.conversation});
      return denied("stopped");
    }
    if((ack.remaining>0||ack.generation_held)&&actual.active){
      await chrome.scripting.executeScript({target:{tabId:tab.id},files:["controller.js"]});
      const started=await chrome.tabs.sendMessage(tab.id,{type:"veyl-control",command:"start",expected_surface:expected});
      if(started?.status!=="observing_enrolled_chat")return {...ack,status:started?.status||"continuation_parked"};
    }
    return {...ack,status:"bootstrapped"};
  }catch{return denied("uncertain_bootstrap");}
  finally{if(tab)transfers.delete(tab.id);}
}
// Explicit operator-provided existing route only. Never synthesize a project
// URL or use a missing-chat operation as authority to reserve/send a turn.
const reopening=new Set();
async function selectOpenPaused(raw,tabId,acrossWindows=false){
  return reopenPaused(raw,tabId,false,true,acrossWindows);
}
async function reopenPaused(raw,tabId,background=false,selectExisting=false,acrossWindows=false){
  if(typeof raw!=="string"||raw.length>260||!Number.isInteger(tabId)||
    typeof background!=="boolean"||typeof selectExisting!=="boolean"||typeof acrossWindows!=="boolean"||
     (background&&selectExisting)||(acrossWindows&&!selectExisting))
    return denied("reload_route_unverified");
  const id=conversation(raw),scope=projectScope(raw);
  let route;
  try{route=new URL(raw);}catch{return denied("reload_route_unverified");}
  if(!id||route.origin!=="https://chatgpt.com"||route.username||route.password||
     route.search||route.hash||route.href!==raw||(!standard(raw)&&!scope))
    return denied("reload_route_unverified");
  if(reopening.has(id))return denied("reopen_already_pending");
  reopening.add(id);
  try{
    if(!await permission())return denied("fresh_chat_not_authorized");
    const selected=await chrome.tabs.get(tabId);
    if(!selected.active||!Number.isInteger(selected.windowId)||selected.windowId<0)
      return denied("source_window_unavailable");
    const sourceWindow=acrossWindows?await chrome.windows.get(selected.windowId):null;
    if(acrossWindows&&sourceWindow?.type!=="normal")
      return denied("source_window_unavailable");
    const matchingTabs=async()=>(await chrome.tabs.query({url:origin})).filter(t=>
      conversation(t.url)===id||conversation(t.pendingUrl)===id);
    const selectTarget=tabs=>{
      if(tabs.length===0)return denied("open_chat_not_found");
      if(tabs.length!==1)return denied("open_chat_ambiguous");
      const target=tabs[0];
      if(!acrossWindows&&target.windowId!==selected.windowId)return denied("open_chat_other_window");
      if(target.url!==raw||target.pendingUrl||target.status!=="complete"||target.discarded||
         !Number.isInteger(target.id)||!Number.isInteger(target.windowId)||target.windowId<0||
         target.incognito!==selected.incognito)return denied("open_chat_route_changed");
      return target;
    };
    const matches=await matchingTabs();
    const target=selectExisting?selectTarget(matches):null;
    if(selectExisting&&target.ok===false)return target;
    if(!selectExisting&&matches.length)return denied("reopen_already_open");
    const state=await native({action:"status",conversation:id});
    if(state?.ok!==true||state.status!=="paused"||state.paused!==true||
       state.generation_held||state.generation_waiting||(state.project_scope??null)!==scope)
      return denied("reload_requires_paused_receipt");
    const current=await chrome.tabs.get(tabId);
    if(!current.active||current.windowId!==selected.windowId||!await permission())
      return denied("source_window_unavailable");
    if(background&&(!Number.isInteger(current.index)||current.index<0))return denied("source_window_unavailable");
    const latest=await matchingTabs();
    if(selectExisting){
      const found=selectTarget(latest);
      if(found.ok===false)return found;
      if(found.id!==target.id||found.windowId!==target.windowId)return denied("open_chat_route_changed");
      const cross=found.windowId!==selected.windowId;
      if(cross){
        const dest=await chrome.windows.get(found.windowId);
        if(dest.type!=="normal"||dest.state==="minimized"||dest.incognito!==sourceWindow.incognito)
          return denied("open_chat_window_unavailable");
        const source=await chrome.tabs.get(tabId);
        if(!source.active||source.windowId!==selected.windowId||!await permission())
          return denied("source_window_unavailable");
        const again=selectTarget(await matchingTabs());
        if(again.ok===false)return again;
        if(again.id!==found.id||again.windowId!==found.windowId)return denied("open_chat_route_changed");
      }
      // Explicit selection only. Never navigate, move, reload, inject or resume.
      const focused=await chrome.tabs.update(found.id,{active:true});
      if(focused.url!==raw||focused.pendingUrl||!focused.active||
         focused.windowId!==found.windowId)return denied("open_chat_route_changed");
      if(cross){
        // Wayland may not expose a reliable window-focus observation. Tab
        // selection is explicitly authorized, but a focus request is made
        // only if the source window was and still is reported focused.
        if(sourceWindow.focused&&(await chrome.windows.get(selected.windowId)).focused&&await permission()){
          const source=await chrome.tabs.get(tabId);
          if(source.active&&source.windowId===selected.windowId){
            const final=selectTarget(await matchingTabs());
            if(final.ok===false)return final;
            if(final.id!==found.id||final.windowId!==found.windowId||!final.active)
              return denied("open_chat_route_changed");
            try{await chrome.windows.update(found.windowId,{focused:true});}catch{}
          }
        }
        const check=selectTarget(await matchingTabs());
        if(check.ok===false)return check;
        if(check.id!==found.id||check.windowId!==found.windowId||!check.active)
          return denied("open_chat_route_changed");
        const window=await chrome.windows.get(found.windowId);
        if(!window.focused)
          return {ok:true,status:"open_chat_selected_unfocused",remaining:state.remaining,paused:true};
      }
      return {ok:true,status:"open_chat_selected",remaining:state.remaining,paused:true};
    }
    if(latest.length)return denied("reopen_already_open");
    await chrome.tabs.create({url:raw,windowId:selected.windowId,active:!background,
      ...(background?{index:current.index+1}:{})});
    return {ok:true,status:"reopen_requested",remaining:state.remaining,paused:true,background};
  }catch{return denied("reopen_unavailable");}
  finally{reopening.delete(id);}
}
chrome.runtime.onMessage.addListener((message,sender,respond)=>{
  if(sender.id!==chrome.runtime.id)return false;
  const popup=sender.url===chrome.runtime.getURL("popup.html")&&!sender.tab;
  if(popup&&message?.type==="veyl-prepared"){
    native({action:"prepared"}).then(respond,()=>respond(denied("native_host_unavailable")));
    return true;
  }
  if(popup&&(message?.type==="veyl-select-open-chat"||message?.type==="veyl-select-open-chat-window")){
    selectOpenPaused(message.url,message.tab,message.type==="veyl-select-open-chat-window").then(respond,()=>respond(denied("reopen_unavailable")));
    return true;
  }
  if(popup&&message?.type==="veyl-reopen"){
    reopenPaused(message.url,message.tab,message.background).then(respond,()=>respond(denied("reopen_unavailable")));
    return true;
  }
  if(popup&&message?.type==="veyl-launch"){
    (async()=>{
      if(!uuid.test(message.ticket)||!Number.isInteger(message.tab)||!await permission())return denied("fresh_chat_not_authorized");
      const selected=await chrome.tabs.get(message.tab);
      if(!selected.active||!Number.isInteger(selected.windowId)||selected.windowId<0)return denied("source_window_unavailable");
      const claim=await native({action:"launch",conversation:message.ticket});
      return claim.status==="bootstrap_dispatch"?bootstrap(message.ticket,claim,selected.windowId):claim;
    })().then(respond,()=>respond(denied("uncertain_bootstrap")));
    return true;
  }
  if(popup&&message?.type==="veyl-transfer-stop"){
    const transfer=transfers.get(message.tab);
    if(!transfer){respond(denied("no_transfer"));return false;}
    transfer.stopped=true;
    native({action:"stop",conversation:transfer.source}).then(respond);
    return true;
  }
  if(message?.type!=="veyl-native"||!sender.tab||sender.frameId!==0)return false;
  const req=message.request;
  if(!req||!["status","claim","compact","check","ack","stop","pause","resume","settled","recovery","recover_ack","rotation_recover","park","pin_selection","capture_transcript","image_export_poll","image_export_reply"].includes(req.action)){
    respond(denied("denied"));return false;
  }
  (async()=>{
    const route=await senderRoute(sender,req.conversation);
    if(!route)return denied("denied");
    const id=req.conversation;
    if(req.action==="image_export_poll"||req.action==="image_export_reply"){
      if(transfers.has(sender.tab.id)||!standard(route)&&!projectScope(route)||
        new URL(route).search||new URL(route).hash)return denied("image_chat_unverified");
      const tab=await chrome.tabs.get(sender.tab.id);
      if(!tab.active||tab.url!==route)return denied("image_chat_unverified");
      if(req.action==="image_export_poll")return native({action:req.action,conversation:id});
      if(!rid.test(req.id)||req.data!==null&&
        (typeof req.data!=="string"||req.data.length>11184812))return denied("image_reply_invalid");
      return native({action:req.action,conversation:id,id:req.id,data:req.data});
    }

    if(req.action==="rotation_recover"){
      if(transfers.has(sender.tab.id)||!standard(route)&&!projectScope(route))return denied("rotation_recovery_unavailable");
      if(new URL(route).search||new URL(route).hash)return denied("rotation_recovery_unavailable");
      const tab=await chrome.tabs.get(sender.tab.id);
      if(!tab.active||tab.url!==route)return denied("rotation_recovery_unavailable");
      return native({...req,project_scope:projectScope(route)});
    }
    if(req.action==="pin_selection"||req.action==="capture_transcript"){
      if(transfers.has(sender.tab.id)||(!standard(route)&&!projectScope(route))||
        new URL(route).search||new URL(route).hash)return denied("selection_route_unverified");
      const tab=await chrome.tabs.get(sender.tab.id);
      if(!tab.active||tab.url!==route)return denied("selection_route_unverified");
      return native({...req,project_scope:projectScope(route)});
    }
    if(["settled","recovery","recover_ack"].includes(req.action))return native({...req,project_scope:projectScope(route)});
    if(req.action!=="claim"&&req.action!=="compact")return native(req);
    // Only the extension worker supplies the advisory preflight bit; discard
    // any bit supplied by the page adapter. An ordinary claim can proceed
    // without fresh-chat access, but a compact claim cannot reserve a turn.
    let current=null,expected=null,home=null;
    const scope=projectScope(route);
    if((standard(route)||scope)&&await permission()){
      const tab=await chrome.tabs.get(sender.tab.id);
      if(tab.active&&tab.url===route&&Number.isInteger(tab.windowId)&&tab.windowId>=0){
        const proof=await chrome.tabs.sendMessage(tab.id,{type:"veyl-control",command:"confirm-bootstrap",user:req.user,assistant:req.assistant});
        const observed=selection(proof);
        if(proof?.status==="settled_source"&&observed&&await permission()){
          if(!scope||projectScope(proof.project_home,true)===scope){
            current=tab;expected=observed;home=scope?proof.project_home:null;
          }
        }
      }
    }
    // When a settled-source proof is available, prefer that isolated-world
    // snapshot over the earlier claim's observation.
    const observed=expected?{model:expected.model||null,effort:expected.effort||null}:req.selection;
    const result=await native({...req,selection:observed,project_scope:scope,fresh_chat_authorized:current!==null});
    if(result.status==="fresh_chat_permission_required"&&!standard(route))
      return {...result,status:scope?"project_home_unavailable":"project_rotation_not_supported"};
    if(result.status!=="bootstrap_dispatch")return result;
    // A race after reservation remains uncertain, never automatically refunded.
    if(!current||!await permission())return denied("bootstrap_permission_lost");
    const latest=await chrome.tabs.get(current.id);
    if(!latest.active||latest.url!==route||latest.windowId!==current.windowId)return denied("source_chat_changed");
    const proof=await chrome.tabs.sendMessage(current.id,{type:"veyl-control",command:"confirm-bootstrap",user:req.user,assistant:req.assistant});
    if(proof?.status!=="settled_source")return denied("source_chat_changed");
    if(!matches(expected,selection(proof)))return denied("provider_selection_changed");
    const pin=result.selection?{model:result.selection.model??"",effort:result.selection.effort??""}:expected;
    if(!matches(pin,selection(proof)))return denied("provider_selection_changed");
    if(scope&&(result.project_scope!==scope||proof.project_home!==home||projectScope(home,true)!==scope))
      return denied("project_scope_changed");
    if(!scope&&result.project_scope)return denied("project_scope_changed");
    return bootstrap(id,result,current.windowId,pin,home);
  })().then(respond,()=>respond(denied("bridge_error")));
  return true;
});
