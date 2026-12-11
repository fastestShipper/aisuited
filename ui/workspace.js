"use strict";
const storedPrefsKey="aiSuited.tracker.preferences.v1";
let preferencesReady=false, pendingWrite=Promise.resolve(), toolsBusy=false;
let sourcePaths=[],practiceMode=false;

function snapshotPreferences() {
  // Las reglas de la carpeta de personalización no se guardan: el archivo es la fuente.
  return {version:1,metricIds:study.metricIds,rules:study.rules.filter(r=>!r.carpeta),lang:activeLang,
    activeFilter:study.base,activeDrill:study.drill,group:byId("group-dimension").value,filterName:study.title,
    appearance:paletteState(),theme:document.documentElement.dataset.theme,tourSeen:stored(preference.tour)==="1",
    amountUnit};
}
function saveStudyPreferences() {
  if(!preferencesReady)return Promise.resolve();
  const snapshot=snapshotPreferences(), serialized=JSON.stringify(snapshot);
  store(storedPrefsKey,serialized);
  pendingWrite=pendingWrite.catch(()=>{}).then(()=>invoke("set_preferences",{value:snapshot}));
  pendingWrite.catch(()=>setStatus("summary-error",tr("No se pudieron guardar las preferencias.")));
  return pendingWrite;
}
function preferenceData(raw) {
  if(!raw || raw.version!==1)return null;
  const rules=[];
  for(const source of Array.isArray(raw.rules)?raw.rules.slice(0,rulesLimit):[]) {
    try{
      if(typeof source?.id!=="string" || !/^custom-[a-f0-9]{24}$/.test(source.id))continue;
      if(rules.some(r=>r.id===source.id))continue;
      rules.push({id:source.id,...parseRule(storedDefinition(source))});
    }catch{ /* Una regla antigua incompatible no impide abrir la biblioteca. */ }
  }
  const metricIds=Array.isArray(raw.metricIds)
    ? [...new Set(raw.metricIds.filter(x=>typeof x==="string" && /^[a-zA-Z][a-zA-Z0-9_-]{0,79}$/.test(x)))].slice(0,200)
    : [...defStats];
  return {rules,metricIds,lang:raw.lang,theme:raw.theme,tourSeen:raw.tourSeen,appearance:raw.appearance,
    amountUnit:raw.amountUnit==null?null:readAmountUnit(raw.amountUnit),
    base:filtersValid(raw.activeFilter)?raw.activeFilter:{},drill:filtersValid(raw.activeDrill)?raw.activeDrill:{},
    group:Object.hasOwn(dimensions,raw.group)?raw.group:"game",title:typeof raw.filterName==="string"?raw.filterName.slice(0,90):""};
}
function localPrefs() {
  try{return preferenceData(JSON.parse(stored(storedPrefsKey)));}catch{return null;}
}
function applyPreferences(raw) {
  const p=raw || {metricIds:[...defStats],rules:[],theme:stored(preference.theme),lang:defaultLocale()};
  study.rules=p.rules;mergePersonalRules();study.metricIds=p.metricIds;study.base=p.base||{};study.drill=p.drill||{};study.title=p.title||"";
  byId("group-dimension").value=p.group||"game";filter.checked=Boolean(study.base.riverCallLost);
  datesFromFilter();
  restorePaletteState(p.appearance);
  chooseLanguage(p.lang||defaultLocale());
  setTheme(p.theme);
  // Las preferencias guardadas antes de la unidad de montos conservan la de este equipo.
  if(p.amountUnit && p.amountUnit!==amountUnit){
    setAmountUnit(p.amountUnit,false);store(amountUnitKey,p.amountUnit);
    window.dispatchEvent(new CustomEvent("amount-unit",{detail:p.amountUnit}));
  }
  if(typeof p.tourSeen==="boolean")store(preference.tour,p.tourSeen?"1":null);
}
function renderTournaments(items) {
  const target=byId("tournament-report");target.replaceChildren();
  if(!items.length){target.append(element("p",tr("Aún no hay torneos importados."),"subtle"));return;}
  const wrap=element("div",null,"report-scroll"),table=element("table",null,"report-table");
  const head=element("thead"),trHead=element("tr"),body=element("tbody");
  for(const title of ["Torneo","Unidad","Inversión","Cobrado","ROI","Puesto","Estado","Ajustar"])trHead.append(element("th",tr(title)));
  head.append(trHead);
  for(const row of items) {
    const line=element("tr"),name=element("td");
    const b=control(row.name||row.id,()=>{
      setBase({site:row.site,tournament:String(row.id)},row.name);byId("tools-dialog").close();showView("manos",true);
    },"text-action",false);
    if(row.name)b.title=row.name;
    name.append(b);line.append(name);
    const decimal=(n)=>n==null?"—":formatDecimal(n);
    for(const v of [row.currency||"—",decimal(row.investment),decimal(row.returned),row.roi==null?"—":decimal(row.roi)+" %",row.place||"—",tr(row.status)])line.append(element("td",v));
    const manual=element("td");
    if(row.officialInvestment==null || row.officialReturned==null || row.manualInvestment!=null || row.manualReturned!=null)manual.append(control("Ajustar",()=>editTournament(row)));
    line.append(manual);body.append(line);
  }
  table.append(head,body);wrap.append(table);target.append(wrap);
}
function editTournament(row) {
  const tools=byId("tools-dialog");tools.close();
  const body=showStudyDialog("Completar importes del torneo"),form=element("form",null,"builder-form");
  const inputs={};
  for(const [key,label,official,manual] of [
    ["investment","Inversión",row.officialInvestment,row.manualInvestment],
    ["returned","Cobrado",row.officialReturned,row.manualReturned],
  ]) {
    const field=element("input");field.type="number";field.step="any";field.min="0";
    field.value=official??manual??"";field.disabled=official!=null;
    inputs[key]=field;form.append(formField(label,field));
  }
  const currency=element("input");currency.type="text";currency.maxLength=5;currency.pattern="[A-Za-z]{3,5}";
  currency.value=row.currency||"";currency.readOnly=!!row.currency;form.prepend(formField("Unidad",currency));
  const submit=element("button",tr("Guardar"));submit.type="submit";
  form.append(submit);body.append(element("p",row.name||row.id),form);
  form.onsubmit=async e=>{
    e.preventDefault();submit.disabled=true;
    try{
      const data={site:row.site,id:row.id,currency:currency.value.trim().toUpperCase()};
      for(const [k,field] of Object.entries(inputs))data[k]=field.disabled || field.value===""?null:field.valueAsNumber;
      await invoke("set_tournament_amounts",data);
      byId("study-dialog").close();await openTools();
    }catch(err){setStatus("study-dialog-status",typeof err==="string"?tr(err):tr("No se pudo completar la operación."));}
    finally{submit.disabled=false;}
  };
}
async function reloadTools() {
  const [paths,tournaments,backupInfo]=await Promise.all([invoke("library_sources"),invoke("tournament_report"),invoke("backup_status")]);
  byId("backup-detail").textContent = backupInfo?.error?tr(backupInfo.error):backupInfo?.lastFile?tr("Última copia · {0}",backupInfo.lastFile):tr("Al guardar la primera copia se recuerda su destino para copias automáticas.");
  sourcePaths=paths;
  const sources=byId("source-list");sources.replaceChildren();
  if(!paths.length)sources.append(element("li",tr("Ninguna carpeta elegida."),"subtle"));
  for(const path of paths) {
    const row=element("li");row.append(element("span",path,"item-name"),control("Quitar",()=>runTools(async()=>{
      await invoke("remove_source",{path});await reloadTools();
    })));sources.append(row);
  }
  byId("source-refresh").disabled=!paths.length;
  renderTournaments(tournaments);
}
async function runTools(action) {
  if(toolsBusy)return;
  toolsBusy=true;
  const form=byId("tools-dialog");
  for(const b of form.querySelectorAll("button:not(form button)")) b.disabled=true;
  setStatus("tools-status",tr("Procesando…"));
  try{const message=await action();setStatus("tools-status",message||"");}
  catch(e){setStatus("tools-status",typeof e==="string"?tr(e):tr("No se pudo completar la operación."));}
  finally{
    toolsBusy=false;
    for(const b of form.querySelectorAll("button:not(form button)")) b.disabled=false;
    byId("source-refresh").disabled=!sourcePaths.length;
  }
}
function notifyCounts(counts) {
  if(!counts)return "";
  imported(counts,++state.importRequest);
  return importReport(counts);
}
async function openTools() {
  if(practiceMode)return;
  const modal=byId("tools-dialog");if(!modal.open)modal.showModal();
  await runTools(reloadTools);
}
byId("btn-library-tools").onclick=openTools;
byId("source-add").onclick=()=>runTools(async()=>{
  const c=await invoke("add_source");await reloadTools();return notifyCounts(c);
});
byId("source-refresh").onclick=()=>runTools(async()=>{
  const c=await invoke("refresh_sources");await reloadTools();return notifyCounts(c);
});
byId("backup").onclick=()=>runTools(async()=>{
  await saveStudyPreferences();
  const r=await invoke("library_backup");if(r)await reloadTools();return r?tr("Copia guardada · {0} manos · {1}",formatCount(r.hands),r.file):"";
});
byId("restore").onclick=()=>{
  const dialog=byId("restore-confirm");
  dialog.returnValue="cancel";dialog.showModal();
};
byId("restore-confirm").addEventListener("close",()=>{
  if(byId("restore-confirm").returnValue==="choose")void restoreLibrary();
});
function restoreLibrary(){return runTools(async()=>{
  await pendingWrite.catch(()=>{});
  const r=await invoke("library_restore");
  if(!r)return "";
  // Discard webview-only caches belonging to the previously open DB before loading the restored one.
  store(storedPrefsKey,null);store(preference.markPage,null);store(preference.theme,null);store(preference.tour,null);store(amountUnitKey,null);
  location.reload();
  return "";
});}
byId("theme-switch").addEventListener("change",()=>{void saveStudyPreferences();});
byId("tour-dialog").addEventListener("close",()=>{void saveStudyPreferences();});
byId("locale").onchange=e=>{
  chooseLanguage(e.target.value);
  // Recargar también si el guardado falla: varias vistas fijan sus textos al cargar.
  const reload=()=>location.reload();
  void saveStudyPreferences().then(reload,reload);
};
async function startWorkspace() {
  if(!window.__TAURI__?.core?.invoke){applyPreferences(localPrefs());return;}
  applyPreferences(localPrefs());
  try{
    practiceMode=await invoke("practice_active");
    if(practiceMode!== (sessionStorage.getItem("aiSuited.practice")==="1")) {
      markPracticeStorage(practiceMode);location.reload();return;
    }
    document.documentElement.dataset.practice=practiceMode?"true":"false";
    byId("practice-bar").hidden=!practiceMode;
    byId("practice-start").hidden=practiceMode;
    if(practiceMode) {
      for(const id of ["btn-import","btn-import-zone","btn-csv","btn-library-tools"])byId(id).disabled=true;
      tour.close();
    }
    const shown=activeLang;
    const p=preferenceData(await invoke("get_preferences"));
    if(p){
      applyPreferences(p);store(storedPrefsKey,JSON.stringify(snapshotPreferences()));
      // Otro perfil o una copia restaurada pueden traer otro idioma. Las vistas ya
      // dibujadas no se retraducen: recargar una vez con el idioma ya guardado aquí
      // (solo si el almacenamiento local lo conservó, para no recargar sin fin).
      if(activeLang!==shown && localPrefs()?.lang===activeLang){location.reload();return;}
    }
  }catch{setStatus("summary-error",tr("No se pudieron cargar las preferencias."));}
  preferencesReady=true;
  if(stored(preference.tour)==="1" && tour.open)tour.close();
  void refreshStudy();
  openRequestedHand();
  if(Object.keys(handFilter(filter.checked)).length)void showPage(0);
  if(practiceMode)return;
  try{
    const paths=await invoke("library_sources");
    if(paths.length){notifyCounts(await invoke("refresh_sources"));}
  }catch{setStatus("import-status",tr("No se pudieron actualizar las carpetas de historiales."));}
}
// `aisuited --mano ID --paso N` (lo usa el conector MCP) abre una vez esa mano en el replayer.
function openRequestedHand() {
  const request=sessionStorage.getItem("aiSuited.abrirMano");
  if(!request)return;
  sessionStorage.removeItem("aiSuited.abrirMano");
  if(practiceMode)return;
  try{
    const {id,paso}=JSON.parse(request);
    if(typeof id==="string" && id)void openHand(id,Number.isSafeInteger(paso) && paso>=0?paso:0,true);
  }catch{ /* Un pedido dañado no impide abrir la biblioteca. */ }
}
// Un agente con el conector MCP puede guardar filtros y estadísticas con esta ventana abierta:
// al volver a ella se incorporan las reglas y el orden del resumen, sin tocar la vista actual.
let externalRulesRequest=0;
// La biblioteca puede devolver las claves de un filtro en otro orden: se comparan ordenadas.
function sameData(a,b) {
  const sorted=(key,value)=>value && typeof value==="object" && !Array.isArray(value)
    ? Object.fromEntries(Object.keys(value).sort().map(k=>[k,value[k]])) : value;
  return JSON.stringify(a,sorted)===JSON.stringify(b,sorted);
}
async function adoptExternalRules() {
  if(!preferencesReady || practiceMode || document.hidden || !tauri?.core?.invoke)return;
  const token=++externalRulesRequest, write=pendingWrite;
  const library=sessionStorage.getItem("aiSuited.profileId")+"|"+sessionStorage.getItem("aiSuited.practice");
  try{
    await write.catch(()=>{});
    const p=preferenceData(await invoke("get_preferences"));
    // Si mientras tanto la ventana guardó algo o cambió de perfil o de biblioteca, lo que
    // tiene es más nuevo que lo leído: no se toca.
    if(!p || token!==externalRulesRequest || write!==pendingWrite || practiceMode ||
      library!==sessionStorage.getItem("aiSuited.profileId")+"|"+sessionStorage.getItem("aiSuited.practice"))return;
    // Las reglas de la carpeta de personalización no se guardan: se comparan solo las guardadas
    // y se vuelven a sumar después.
    const saved=study.rules.filter(r=>!r.carpeta);
    if(sameData(p.rules,saved) && sameData(p.metricIds,study.metricIds))return;
    study.rules=p.rules;mergePersonalRules();study.metricIds=p.metricIds;
    if(study.report)drawCards(study.report);
  }catch{ /* Si no se pueden leer, la ventana conserva lo que ya muestra. */ }
}
window.addEventListener("focus",adoptExternalRules);
function markPracticeStorage(active) {
  if(active) {
    sessionStorage.setItem("aiSuited.practice","1");
    sessionStorage.setItem("practice."+preference.tour,"1");
    sessionStorage.setItem("practice."+storedPrefsKey,JSON.stringify({version:1,lang:activeLang,
      theme:document.documentElement.dataset.theme,metricIds:defStats,rules:[],tourSeen:true}));
  } else {
    sessionStorage.removeItem("aiSuited.practice");
    for(const k of Object.keys(sessionStorage).filter(k=>k.startsWith("practice.aiSuited.")))sessionStorage.removeItem(k);
  }
}
async function switchPractice(active) {
  const button=byId(active?"practice-start":"practice-end");button.disabled=true;
  try{
    await saveStudyPreferences();
    const result=await invoke(active?"start_practice":"end_practice");
    if(result!==active)throw new Error();
    markPracticeStorage(active);location.reload();
  }catch{button.disabled=false;setStatus("summary-error",tr("No se pudo cambiar de biblioteca."));byId("help-dialog").close();}
}
byId("practice-start").onclick=()=>switchPractice(true);
byId("practice-end").onclick=()=>switchPractice(false);
void startWorkspace();

let studyPermissionRequest=0,previousPermission=null;
async function checkStudyPermission() {
  if(!tauri?.core?.invoke){document.documentElement.dataset.playState="available";return;}
  if(document.hidden)return;
  const token=++studyPermissionRequest;
  let allowed=false,queryFailed=false;
  try{allowed=await invoke("study_available");}catch{queryFailed=true;}
  if(token!==studyPermissionRequest)return;
  const previouslyBlocked=previousPermission===false;
  previousPermission=allowed===true;
  const blocked=!previousPermission;
  document.documentElement.dataset.playState=blocked?"blocked":"available";
  byId("play-lock").hidden=!blocked;
  if(blocked) {
    for(const dialog of document.querySelectorAll("dialog[open]")) dialog.close();
    byId("play-lock-message").textContent=tr(queryFailed?"No se pudo verificar el estado de estudio.":"Cierra el cliente de poker para retomar tu revisión.");
    document.activeElement?.blur();
  } else if(previouslyBlocked){location.reload();}
}
byId("retry-study").onclick=checkStudyPermission;
window.addEventListener("focus",checkStudyPermission);
document.addEventListener("visibilitychange",checkStudyPermission);
setInterval(checkStudyPermission,10000);
void checkStudyPermission();
