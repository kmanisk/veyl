// Veyl's browser adapter deliberately uses only visible UI and message IDs.
// Unknown markup fails closed. A confirmed popup command can save the
// visible text of one settled turn to the local transcript.
(() => {
  if (globalThis.__veylGoalCompanion) return;
  globalThis.__veylGoalCompanion = true;
  const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
  const conversation = () => {
    if (location.origin !== "https://chatgpt.com") return null;
    const match = location.pathname.match(/^(?:\/g\/g-[A-Za-z0-9_-]+)?\/c\/([0-9a-f-]+)\/?$/);
    return match && uuid.test(match[1]) ? match[1] : null;
  };
  const visible = n => Boolean(n?.isConnected && n.getClientRects().length
    && !n.closest('[hidden],[inert],[aria-hidden="true"]'));
  const nodes = (selector, root=document) => [...root.querySelectorAll(selector)].filter(visible);
  const one = (selector, root=document) => {
    const found = nodes(selector,root);
    return found.length === 1 ? found[0] : null;
  };
  const composer = () => one('#prompt-textarea[contenteditable="true"], textarea#prompt-textarea');
  const draft = node => (node?.value ?? node?.innerText ?? "").trim();
  const emptyDraft=node=>{
    if(!node)return false;
    if(typeof node.value==="string")return node.value==="";
    if(node.textContent!=="")return false;
    if(node.childElementCount===0)return true;
    const block=node.firstElementChild;
    return node.childElementCount===1&&block.localName==="p"&&
      (block.childElementCount===0||block.childElementCount===1&&
       block.firstElementChild.matches("br.ProseMirror-trailingBreak"));
  };
  const send = node => {
    const form = node?.closest("form");
    return form ? one('button[data-testid="send-button"]',form) : null;
  };
  const busy = () => nodes('button[data-testid="stop-button"],button[data-testid="composer-stop-button"],[aria-busy="true"],[data-is-streaming="true"],[data-interrupted="true"],[role="alert"],[role="dialog"],[data-testid="error-message"]').length > 0;
  const outsideTurns=n=>!n.closest('[data-message-author-role],[data-message-id],[data-testid^="conversation-turn-"],[data-turn-key],[data-content-search-unit-key],article,.markdown,[contenteditable]');
  // Only visible provider-owned controls. Never query private model APIs,
  // infer remaining quota, or change a user's selected model.
  const providerSurface = () => {
    const selector='button[data-testid="model-switcher-dropdown-button"],button[data-codex-intelligence-trigger]';
    // Message/turn markup cannot supply provider-selection evidence. Apply
    // the same boundary to both fields, and fail closed on ambiguous controls.
    const candidates=nodes(selector).filter(outsideTurns);
    const label=candidates.length===1?(candidates[0].innerText||"").trim():null;
    const reasoning=nodes('[data-composer-navigation-target="reasoning"][data-selected-reasoning-effort]').filter(outsideTurns);
    const effort=reasoning.length===1?reasoning[0].getAttribute("data-selected-reasoning-effort"):null;
    const warning=nodes('[role="alert"],[data-testid="error-message"]').some(n=>/\b(?:rate limit|usage limit|message limit|limit reached|try again later)\b/i.test((n.innerText||"").slice(0,512)));
    return {model:label&&label.length<=80?label:null,
      effort:["none","minimal","low","medium","high","extra_high","instant","xhigh","max","ultra","pro"].includes(effort)?effort:null,
      visible_limit_warning:warning,remaining_provider_quota:null};
  };
  // Inspect a provider picker the operator already opened. Labels in this
  // particular view establish neither internal model IDs nor hidden choices.
  const providerChoices=()=>{
    if(document.visibilityState!=="visible"||providerSurface().visible_limit_warning)return null;
    const panels=nodes('[data-testid="composer-intelligence-picker-content"],[data-model-picker-view]')
      .filter(outsideTurns);
    const panel=panels.length===1?panels[0]:null;
    if(!panel?.closest('[role="menu"],[role="dialog"]'))return null;
    const candidates=panel.querySelectorAll('[role="menuitemradio"],[role="radio"]');
    if(candidates.length>24)return null;
    const rows=Array.from(candidates).filter(row=>visible(row)&&outsideTurns(row)&&
      row.checkVisibility({opacityProperty:true,visibilityProperty:true,contentVisibilityAuto:true}));
    if(rows.length===0)return null;
    const labels=new Set(),choices=[];
    for(const row of rows){
      const label=(row.innerText||"").replace(/[\r\n\t ]+/g," ").trim();
      if(!label||label.length>80||/[\u0000-\u001f\u007f]/.test(label)||labels.has(label))return null;
      labels.add(label);
      choices.push({label,selected:row.getAttribute("aria-checked")==="true",
        available:!row.closest('[aria-disabled="true"],:disabled')});
    }
    return choices;
  };
  const pinSelection=()=>{
    const surface=providerSurface();
    if(surface.model!==null)return {model:surface.model,effort:surface.effort};
    const selected=providerChoices()?.filter(row=>row.selected);
    const model=selected?.length===1&&selected[0].available?selected[0].label:null;
    return {model,effort:surface.effort};
  };
  // Retain the operator's visible selection within one conversation run.
  // Never switch a model, click a quota dialog, or infer unavailable metadata.
  let selectedSurface=null;
  const surfaceBlock = () => {
    const current=providerSurface();
    if(current.visible_limit_warning)return "provider_limit_visible";
    if(selectedSurface && ["model","effort"].some(k=>selectedSurface[k]!==null&&selectedSurface[k]!==current[k]))
      return "provider_selection_changed";
    return null;
  };
  const projectScope=()=>{
    if(location.search||location.hash)return null;
    return location.pathname.match(/^\/g\/(g-p-[0-9a-f]{32})(?:-[A-Za-z0-9_-]+)?\/c\/[0-9a-f-]+\/?$/)?.[1]??null;
  };
  const projectHome=()=>{
    const scope=projectScope();
    if(!scope)return null;
    const links=nodes('a[href]').filter(link=>{
      if(link.closest('[data-message-author-role],article,[data-testid^="conversation-turn-"],.markdown'))return false;
      try{
        const u=new URL(link.href);
        return u.origin==="https://chatgpt.com"&&!u.search&&!u.hash&&
          u.pathname.match(/^\/g\/(g-p-[0-9a-f]{32})(?:-[A-Za-z0-9_-]+)?\/project\/?$/)?.[1]===scope;
      }catch{return false;}
    });
    return links.length===1?links[0].href:null;
  };
  const observationSelection=()=>{
    const {model,effort}=providerSurface();return {model,effort};
  };
  const pinMatches=(expected,current)=>!expected||["model","effort"].every(k=>expected[k]==null||expected[k]===current[k]);
  const messages = () => nodes('[data-message-author-role][data-message-id]').map(node=>({
    node,role:node.getAttribute("data-message-author-role"),id:node.getAttribute("data-message-id")
  })).filter(m=>m.role==="user" || m.role==="assistant");
  const observation = (expectedDraft="") => {
    if (document.visibilityState !== "visible" || busy()) return null;
    const current = conversation(), input = composer();
    if (!current || !input || (expectedDraft===""?!emptyDraft(input):draft(input)!==expectedDraft)) return null;
    // Do not act on pending uploads or unknown composer states.
    const form = input.closest("form");
    if (!form || nodes('[data-testid*="attachment"],[data-testid*="upload"]',form).length) return null;
    const list = messages();
    if (list.length < 2) return null;
    const user = list.at(-2), assistant = list.at(-1);
    if (user.role!=="user" || assistant.role!=="assistant" || !uuid.test(user.id)
        || !uuid.test(assistant.id) || user.id===assistant.id
        || list.filter(m=>m.id===user.id).length!==1 || list.filter(m=>m.id===assistant.id).length!==1)
      return null;
    const turn = assistant.node.closest('[data-testid^="conversation-turn-"],article');
    // A positive final-turn control is required; mere silence is insufficient.
    if (!turn || !one('button[data-testid="copy-turn-action-button"]',turn)) return null;
    return {conversation:current,user:user.id,assistant:assistant.id,input};
  };
  const same = (a,b) => Boolean(a && b && a.conversation===b.conversation && a.user===b.user && a.assistant===b.assistant && a.input===b.input);
  // The current signed-in shell groups both sides under one exchange key.
  // This proof is only for explicit paused controls, never a send or receipt.
  const pausedControlObservation=()=>{
    const legacy=observation();
    if(legacy)return legacy;
    if(document.visibilityState!=="visible"||busy())return null;
    const current=conversation();
    const editors=nodes('form[data-chatgpt-composer] [contenteditable="true"][role="textbox"],form [data-composer-markdown][contenteditable="true"][role="textbox"]')
      .filter(node=>!node.closest('[data-turn-key],[data-content-search-unit-key],.markdown'));
    const input=editors.length===1?editors[0]:null;
    if(!current||!input||!emptyDraft(input))return null;
    if(nodes('[data-testid*="attachment"],[data-testid*="upload"]',input.closest("form")).length)return null;
    const thread=one(':is([data-app-shell-main-surface],[data-app-shell-focus-area="main"]) [data-thread-find-target="conversation"]');
    const turn=thread&&nodes('[data-turn-key]',thread).filter(node=>
      !node.parentElement?.closest('[data-turn-key],.markdown,[data-content-search-unit-key]')).at(-1);
    const turnKey=turn?.getAttribute("data-turn-key");
    if(!uuid.test(turnKey))return null;
    const user=one('[data-content-search-unit-key$=":user"]',turn);
    const assistant=one('[data-content-search-unit-key$=":assistant"]',turn);
    if(!user||!assistant||user.closest('[data-turn-key]')!==turn||assistant.closest('[data-turn-key]')!==turn||
      !(user.compareDocumentPosition(assistant)&Node.DOCUMENT_POSITION_FOLLOWING))return null;
    const copy=nodes('button[aria-label="Copy"]',turn).filter(node=>
      !node.closest('.markdown,[data-markdown-text-style],[contenteditable],[data-content-search-unit-key$=":user"]'));
    if(copy.length!==1||copy[0].closest('[data-turn-key]')!==turn||copy[0].disabled)return null;
    return {conversation:current,input,user,assistant,turnKey};
  };
  const samePausedControl=(before,after)=>same(before,after)&&before.turnKey===after.turnKey;
  const host = (action, id, fields={}) =>
    chrome.runtime.sendMessage({type:"veyl-native",request:{action,conversation:id,...fields}});
  // Resolve an image only inside this document. Only file bytes leave it.
  const generatedImageGroup='[class~="group/imagegen-image"],[class~="group/generated-image-preview"]';
  const exportImageBytes=8*1024*1024;
  const originalImageUrl=image=>{
    try {
      const url=new URL(image.currentSrc||image.src,location.href);
      if(url.origin!==location.origin)return null;
      if(url.protocol==="blob:")return url;
      return url.pathname==="/backend-api/estuary/content"&&url.searchParams.get("id")?url:null;
    } catch { return null; }
  };
  const generatedImages=()=>{
    const images=new Map();
    // DOM order is turn order. Galleries can repeat the same asset as a
    // thumbnail. Include unrendered slots so nth cannot select an older image.
    for(const group of document.querySelectorAll(generatedImageGroup)){
      if(group.querySelector(generatedImageGroup)||
        !group.closest('main :is([data-message-author-role="assistant"],[data-content-search-unit-key$=":assistant"])'))continue;
      const children=[...group.querySelectorAll("img")];
      if(!children.length){images.set(group,null);continue;}
      for(const image of children){
        const url=originalImageUrl(image);
        const key=url?.searchParams.get("id")||url?.href||image;
        const loaded=visible(image)&&image.complete&&image.naturalWidth>0&&image.naturalHeight>0;
        if(!images.has(key)||loaded&&!images.get(key))images.set(key,loaded&&url?{image,url}:null);
      }
    }
    return [...images.values()];
  };
  const originalBytes=async(nth,route)=>{
    const chosen=generatedImages().at(-nth);
    if(!chosen)return null;
    const {image,url}=chosen;
    const response=await fetch(url,{credentials:"same-origin",redirect:"error",
      referrerPolicy:"no-referrer",signal:AbortSignal.timeout(5500)});
    if(!response.ok||!/^image\/(png|jpeg|webp)(?:;|$)/i.test(response.headers.get("content-type")||"")||
      Number(response.headers.get("content-length"))>exportImageBytes)return null;
    const reader=response.body?.getReader();
    if(!reader)return null;
    let binary="",size=0;
    try {
      for(;;){
        const {done,value}=await reader.read();
        if(done)break;
        size+=value.length;
        if(size>exportImageBytes)return null;
        for(let offset=0;offset<value.length;offset+=0x8000)
          binary+=String.fromCharCode(...value.subarray(offset,offset+0x8000));
      }
    } finally {
      await reader.cancel().catch(()=>{});
    }
    if(!size||location.href!==route||document.visibilityState!=="visible"||
      !visible(image)||originalImageUrl(image)?.href!==url.href)return null;
    return btoa(binary);
  };
  let imagePollTimer, imagePollStopped=false;
  const pollImageExport=async()=>{
    try {
      const id=conversation(),route=location.href;
      if(!id||document.visibilityState!=="visible")return;
      const request=await host("image_export_poll",id);
      if(request?.status!=="image_export_requested"||!/^[0-9a-f]{32}$/.test(request.id)||
        !Number.isInteger(request.nth)||request.nth<1||request.nth>100||
        location.href!==route||document.visibilityState!=="visible")return;
      const data=await originalBytes(request.nth,route).catch(()=>null);
      if(location.href===route&&document.visibilityState==="visible")
        await host("image_export_reply",id,{id:request.id,data});
    } catch { /* The signed call expires if the local companion disappears. */ }
    finally {
      if(!imagePollStopped)scheduleImagePoll();
    }
  };
  const scheduleImagePoll=()=>{
    imagePollTimer=setTimeout(pollImageExport,1500);
    imagePollTimer?.unref?.();
  };
  if(conversation())scheduleImagePoll();
  window.addEventListener("pagehide",()=>{
    imagePollStopped=true;
    clearTimeout(imagePollTimer);
  });
  let running=false, epoch=0, bound=null, timer=null, observer=null, working=false;
  let pickerWatch=null, pickerCapture=null, pickerCollection=null;
  const watchPicker=(consume,expire,timeout=15000,continuous=false)=>{
    if(pickerWatch)return false;
    const route=location.href;
    let frame=0;
    const sample=()=>{
      frame=0;
      if(location.href!==route||document.visibilityState!=="visible"){ cancel(); expire(); return; }
      const choices=providerChoices();
      if(choices){
        if(!continuous){cancel();consume(choices);}
        else if(consume(choices)!==false)cancel();
      }
    };
    const observer=new MutationObserver(()=>{
      if(!frame)frame=requestAnimationFrame(sample);
    });
    const cancel=()=>{
      clearTimeout(expires);
      if(frame)cancelAnimationFrame(frame);
      observer.disconnect();
      pickerWatch=null;
    };
    const expires=setTimeout(()=>{cancel();expire();},timeout);
    pickerWatch=cancel;
    observer.observe(document.body,{subtree:true,childList:true,attributes:true,
      attributeFilter:["aria-hidden","aria-checked","aria-disabled","class","style","hidden","data-state"]});
    return true;
  };
  let pending=null, writing=false, lastStatus="idle", lastAttempt=null, deadline=0;
  let held=false,reconcileOnly=false;
  const clear = () => { if(timer!==null) clearTimeout(timer); timer=null; };
  const parkReasons=new Set(["waiting_checkpoint","provider_limit_visible","provider_selection_changed",
    "fresh_chat_permission_required","project_home_unavailable","project_rotation_not_supported",
    "project_rotation_not_authorized","project_scope_changed","bootstrap_permission_lost","source_chat_changed",
    "uncertain_send","bridge_error_or_uncertain_send","native_host_unavailable","generation_not_reconciled",
    "goal_not_actionable","policy_changed","history_full","active_limit_reached","paused_with_reserved_receipt",
    "conversation_changed_or_expired"]);
  const park = status => {
    const id=bound||conversation();
    if(id&&conversation()===id&&parkReasons.has(status))void host("park",id,{reason:status}).catch(()=>{});
    running=false; ++epoch; clear(); observer?.disconnect(); observer=null; pickerWatch?.(); lastStatus=status;
  };
  const alive = (run,id) => running && epoch===run && bound===id && conversation()===id && Date.now()<deadline;
  const stop = async status => {
    const id=bound || conversation(); park(status);
    if(!id) return {ok:false,status:"not_enrolled"};
    try { const result=await host("stop",id); return result || {ok:false,status}; }
    catch { return {ok:false,status:"stop_not_acknowledged"}; }
  };
  function schedule(delay=650) {
    if(!running || timer!==null) return;
    timer=setTimeout(()=>{timer=null; void tick();},delay);
  }
  function acceptedUser(delivery) {
    const users=messages().filter(m=>m.role==="user");
    const latest=users.at(-1);
    if(!latest || latest.id===delivery.previous || !uuid.test(latest.id)) return null;
    // Only our own sent prompt is compared. Assistant text never leaves the page.
    const body=one('.whitespace-pre-wrap,.markdown',latest.node) || latest.node;
    if((body.innerText || body.textContent || "").trim()!==delivery.prompt) return false;
    return latest.id;
  }
  async function tick() {
    if(working || !running) return;
    const run=epoch,id=bound;
    if(!alive(run,id)) { park("conversation_changed_or_expired"); return; }
    working=true;
    try {
      if(pending) {
        const received=acceptedUser(pending);
        if(received===false) { await stop("user_moved"); return; }
        if(!received) {
          if(Date.now()>=pending.expires) park("uncertain_send");
          else schedule(500);
          return;
        }
        const result=await host("ack",id,{id:pending.id,user:received});
        if(!alive(run,id)) return;
        if(result?.status!=="acknowledged") { park("uncertain_send"); return; }
        pending=null; lastStatus="acknowledged"; lastAttempt=null;
        held=!!result.generation_held;
        if(result.paused){if(!held){park("operator_pause");return;}reconcileOnly=true;}
        schedule(); return;
      }
      const blocked=surfaceBlock();
      if(blocked){park(blocked);return;}
      const initial=observation();
      if(!initial || initial.conversation!==id) return;
      if(held){
        const result=await host("settled",id,{user:initial.user,assistant:initial.assistant});
        if(!alive(run,id))return;
        if(result?.status!=="settled"){park("generation_not_reconciled");return;}
        held=false;
        if(reconcileOnly||result.paused||result.remaining===0){park("generation_settled");return;}
      }
      if(reconcileOnly){park("generation_settled");return;}
      const key=initial.user+":"+initial.assistant;
      if(lastAttempt===key) return;
      lastAttempt=key;
      const claim=await host("claim",id,{user:initial.user,assistant:initial.assistant,selection:observationSelection()});
      if(!alive(run,id)) return;
      lastStatus=claim?.status || "native_host_unavailable";
      if(claim?.status==="generation_queued"){
        lastAttempt=null;schedule(1500);return;
      }
      if(claim?.status!=="dispatch") { park(lastStatus); return; }
      held=!!claim.generation_held;
      if(!/^[0-9a-f]{32}$/.test(claim.id) || typeof claim.prompt!=="string"
          || claim.prompt.length>1600 || !claim.prompt.endsWith(claim.id+".")) {
        park("invalid_dispatch"); return;
      }
      if(claim.selection)selectedSurface={...selectedSurface,...claim.selection};
      const changed=surfaceBlock();
      if(changed){await stop(changed);return;}
      if(!same(initial,observation())) { await stop("composer_changed"); return; }
      const authorization=await host("check",id,{id:claim.id});
      if(!alive(run,id)) return;
      // A concurrent operator pause may deny the check. Preserve the
      // durable reservation rather than converting pause into a stop.
      if(authorization?.paused && authorization?.status!=="authorized"){
        park("paused_with_reserved_receipt");return;
      }
      const blockedBeforeWrite=surfaceBlock();
      if(blockedBeforeWrite){await stop(blockedBeforeWrite);return;}
      if(authorization?.status!=="authorized" || !same(initial,observation())) {
        await stop("send_not_authorized"); return;
      }
      // Only the enrolled conversation's empty composer is edited.
      writing=true;
      try {
        initial.input.focus();
        if(initial.input.tagName==="TEXTAREA") {
          initial.input.value=claim.prompt;
          initial.input.dispatchEvent(new Event("input",{bubbles:true}));
        } else if(!document.execCommand("insertText",false,claim.prompt)) {
          park("composer_insertion_refused"); return;
        }
      } finally { writing=false; }
      // Let the native composer enable Send. Never remove a user draft.
      await new Promise(resolve=>setTimeout(resolve,150));
      if(!alive(run,id)) return;
      const blockedBeforeClick=surfaceBlock();
      if(blockedBeforeClick){await stop(blockedBeforeClick);return;}
      const current=observation(claim.prompt), button=send(initial.input);
      if(!same(initial,current) || !button || button.disabled || button.getAttribute("aria-disabled")==="true") {
        await stop("composer_changed"); return;
      }
      pending={id:claim.id,previous:initial.user,prompt:claim.prompt,expires:Date.now()+15000};
      button.click(); lastStatus="awaiting_delivery_receipt"; schedule(300);
    } catch { park("bridge_error_or_uncertain_send"); }
    finally { working=false; }
  }
  document.addEventListener("input",event=>{
    if(running && !writing && event.isTrusted && event.target===composer()) void stop("user_input");
  },true);
  document.addEventListener("pointerdown",event=>{
    if(running && event.isTrusted && event.target.closest?.('button[data-testid="stop-button"],button[data-testid="composer-stop-button"],button[data-testid="send-button"]'))
      void stop("user_control");
  },true);
  document.addEventListener("visibilitychange",()=>{
    if(document.visibilityState!=="visible"){pickerWatch?.();pickerCollection=null;}
    schedule();
  });
  window.addEventListener("pagehide",()=>{pickerWatch?.();pickerCollection=null;pickerCapture=null;park("page_closed");});
  chrome.runtime.onMessage.addListener((message,sender,reply)=>{
    if(sender.id!==chrome.runtime.id || message?.type!=="veyl-control") return false;
    const id=conversation();
    if(!id) { reply({ok:false,status:"select_existing_chat"}); return false; }
    if(message.command==="stop") { stop("operator_stop").then(reply); return true; }
    if(message.command==="pause") {
      // Do not discard an in-flight acknowledgement. A pause prevents new
      // authorizations; an already authorized send may finish reconciliation.
      host("pause",id).then(result=>{
        if(result?.generation_held){held=true;reconcileOnly=true;}
        else if(!pending&&!working)park("operator_pause");
        reply(result);
      }).catch(()=>reply({ok:false,status:"native_host_unavailable"}));
      return true;
    }
    if(message.command==="collect-provider-views"){
      const route=location.href, now=Date.now();
      if(pickerCollection&&(pickerCollection.route!==route||now>=pickerCollection.expires)){
        if(pickerCollection.cancel===pickerWatch)pickerWatch?.();
        pickerCollection=null;
      }
      if(document.visibilityState!=="visible"||providerSurface().visible_limit_warning){
        if(pickerCollection?.cancel===pickerWatch)pickerWatch?.();
        pickerCollection=null;
        reply({ok:false,status:"provider_choices_unavailable"});return false;
      }
      if(pickerCollection){
        const collection=pickerCollection;
        if(collection.cancel===pickerWatch)pickerWatch?.();
        pickerCollection=null;
        reply({ok:collection.views.length>0,status:collection.views.length?"provider_views_collected":"provider_choices_unavailable",
          provider_views:collection.views});
        return false;
      }
      if(pickerWatch){reply({ok:false,status:"picker_request_pending"});return false;}
      const collection={route,expires:now+45000,views:[],keys:new Set(),cancel:null};
      const capture=choices=>{
        const key=JSON.stringify(choices);
        if(!collection.keys.has(key)){
          collection.keys.add(key);collection.views.push(choices);
        }
        return collection.views.length>=8;
      };
      const initial=providerChoices();
      if(initial)capture(initial);
      const armed=watchPicker(capture,()=>{
        if(pickerCollection===collection&&(location.href!==route||document.visibilityState!=="visible"))
          pickerCollection=null;
      },30000,true);
      if(armed){
        collection.cancel=pickerWatch;pickerCollection=collection;
      }
      reply({ok:armed,status:armed?"provider_collection_started":"picker_request_pending"});
      return false;
    }
    if(message.command==="provider-choices"||message.command==="inspect-provider-picker"){
      const choices=providerChoices();
      if(choices){reply({ok:true,status:"provider_choices",provider_choices:choices});return false;}
      if(message.command==="provider-choices"){
        reply({ok:false,status:"provider_choices_unavailable"});return false;
      }
      if(pickerCapture?.route===location.href&&Date.now()<pickerCapture.expires){
        const {choices}=pickerCapture;
        pickerCapture=null;
        reply({ok:true,status:"provider_choices_captured",provider_choices:choices});return false;
      }
      pickerCapture=null;
      const route=location.href;
      const armed=watchPicker(choices=>{pickerCapture={route,choices,expires:Date.now()+30000};},()=>{});
      reply({ok:armed,status:armed?"open_picker_to_inspect":"picker_request_pending"});
      return false;
    }
    if(message.command==="pin-selection"){
      if(running||working||pending||writing||held){
        reply({ok:false,status:"selection_requires_paused"});return false;
      }
      const route=location.href,scope=projectScope();
      const standard=/^\/c\/[0-9a-f-]+\/?$/.test(location.pathname);
      if(location.search||location.hash||(!standard&&!scope)){
        reply({ok:false,status:"selection_route_unverified"});return false;
      }
      const initial=pausedControlObservation();
      if(!initial||providerSurface().visible_limit_warning){
        reply({ok:false,status:"selection_page_not_settled"});return false;
      }
      const selection=pinSelection();
      if(message.wait_for_picker===true&&selection.model===null){
        const generation=epoch;
        const armed=watchPicker(()=>{
          const current=pinSelection(), after=pausedControlObservation();
          if(running||working||pending||writing||held||epoch!==generation||
            location.href!==route||!samePausedControl(initial,after)||current.model===null){
            lastStatus="selection_page_changed";return;
          }
          savePin(id,scope,route,after,current,result=>{lastStatus=result?.status||"native_host_unavailable";});
        },()=>{lastStatus="picker_wait_expired";});
        reply({ok:armed,status:armed?"open_picker_to_pin":"picker_request_pending"});
        return false;
      }
      if(selection.model===null&&selection.effort===null){
        reply({ok:false,status:"selection_not_visible"});return false;
      }
      savePin(id,scope,route,initial,selection,reply);
      return true;
    }
    function savePin(id,scope,route,initial,selection,reply){
      const generation=++epoch;
      working=true;
      (async()=>{
        const state=await host("status",id);
        if(state?.ok!==true||state.status!=="paused"||state.paused!==true||
          state.generation_held||state.generation_waiting||(state.project_scope??null)!==scope)
          return {ok:false,status:"selection_requires_paused"};
        const current=pinSelection(), after=pausedControlObservation();
        if(epoch!==generation||location.href!==route||!samePausedControl(initial,after)||
          providerSurface().visible_limit_warning||selection.model!==current.model||
          selection.effort!==current.effort)
          return {ok:false,status:"provider_selection_changed"};
        return host("pin_selection",id,{selection,expected_selection:state.selection??{model:null,effort:null}});
      })().then(reply,()=>reply({ok:false,status:"native_host_unavailable"})).finally(()=>{working=false;});
    }
    if(message.command==="safe-reload") {
      // Explicit operator action only. Never use reload to retry a send,
      // clear provider warnings, or discard an unsaved composer.
      if(running||working||pending||writing||held){
        reply({ok:false,status:"pause_before_reload"});return false;
      }
      const route=location.href,scope=projectScope();
      const standard=/^\/c\/[0-9a-f-]+\/?$/.test(location.pathname);
      if(location.search||location.hash||(!standard&&!scope)){
        reply({ok:false,status:"reload_route_unverified"});return false;
      }
      const safe=()=>{
        const o=pausedControlObservation(),input=o?.input;
        return o&&location.href===route&&!providerSurface().visible_limit_warning&&emptyDraft(input)?o:null;
      };
      const initial=safe();
      if(!initial){reply({ok:false,status:"reload_page_not_settled"});return false;}
      // Invalidate a pending asynchronous start and fence other controller
      // actions while reading the existing Rust enrollment.
      const generation=++epoch;working=true;
      (async()=>{
        const result=await host("status",id);
        if(result?.ok!==true||result.status!=="paused"||result.paused!==true||
           result.generation_held||result.generation_waiting||(result.project_scope??null)!==scope)
          return {ok:false,status:"reload_requires_paused_receipt"};
        if(epoch!==generation||conversation()!==id||!samePausedControl(initial,safe()))
          return {ok:false,status:"reload_page_changed"};
        // This runs in the verified current document, not a tab-ID reload
        // that might hit another navigation. No reinjection or auto-start.
        reply({ok:true,status:"reload_requested",remaining:result.remaining,paused:true});
        location.reload();
        return null;
      })().then(result=>{if(result)reply(result);},()=>reply({ok:false,status:"reload_unavailable"}))
        .finally(()=>{working=false;});
      return true;
    }
    if(message.command==="recover-rotation") {
      if(running||working||pending||document.visibilityState!=="visible"){
        reply({ok:false,status:"pause_before_recovery"});return false;
      }
      const generation=++epoch;working=true;
      (async()=>{
        const list=messages(),first=list[0];
        // Only a fresh destination with a single first user turn is proof.
        if(!first||first.role!=="user"||!uuid.test(first.id)||
          list.filter(m=>m.role==="user").length!==1||
          list.filter(m=>m.id===first.id).length!==1||list.length>2||
          (list.length===2&&list[1].role!=="assistant"))return {ok:false,status:"receipt_not_proven"};
        const body=one('.whitespace-pre-wrap,.markdown',first.node)||first.node;
        const prompt=(body.innerText||body.textContent||"").trim();
        const goal=prompt.match(/^Resume Veyl goal ([0-9a-f]{32})\. /)?.[1];
        const receipt=prompt.match(/Browser continuation receipt: ([0-9a-f]{32})\.$/)?.[1];
        if(!goal||!receipt||prompt.length>1600)return {ok:false,status:"receipt_not_proven"};
        const hash=await crypto.subtle.digest("SHA-256",new TextEncoder().encode(prompt));
        const digest=[...new Uint8Array(hash)].map(n=>n.toString(16).padStart(2,"0")).join("");
        const fresh=messages(),again=fresh[0],currentBody=again&&(one('.whitespace-pre-wrap,.markdown',again.node)||again.node);
        if(epoch!==generation||conversation()!==id||document.visibilityState!=="visible"||
           fresh.length!==list.length||again?.id!==first.id||
           fresh.some((m,i)=>m.id!==list[i].id||m.role!==list[i].role)||
           (currentBody?.innerText||currentBody?.textContent||"").trim()!==prompt)
          return {ok:false,status:"receipt_not_proven"};
        const result=await host("rotation_recover",id,{goal,id:receipt,user:first.id,prompt_digest:digest});
        if(result?.status==="rotation_recovered"){held=!!result.generation_held;park("rotation_recovered");}
        return result;
      })().then(reply,()=>reply({ok:false,status:"receipt_recovery_unavailable"})).finally(()=>{working=false;});
      return true;
    }
    if(message.command==="recover-receipt") {
      if(running||working||pending){reply({ok:false,status:"pause_before_recovery"});return false;}
      if(document.visibilityState!=="visible"){reply({ok:false,status:"select_visible_conversation"});return false;}
      const generation=++epoch;
      working=true;
      (async()=>{
        const plan=await host("recovery",id);
        if(plan?.status!=="receipt_recovery")return plan;
        if(epoch!==generation||conversation()!==id||document.visibilityState!=="visible")return {ok:false,status:"conversation_changed"};
        const list=messages(),users=list.filter(m=>m.role==="user"),latest=users.at(-1);
        const index=list.indexOf(latest),previous=list[index-2],assistant=list[index-1];
        if(!latest||!uuid.test(latest.id)||latest.id===plan.previous||
          previous?.role!=="user"||previous.id!==plan.previous||
          assistant?.role!=="assistant"||assistant.id!==plan.assistant||
          list.filter(m=>m.id===latest.id).length!==1||
          list.filter(m=>m.id===previous.id).length!==1||
          list.filter(m=>m.id===assistant.id).length!==1||
          !/^[0-9a-f]{32}$/.test(plan.id)||typeof plan.prompt!=="string"||!plan.prompt.endsWith(plan.id+"."))
          return {ok:false,status:"receipt_not_proven"};
        const body=one('.whitespace-pre-wrap,.markdown',latest.node)||latest.node;
        if((body.innerText||body.textContent||"").trim()!==plan.prompt)return {ok:false,status:"receipt_not_proven"};
        const result=await host("recover_ack",id,{id:plan.id,previous:plan.previous,assistant:plan.assistant,user:latest.id});
        if(result?.status==="receipt_recovered"){pending=null;held=!!result.generation_held;park("receipt_recovered");}
        return result;
      })().then(reply,()=>reply({ok:false,status:"receipt_recovery_unavailable"})).finally(()=>{working=false;});
      return true;
    }
    if (message.command === "capture-transcript") {
      const current = running || working || pending || writing || held
        ? null : pausedControlObservation();
      if (!current || current.conversation !== id) {
        reply({ok:false,status:"wait_for_settled_turn"});
        return false;
      }
      const visibleText = (node, selector, leaf = false) => {
        const body = node?.matches(selector) ? node
          : node && (one(selector, node) || (leaf && node.childElementCount === 0 ? node : null));
        const value = body?.innerText;
        return typeof value === "string" && value.trim()
          && new TextEncoder().encode(value).length <= 1536 ? value : null;
      };
      let identity, user_text, assistant_text;
      if (current.turnKey) {
        identity = {turn_key:current.turnKey};
        user_text = visibleText(current.user, ".whitespace-pre-wrap,.markdown", true);
        assistant_text = visibleText(current.assistant, ".markdown");
      } else {
        const list = messages();
        identity = {user:current.user, assistant:current.assistant};
        user_text = visibleText(list.find(item => item.id === current.user)?.node, ".whitespace-pre-wrap");
        assistant_text = visibleText(list.find(item => item.id === current.assistant)?.node, ".markdown");
      }
      if (!user_text || !assistant_text) {
        reply({ok:false,status:"visible_turn_text_unavailable"});
        return false;
      }
      host("capture_transcript", id, {turn:{...identity, user_text, assistant_text}})
        .then(reply, () => reply({ok:false,status:"native_host_unavailable"}));
      return true;
    }
    if(message.command==="reconcile") {
      if(working||pending){reply({ok:false,status:"wait_for_settled_turn"});return false;}
      const snapshot=observation();
      if(!snapshot){reply({ok:false,status:"wait_for_settled_turn"});return false;}
      host("settled",id,{user:snapshot.user,assistant:snapshot.assistant})
        .then(result=>{if(result?.status==="settled")held=false;reply(result);})
        .catch(()=>reply({ok:false,status:"native_host_unavailable"}));
      return true;
    }
    if(message.command==="confirm-bootstrap") {
      const current=surfaceBlock()?null:observation();
      const settled=!!current&&current.user===message.user&&current.assistant===message.assistant;
      reply({ok:settled,status:settled?"settled_source":"source_chat_changed",
        ...(settled?{provider_surface:providerSurface(),project_home:projectHome()}:{})});
      return false;
    }
    if(message.command==="compact") {
      if(working || pending || !observation()) {reply({ok:false,status:"wait_for_settled_turn"});return false;}
      const snapshot=observation();
      park("compacting");
      working=true;
      host("compact",id,{user:snapshot.user,assistant:snapshot.assistant,selection:observationSelection()})
        .then(result=>{lastStatus=result?.status||"uncertain_bootstrap";reply(result);})
        .catch(()=>reply({ok:false,status:"uncertain_bootstrap"}))
        .finally(()=>{working=false;});
      return true;
    }
    if(message.command==="status") {
      host("status",id).then(result=>{const input=composer();reply({...result,local_status:lastStatus,
        observed_state:document.visibilityState!=="visible"?"hidden":busy()?"busy_or_attention_required":input&&!emptyDraft(input)?"draft_present":observation()?"settled":"unknown",provider_surface:providerSurface()
      });}).catch(()=>reply({ok:false,status:"native_host_unavailable"}));
      return true;
    }
    if(message.command!=="start") return false;
    if(running || working) { reply({ok:false,status:"already_active"}); return false; }
    const generation=++epoch;
    host("status",id).then(async result=>{
      if(result?.status==="paused"&&message.resume_paused===true&&epoch===generation&&conversation()===id){
        const surface=providerSurface();
        if(surface.visible_limit_warning||!pinMatches(result.selection,surface)){
          const reason=surface.visible_limit_warning?"provider_limit_visible":"provider_selection_changed";
          park(reason);reply({ok:false,status:reason});return;
        }
        result=await host("resume",id);
      }
      if(epoch!==generation || conversation()!==id) { reply({ok:false,status:"conversation_changed"}); return; }
      const reconcile=!!result?.generation_held&&["paused","exhausted","stopped"].includes(result.status);
      if((result?.status!=="armed"&&!reconcile)||!Number.isSafeInteger(result.deadline)||result.deadline*1000<=Date.now()) { reply(result || {ok:false,status:"native_host_unavailable"}); return; }
      held=!!result.generation_held;reconcileOnly=reconcile;
      selectedSurface=providerSurface();
      if(selectedSurface.visible_limit_warning){park("provider_limit_visible");reply({ok:false,status:"provider_limit_visible"});return;}
      if(!pinMatches(result.selection,selectedSurface)){
        park("provider_selection_changed");reply({ok:false,status:"provider_selection_changed"});return;
      }
      const expected=message.expected_surface;
      if(expected&&["model","effort"].some(k=>typeof expected[k]!=="string"||(expected[k]!==""&&expected[k]!==selectedSurface[k]))){
        park("provider_selection_changed");reply({ok:false,status:"provider_selection_changed"});return;
      }
      bound=id; deadline=result.deadline*1000; running=true; pending=null; lastAttempt=null; lastStatus="observing";
      observer=new MutationObserver(()=>schedule());
      observer.observe(document.body,{subtree:true,childList:true,characterData:true,attributes:true,attributeFilter:["disabled","aria-disabled","aria-busy","data-is-streaming","data-interrupted","hidden","data-message-id","data-selected-reasoning-effort","aria-hidden"]});
      schedule(); reply({ok:true,status:"observing_enrolled_chat"});
    }).catch(()=>reply({ok:false,status:"native_host_unavailable"}));
    return true;
  });
})();
