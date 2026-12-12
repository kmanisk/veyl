// Executed in the newly opened, explicitly authorized tab's isolated world.
// No credentials, private endpoints, transcript retrieval or provider approval clicks.
async function bootstrapPage(prompt, expires, expected=null, scope="", allowQuery="", destination="") {
  const visible=n=>Boolean(n?.isConnected && n.getClientRects().length && !n.closest('[hidden],[inert],[aria-hidden="true"]'));
  const nodes=(selector,root=document)=>[...root.querySelectorAll(selector)].filter(visible);
  const one=(selector,root=document)=>{const a=nodes(selector,root);return a.length===1?a[0]:null;};
  const uuid=/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
  const homeScope=()=>location.pathname.match(/^\/g\/(g-p-[0-9a-f]{32})(?:-[A-Za-z0-9_-]+)?\/project\/?$/)?.[1]??null;
  const validQuery=()=>allowQuery===""?!location.search:(location.search===""||location.search===allowQuery);
  if(typeof destination!=="string"||(destination&&(!uuid.test(destination)||scope||allowQuery)))
    return {status:"worker_conversation_unverified"};
  const route=()=>destination?location.pathname==="/c/"+destination:scope?homeScope()===scope:location.pathname==="/";
  const root=()=>location.origin==="https://chatgpt.com"&&validQuery()&&!location.hash&&
    route();
  if(typeof scope!=="string"||(scope&&!/^g-p-[0-9a-f]{32}$/.test(scope)))return {status:"project_scope_changed"};
  const blocked=()=>document.visibilityState!=="visible" || nodes('button[data-testid="stop-button"],button[data-testid="composer-stop-button"],[aria-busy="true"],[data-is-streaming="true"],[data-interrupted="true"],[role="alert"],[role="dialog"],[data-testid="error-message"]').length>0;
  const selectionMatches=()=>{
    if(!expected)return true;
    if(typeof expected.model!=="string"||typeof expected.effort!=="string")return false;
    // Match the controller's provider-surface trust boundary; conversation
    // content is never evidence of a model or reasoning selection.
    const outsideTurns=n=>!n.closest('[data-message-author-role],[data-message-id],[data-testid^="conversation-turn-"],[data-turn-key],[data-content-search-unit-key],article,.markdown,[contenteditable]');
    const models=nodes('button[data-testid="model-switcher-dropdown-button"],button[data-codex-intelligence-trigger]').filter(outsideTurns);
    const model=models.length===1?(models[0].innerText||"").trim():null;
    const reasoning=nodes('[data-composer-navigation-target="reasoning"][data-selected-reasoning-effort]').filter(outsideTurns);
    const effort=reasoning.length===1?reasoning[0].getAttribute("data-selected-reasoning-effort"):null;
    return (expected.model===""||model===expected.model)&&(expected.effort===""||effort===expected.effort);
  };
  const draft=n=>(n?.value??n?.innerText??"").trim();
  // A whitespace-only draft or unknown rich editor structure is not empty.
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
  const existingThread=()=>document.querySelector('[data-message-author-role],[data-message-id],[data-turn-key],[data-content-search-unit-key]');
  const composer=()=>one('#prompt-textarea[contenteditable="true"],textarea#prompt-textarea');
  const safe=expected=>{
    const input=composer(),form=input?.closest("form");
    return root()&&!blocked()&&form&&(expected===""?emptyDraft(input):draft(input)===expected)
      && (destination ? existingThread() : !existingThread())
      && !nodes('[data-testid*="attachment"],[data-testid*="upload"]',form).length ? input : null;
  };
  const delay=ms=>new Promise(r=>setTimeout(r,ms));
  let interrupted=false,writing=false;
  const interrupt=e=>{if(e.isTrusted&&!writing)interrupted=true;};
  for(const name of ["input","pointerdown","keydown"]) document.addEventListener(name,interrupt,true);
  try {
    let input;
    const end=Math.min(Date.now()+6500,expires);
    while(Date.now()<end&&!interrupted&&!input){
      if(!root() || blocked() || (!destination&&existingThread()))return {status:"blank_chat_unavailable"};
      input=safe("");
      if(!input){const editor=composer();if(editor&&!emptyDraft(editor))return {status:"draft_present"};await delay(150);}
    }
    if(!input || interrupted || Date.now()>=expires)return {status:"blank_chat_unavailable"};
    if(!selectionMatches())return {status:"provider_selection_changed"};
    writing=true;
    try {
      input.focus();
      if(input.tagName==="TEXTAREA"){
        input.value=prompt;
        input.dispatchEvent(new Event("input",{bubbles:true}));
      }else if(!document.execCommand("insertText",false,prompt))return {status:"composer_insertion_refused"};
    } finally {writing=false;}
    await delay(150);
    const button=one('button[data-testid="send-button"]',input.closest("form"));
    if(!selectionMatches())return {status:"provider_selection_changed"};
    if(interrupted || Date.now()>=expires || safe(prompt)!==input || !button || button.disabled || button.getAttribute("aria-disabled")==="true")
      return {status:"bootstrap_not_sent"};
    const knownUsers=new Set(nodes('[data-message-author-role="user"][data-message-id]').map(n=>n.getAttribute("data-message-id")));
    button.click();
    const ackEnd=Math.min(Date.now()+12000,expires);
    while(Date.now()<ackEnd&&!interrupted){
      const project=location.pathname.match(/^\/g\/(g-p-[0-9a-f]{32})(?:-[A-Za-z0-9_-]+)?\/c\/([0-9a-f-]+)\/?$/);
      const standard=location.pathname.match(/^\/c\/([0-9a-f-]+)\/?$/);
      const observed=location.origin==="https://chatgpt.com"&&!location.search&&!location.hash
        ? (scope?(project?.[1]===scope?project[2]:null):standard?.[1]):null;
      if(destination&&observed!==destination)return {status:"worker_conversation_changed"};
      const users=nodes('[data-message-author-role="user"][data-message-id]').filter(n=>!knownUsers.has(n.getAttribute("data-message-id")));
      if(users.length>1)return {status:"user_moved"};
      if(observed&&uuid.test(observed)&&users.length===1){
        const user=users[0],id=user.getAttribute("data-message-id");
        const body=one('.whitespace-pre-wrap,.markdown',user)||user;
        if(uuid.test(id)&&(body.innerText||body.textContent||"").trim()===prompt)
          return {status:"observed",conversation:observed,user:id};
        return {status:"unmatched_bootstrap"};
      }
      if(document.visibilityState!=="visible" || nodes('[role="alert"],[role="dialog"],[data-testid="error-message"]').length)
        return {status:"attention_required"};
      await delay(200);
    }
    return {status:"uncertain_bootstrap"};
  } finally {
    for(const name of ["input","pointerdown","keydown"])document.removeEventListener(name,interrupt,true);
  }
}
