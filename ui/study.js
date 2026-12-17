"use strict";

const defStats = ["vpip", "pfr", "threeBet", "bbDefend"];
const dimensions = {
  game:"Modalidad", site:"Sala", position:"Posición", stake:"Nivel", format:"Formato",
  tournament:"Torneo", currency:"Unidad", tableSize:"Jugadores",period:"Mes",
};
const streetNames = {preflop:"Preflop",flop:"Flop",turn:"Turn",river:"River"};
const actionNames = {x:"Check",c:"Call",b:"Bet",r:"Raise",f:"Fold",xc:"Check-call",xr:"Check-raise",xf:"Check-fold",bc:"Bet-call",bf:"Bet-fold"};
const outcomes = {won:"Gané",lost:"Perdí",even:"Quedé a cero"};
const spotDefaults = [
  {name:"Pagué river y perdí", filter:{riverCallLost:true}},
  {name:"Check-call flop → check-raise turn", filter:{streetActions:{flop:"xc",turn:"xr"}}},
  {name:"Pagué un steal de BTN desde BB", filter:{stat:"bbCallBtnSteal",sample:"cases"}},
];
const study = {
  base:{}, drill:{}, title:"", catalog:new Map(), report:null, dimensions:{},
  metricIds:[...defStats], rules:[], groupPage:0, reportRequest:0, busy:false,
};
const groupSize = 15;
function element(tag,text,className) {
  const node = document.createElement(tag);
  if (text != null) node.textContent = text;
  if (className) node.className = className;
  return node;
}
// `translate=false` para textos que ya vienen traducidos o que son datos del historial
// (nombres de torneo, unidades): tr() les quitaría los «{1}» o traduciría un nombre.
function control(text,action,className,translate=true) {
  const button = element("button",translate?tr(text):text,className);
  button.type = "button";
  button.addEventListener("click",action);
  return button;
}
function option(value,label) {
  const el = element("option",label);
  el.value = value;
  return el;
}
function formatCount(n) { return numberFormatter().format(n); }
function selectionCount(n) {
  return n === 1 ? tr("1 mano en la selección") : tr("{0} manos en la selección",formatCount(n));
}
function formatDecimal(n,sign=false) {
  return numberFormatter({maximumFractionDigits:2,signDisplay:sign?"exceptZero":"auto"}).format(n);
}
function displayValue(key,val) {
  if (val == null || val === "" || val === "unknown") return tr("Sin dato");
  const labels = {tournament:"Torneo",cash:"Cash",chips:"Fichas",pokerstars:"PokerStars",gg:"GGPoker",ipoker:"iPoker",coinpoker:"CoinPoker",wpn:"WPN"};
  if (key==="outcome") return tr(outcomes[val] ?? val);
  if (key==="sample") return tr(val==="cases"?"Casos":"Oportunidades");
  if (key==="stat") return metricName(val);
  // Solo se traducen las etiquetas propias; el resto es un dato del historial.
  return labels[val] ? tr(labels[val]) : String(val);
}
function metricName(id) { return metricTitle(study.catalog.get(id)??{id,label:id}); }
function detailLabel(k) {
  const [type,param,size]=k.split(":");
  const names={utg:"UTG",spin:"Spin & Go",ip:"IP",oop:"OOP",srp:tr("Bote con una subida preflop"),cold3:"Cold call vs 3bet",fiveBet:"5bet",jam3:"3bet shove",jam4:"4bet shove",uncontested:tr("Robo sin oposición"),defend:"Call / 3bet",raisedAfterLimp:"Limp vs raise",missedFlush:tr("Proyecto de color fallido"),vsset:"vs set",vsflush:"vs flush",
    fourBetPot:tr("Bote 4bet"),squeezePot:tr("Bote de squeeze"),delayedCbet:tr("C-bet retrasada"),limpBehind:tr("Limp detrás de otro limp"),callRaise:tr("Call a una subida preflop"),
    missedStraight:tr("Proyecto de escalera fallido"),missedDraw:tr("Proyecto fallido"),heroCall:"Hero call",heroFold:"Hero fold",multiway:tr("Bote multiway"),headsUp:tr("Bote heads-up"),
    open:"vs open",limper:"vs limp",vs3bet:"vs 3bet",called:"Bet → call",donk:"Donk",xrCbet:"Check-raise vs c-bet",foldXR:"Fold vs check-raise",callXR:"Call vs check-raise",raiseXR:"Raise vs check-raise",foldShove:"Fold vs shove",raiseShove:"Raise vs shove",facingShove:"vs shove",bet:"Bet",cbet:"C-bet",
    callTop:"Call · top pair",callSecond:"Call · second pair",topPair:"Top pair",secondPair:"Second pair",overpair:"Overpair",flush:"Flush",aceHigh:"A high",set:"Set",
    twoPair:tr("Dobles parejas"),trips:"Trips",threeKind:tr("Trío"),straight:tr("Escalera"),fullHouse:"Full house",flushDraw:tr("Proyecto de color"),straightDraw:tr("Proyecto de escalera"),oesd:tr("Proyecto de escalera abierto"),gutshot:"Gutshot",facingXR:"vs check-raise",facingRaise:"Bet → raise",shoveCalled:tr("All-in pagado"),facingDonk:tr("Donk en contra"),facingProbe:tr("Probe en contra"),facingOverbet:tr("Overbet en contra"),facingSqueeze:tr("Frente a un squeeze"),callSqueeze:tr("Call a un squeeze"),foldSqueeze:tr("Fold a un squeeze"),callFourBet:tr("Call a un 4-bet"),noFlop:tr("Sin ver el flop"),bvb:tr("Ciega contra ciega"),limpCall:"Limp-call",limpRaise:"Limp-raise",riverBluff:tr("Farol en el river")};
  if(type==="raiseTo")return "Raise → "+Number(param)/100+" bb";
  if(type==="vsPair")return "vs "+param+param;
  if(type==="players")return tr("{0} jugadores en el flop",param);
  if(type==="potGt"||type==="potLt")return tr("Bote final")+(type==="potGt"?" > ":" < ")+param+" bb";
  if(type==="lt"||type==="gt")return "Stack "+(type==="lt"?"< ":"> ")+param+" bb";
  return [names[type],param==="last"||param==="any"?"":streetNames[param]||param?.toUpperCase(),size].filter(Boolean).join(" · ");
}
function validDetail(v) {
  if(typeof v!=="string")return false;
  return /^(?:utg|spin|ip|oop|srp|callTop|callSecond|cold3|fiveBet|jam[34]|uncontested|defend|raisedAfterLimp|missedFlush|vsset|vsflush|fourBetPot|squeezePot|delayedCbet|limpBehind|callRaise|missedStraight|missedDraw|heroCall|heroFold|limpCall|limpRaise|riverBluff|facingSqueeze|callSqueeze|foldSqueeze|callFourBet|noFlop|bvb|(?:multiway|headsUp):(?:flop|turn|river)|players:[3-9]|pot(?:Gt|Lt):[1-9]\d{0,4}|(?:open|limper|vs3bet):(?:btn|sb|bb|co|mp1|mp2|ep|utg)|(?:called|shoveCalled):(?:any|preflop|flop|turn|river)|facingDonk:(?:any|flop|turn|river)|facingOverbet:(?:any|flop|turn|river)|facingProbe:(?:any|turn|river)|donk:(?:turn|river)|(?:xrCbet|foldXR|callXR|raiseXR):(?:any|flop|turn|river)|(?:foldShove|raiseShove|facingShove):(?:any|preflop|flop|turn|river)|(?:topPair|secondPair|overpair|flush|aceHigh|set|twoPair|trips|threeKind|straight|fullHouse):(?:flop|turn|river|last)|(?:flushDraw|straightDraw|oesd|gutshot):(?:flop|turn|any)|(?:facingXR|facingRaise):(?:any|flop|turn|river)|vsPair:[2-9TJQKA]|(?:lt|gt):[1-9]\d{0,4}|raiseTo:[1-9]\d{0,6}|(?:bet|cbet):(?:flop|turn|river|any):(?:[12]\/3|[1-9]\d{0,4}%))$/.test(v);
}

function filterLabel(f) {
  const items = [];
  for (const [key,val] of Object.entries(f)) {
    // Los filtros que devuelve la biblioteca traen sus campos vacíos: no son condiciones.
    if(val==null||val===""||(val===false&&key!=="threeBetPot")||(Array.isArray(val)&&!val.length))continue;
    if(["all","any","exclude"].includes(key)) {
      const sep=key==="any"?tr(" o "):tr(" y ");
      items.push((key==="exclude"?tr("Excluir")+" ":"")+"("+val.map(filterLabel).join(sep)+")");
    }
    else if(key==="namedPko")items.push(tr("PKO en el nombre del torneo"));
    else if(key==="details")items.push(...val.map(detailLabel));
    else if(key==="wager"){
      const [play,street,size]=val.split(":");
      const names={allin:"All-in",shove:"Shove",callShove:"Call vs all-in",overbet:"Overbet",bet:"Bet",call:"Call"};
      items.push([streetNames[street],names[play],size].filter(Boolean).join(" · "));
    }
    else if(key==="stackBb")items.push(tr("Stack inicial")+" "+(val[0]===val[1]?val[0]:val.join("–"))+" bb");
    else if(key==="potMinBb")items.push(tr("Bote mínimo")+" "+val+" bb");
    else if(key==="threeBetPot")items.push(tr(val?"Bote 3bet":"Sin botes 3bet"));
    else if(key==="handIds")items.push(tr("{0} manos elegidas",formatCount(val.length)));
    else if (key==="streetActions") for (const [street,action] of Object.entries(val)) items.push(`${streetNames[street]} · ${actionNames[action] ?? action}`);
    else if (key==="riverCallLost" && val) items.push(tr("Pagué river y perdí"));
    else if (key==="from" || key==="to") items.push(`${tr(key==="from"?"Desde":"Hasta")} ${new Date((key==="to"?val-1:val)*1000).toLocaleDateString(activeLang)}`);
    else items.push(displayValue(key,val));
  }
  return items.join(" · ");
}
// Las fechas van en la hora de este equipo, como Sesiones y la curva: un día empieza a su
// medianoche local (con el cambio de hora, un día puede durar 23 o 25 horas).
function formatDay(input,end) {
  const parts = /^(\d{4})-(\d{2})-(\d{2})$/.exec(input||"");
  if (!parts) return null;
  const day = new Date(2000,0,1);
  day.setFullYear(+parts[1],parts[2]-1,+parts[3]+(end?1:0));
  const start = day.getTime()/1000;
  return Number.isFinite(start) ? start : null;
}
function localDay(seconds) {
  const day = new Date(seconds*1000);
  return String(day.getFullYear()).padStart(4,"0")+"-"+String(day.getMonth()+1).padStart(2,"0")+"-"+String(day.getDate()).padStart(2,"0");
}
function datesFromFilter() {
  byId("date-from").value = study.base.from == null ? "" : localDay(study.base.from);
  byId("date-to").value = study.base.to == null ? "" : localDay(study.base.to-1);
  const dates = {};
  for (const key of ["from","to"]) if (study.base[key] != null) dates[key] = study.base[key];
  byId("period-value").textContent = filterLabel(dates) || tr("Todo el historial");
}
function handFilter(river) {
  const result = mergeFilters(study.base,study.drill);
  if (river) result.riverCallLost=true;
  return result;
}
function sameCondition(x,y) { return JSON.stringify(x)===JSON.stringify(y); }
function mergeFilters(a,b) {
  if(!Object.keys(a).length)return {...b};
  if(!Object.keys(b).length)return {...a};
  // Solo un valor distinto en la misma clave exige combinar con «all». Cada desglose
  // repite formato y unidad: anidarlo vaciaba las fechas de arriba (el selector
  // mostraba «Todo el historial» con el período aún activo) y, tras unos pocos
  // desgloses, superaba la profundidad que admite la biblioteca.
  if(Object.keys(a).some(k=>Object.hasOwn(b,k) && !sameCondition(a[k],b[k])))return {all:[a,b]};
  return {...a,...b};
}
function setBase(value,title="",edge) {
  study.base = value;
  study.drill = {};
  study.title = title;
  study.groupPage = 0;
  filter.checked = Boolean(value.riverCallLost);
  datesFromFilter();
  void saveStudyPreferences();
  void refreshStudy();
  return showPage(0,edge);
}
function setDrill(value) {
  study.drill = value;
  void saveStudyPreferences();
  showSelection();
  void showPage(0);
  showView("manos", true);
}
function showSelection() {
  const label = filterLabel(handFilter(filter.checked));
  byId("study-selection").hidden = !label;
  byId("selection-label").textContent = [study.title,label].filter(Boolean).join(" · ");
}
function drawCards(report) {
  const grid = byId("stat-grid");
  grid.replaceChildren();
  for (const id of study.metricIds) {
    const metric = report.stats.find(stat=>stat.id===id);
    const custom = study.rules.find(rule=>rule.kind==="stat" && rule.id===id);
    if (!metric && !custom) continue;
    const card = element("article",null,"stat-card");
    const heading=element("h3",metric?metricName(id):custom.name);
    const value=element("strong","—","stat-value");
    const detail=element("div",null,"stat-detail");
    card.append(heading,value,detail);
    grid.append(card);
    function populate(cases,opportunities,onCases,onOpp,description) {
      value.textContent = opportunities?formatDecimal(100*cases/opportunities)+" %":"—";
      const caseBtn=control(tr("{0} casos",formatCount(cases)),onCases,"text-action",false);
      const oppBtn=control(tr("{0} oportunidades",formatCount(opportunities)),onOpp,"text-action",false);
      caseBtn.disabled = !cases; oppBtn.disabled = !opportunities;
      detail.replaceChildren(caseBtn,element("span","/"),oppBtn);
      if (description) card.title=description;
      if (opportunities>0 && metric?.minimumSample>opportunities) card.append(element("small",tr("Muestra pequeña"),"subtle"));
    }
    if (metric) {
      populate(metric.cases,metric.opportunities,
        ()=>setDrill({stat:id,sample:"cases"}),()=>setDrill({stat:id,sample:"opportunities"}),metricDescription(metric));
      const wikiKeys={vpip:"vpip",pfr:"pfr",threeBet:"threebet",btnOpen:"btnopen",bbDefend:"bbdefend",sbDefend:"sbdefend"};
      if (wikiKeys[id]) {
        const link=control(tr("Definición"),()=>window.abrirLectura(wikiKeys[id]),"text-action");
        card.append(link);
      }
    } else {
      const request=study.reportRequest;
      const opp=mergeFilters(study.base,custom.base);
      const hit=mergeFilters(opp,custom.event);

      Promise.all([countHands(hit),countHands(opp)]).then(([c,o])=>{
        if (request===study.reportRequest) populate(c,o,()=>setDrill(mergeFilters(custom.base,custom.event)),()=>setDrill(custom.base),custom.description);
      }).catch(()=>{detail.textContent=tr("No se pudo calcular.");});
    }
  }
  // Inicio muestra una lista compacta de estos mismos números.
  window.dispatchEvent(new Event("stats-drawn"));
}
function drawGroups(report) {
  const tbody=byId("groups-body"), dim=byId("group-dimension").value;
  tbody.replaceChildren();
  byId("group-heading").textContent=tr(dimensions[dim]);
  for (const group of report.groups) {
    const row=element("tr"), name=element("td");
    const drill={[dim]:group[dim],format:group.format,currency:group.currency};
    if (group.tournament && group.site){drill.tournament=group.tournament;drill.site=group.site;}
    const open=control(displayValue(dim,group[dim]),()=>setBase(mergeFilters(study.base,drill)),"text-action",false);
    if (group[dim]==null || group[dim]==="") open.disabled=true;
    name.append(open);
    const context=[group.format && dim!=="format"?displayValue("format",group.format):"",group.site && group.tournament?displayValue("site",group.site):"",group.tournament && dim!=="tournament"?"#"+group.tournament:""].filter(Boolean);
    if(context.length)name.append(element("small",context.join(" · "),"group-context"));
    const unit=displayValue("currency",group.currency);
    const result=element("td",group.result==null?"—":formatDecimal(group.result,true));
    if(group.result) result.className=group.result>0?"is-win":"is-loss";
    row.append(name,element("td",unit),element("td",formatCount(group.hands)),result,
      element("td",group.bb100==null?"—":formatDecimal(group.bb100,true)));
    for(const key of ["showdownBb","nonShowdownBb","aggressionFactor","aggressionFrequency"]){
      row.append(element("td",group[key]==null?"—":formatDecimal(group[key])+(key==="aggressionFrequency"?" %":"")));
    }
    tbody.append(row);
  }
  byId("report-empty").hidden=report.groups.length>0;
  byId("group-pager").hidden=!study.groupPage && !report.hasMoreGroups;
  byId("group-prev").disabled=study.groupPage===0;
  byId("group-next").disabled=!report.hasMoreGroups;
  byId("group-page").textContent=String(study.groupPage+1);
}
async function refreshStudy() {
  const request=++study.reportRequest;
  const dimension=byId("group-dimension").value;
  setStatus("summary-error","");
  showSelection();
  byId("summary").setAttribute("aria-busy","true");
  try {
    const report=await invoke("study_report",{filter:{...study.base,groupBy:dimension,groupOffset:study.groupPage*groupSize,groupLimit:groupSize}});
    if(request!==study.reportRequest)return;
    study.report=report;
    for (const stat of report.stats) study.catalog.set(stat.id,stat);
    byId("summary-meta").textContent=selectionCount(report.hands);
    byId("legacy-notice").hidden=!report.legacyHands;
    if(report.legacyHands) byId("legacy-notice").textContent=tr("{0} manos antiguas tienen datos parciales. Reimporta los historiales para completar los reportes.",formatCount(report.legacyHands));
    const firstVisit=report.hands===0 && !Object.keys(study.base).length;
    // Con la biblioteca vacía, la zona de importación ocupa el centro de Inicio;
    // después vive en Sesiones. Los avisos de importación se leen en cualquier vista.
    document.documentElement.dataset.library=firstVisit?"empty":"ready";
    const zone=byId("drop-zone"),destination=byId(firstVisit?"first-import":"library-import");
    if(zone.parentElement!==destination)destination.append(zone);
    byId("stat-grid").hidden=firstVisit;
    drawCards(report);drawGroups(report);
    window.dispatchEvent(new CustomEvent("study-report",{detail:report}));
  } catch {
    if(request!==study.reportRequest)return;
    study.report=null;
    window.dispatchEvent(new Event("study-error"));
    byId("stat-grid").replaceChildren();byId("groups-body").replaceChildren();
    byId("summary-meta").textContent="";byId("group-pager").hidden=true;byId("legacy-notice").hidden=true;
    setStatus("summary-error",tr("No se pudo cargar el reporte."));
    byId("summary-error").append(" ",control("Reintentar",refreshStudy,"text-action"));
  } finally { if(request===study.reportRequest) byId("summary").removeAttribute("aria-busy"); }
}
async function countHands(value) { return invoke("study_count",{filter:value}); }
function showStudyDialog(title) {
  const modal=byId("study-dialog"),body=byId("study-dialog-body");
  byId("study-dialog-title").textContent=tr(title);
  setStatus("study-dialog-status","");
  body.replaceChildren();
  if(!modal.open) modal.showModal();
  return body;
}
function changeDates() {
  const base={...study.base}, begin=formatDay(byId("date-from").value,false), end=formatDay(byId("date-to").value,true);
  if(begin!=null && end!=null && begin>=end) {setStatus("summary-error",tr("El final del período debe ser posterior al inicio."));return;}
  delete base.from;delete base.to;
  if(begin!=null)base.from=begin;
  if(end!=null)base.to=end;
  setBase(base);
}
window.personalStudy={handFilter,refreshStudy};
byId("group-dimension").onchange=()=>{study.groupPage=0;void saveStudyPreferences();refreshStudy();};
byId("group-prev").onclick=()=>{if(study.groupPage){study.groupPage--;refreshStudy();}};
byId("group-next").onclick=()=>{if(study.report?.hasMoreGroups){study.groupPage++;refreshStudy();}};
byId("date-from").onchange=changeDates;byId("date-to").onchange=changeDates;
byId("clear-study").onclick=()=>setBase({});
filter.addEventListener("change",()=>{
  if(!filter.checked && study.base.riverCallLost){const f={...study.base};delete f.riverCallLost;setBase(f);}
  else showSelection();
});
byId("btn-guide").addEventListener("click",()=>{byId("help-dialog").close();window.abrirLectura("glosario");});
window.addEventListener("library-changed",()=>{study.groupPage=0;refreshStudy();});

const rulesLimit=100;
function formField(label,input) {
  const wrap=element("label",tr(label));wrap.append(input);return wrap;
}
function selectField(label,options,initial) {
  const input=element("select");
  for(const [value,text] of options) input.append(option(value,tr(text)));
  input.value=initial ?? "";
  return {input,wrap:formField(label,input)};
}
function ruleFilterForm(initial={},atajo=false) {
  const fields=element("div",null,"form-grid"), values={};
  function choice(key,label,options) {
    if(typeof initial[key]==="string" && initial[key] && !options.some(([code])=>code===initial[key]))options=[...options,[initial[key],String(initial[key])]];
    const {input,wrap}=selectField(label,[["","Cualquiera"],...options],initial[key]);
    values[key]=input;fields.append(wrap);
  }
  function typed(key,label) {
    const input=element("input");input.type="text";input.maxLength=96;
    input.value=initial[key]??"";values[key]=input;fields.append(formField(label,input));
  }
  choice("game","Modalidad",["NLHE","PLO4","PLO5","PLO6","PLO4 Hi/Lo"].map(v=>[v,v]));
  choice("format","Formato",[["cash","Cash"],["tournament","Torneo"]]);
  choice("site","Sala",[["pokerstars","PokerStars"],["gg","GGPoker"],["ipoker","iPoker"],["wpn","WPN"],["coinpoker","CoinPoker"]]);
  choice("position","Posición",["BTN","SB","BB","CO","MP2","MP1","EP"].map(v=>[v,v]));
  choice("outcome","Resultado",Object.entries(outcomes));
  choice("stat","Estadística",[...study.catalog].map(([id,m])=>[id,metricTitle(m)]));
  choice("sample","Muestra",[["cases","Casos"],["opportunities","Oportunidades"]]);
  values.sample.disabled=!values.stat.value;
  values.stat.onchange=()=>{values.sample.disabled=!values.stat.value;if(!values.stat.value)values.sample.value="";};
  typed("startingHand","Manos iniciales (AA, KK, AKs…)");typed("stake","Nivel");typed("currency","Unidad");typed("tournament","ID de torneo");
  for (const [key,label,stored] of [
    ["stackLow","Stack mínimo (bb)",initial.stackBb?.[0]],
    ["stackHigh","Stack máximo (bb)",initial.stackBb?.[1]],
    ["potMinBb","Bote mínimo (bb)",initial.potMinBb],
  ]) {
    typed(key,label);
    Object.assign(values[key],{type:"number",min:key==="stackLow"?"0":"1",max:"100000",value:stored??""});
  }
  choice("threeBetPot","Bote 3bet",[["yes","Bote 3bet"],["no","Sin botes 3bet"]]);
  values.threeBetPot.value=initial.threeBetPot==null?"":initial.threeBetPot?"yes":"no";
  const pko=element("input");pko.type="checkbox";pko.checked=!!initial.namedPko;
  const pkoLabel=element("label",null,"check");pkoLabel.append(pko,tr("PKO en el nombre del torneo"));fields.append(pkoLabel);
  // Los importes que vienen de la búsqueda o de un atajo compartido
  // conservan su valor exacto al abrir el editor.
  if(atajo || initial.wager) {
    const wagers=["allin","shove","callShove","overbet"].flatMap(play=>
      ["any",...Object.keys(streetNames)].map(street=>play+":"+street));
    if(initial.wager && !wagers.includes(initial.wager))wagers.push(initial.wager);
    choice("wager","Apuesta",wagers.map(wager=>[wager,filterLabel({wager})]));
  }
  const details=(initial.details||[]).map(k=>{
    const input=element("input");input.type="checkbox";input.checked=true;
    const label=element("label",null,"check");label.append(input,detailLabel(k));fields.append(label);
    return {k,input};
  });
  const combined={all:[...(initial.all||[])],any:[...(initial.any||[])],exclude:[...(initial.exclude||[])]};
  const combine=element("details"),combineSummary=element("summary",tr("Combinar filtros"));
  const clauses=element("div",null,"vertical");
  const presets=[...spotDefaults,...study.rules.filter(r=>r.kind==="filter")];
  function drawClauses() {
    clauses.replaceChildren();
    for(const [key,title] of [["all","Todos"],["any","Cualquiera de"],["exclude","Excluir"]]){
      for(const [i,rule] of combined[key].entries()){
        const row=element("div",null,"rule-row");
        row.append(element("span",tr(title)+" · "+filterLabel(rule),"item-name"),control("Quitar",()=>{
          combined[key].splice(i,1);drawClauses();combine.dispatchEvent(new Event("input",{bubbles:true}));
        }));clauses.append(row);
      }
    }
  }
  const op=selectField("Condición",[["all","Todos"],["any","Cualquiera de"],["exclude","Excluir"]],"all");
  const choices=selectField("Filtro",presets.map((r,i)=>[String(i),r.name]),"0");
  const controls=element("div",null,"scope-controls");
  controls.append(op.wrap,choices.wrap,control("Añadir condición",()=>{
    if(Object.values(combined).flat().length>=12)return;
    const r=presets[Number(choices.input.value)];if(!r)return;
    combined[op.input.value].push(r.filter);drawClauses();combine.dispatchEvent(new Event("input",{bubbles:true}));
  }));
  combine.append(combineSummary,clauses,controls);drawClauses();
  const sequence=element("div",null,"form-grid"),streets={};
  for(const [street,label] of Object.entries(streetNames)) {
    const {input,wrap}=selectField(label,[["","Cualquiera"],...Object.entries(actionNames)],initial.streetActions?.[street]);
    streets[street]=input;sequence.append(wrap);
  }
  const river=element("input");river.type="checkbox";river.checked=!!initial.riverCallLost;
  const strict=element("label");strict.append(river," ",tr("Pagué river y perdí"));
  const result=element("div",null,"vertical");
  const title=element("h3",tr("Mi secuencia de acciones"));
  if(atajo){
    const primary=element("div",null,"form-grid"),more=element("details");
    for(const key of ["position","outcome","stat","sample"])primary.append(values[key].closest("label"));
    more.append(element("summary",tr("Más condiciones")),fields,combine);
    result.append(primary,title,sequence,strict,more);
  } else result.append(fields,title,sequence,strict,combine);
  function read() {
    const f={};
    for(const [key,input] of Object.entries(values)) if(input.value.trim() && !input.disabled) f[key]=input.value.trim();
    const kept=details.filter(d=>d.input.checked).map(d=>d.k);
    if(kept.length)f.details=kept;
    if (pko.checked) f.namedPko=true;
    if (f.stackLow || f.stackHigh) f.stackBb=[Number(f.stackLow||0),Number(f.stackHigh||100000)];
    delete f.stackLow;delete f.stackHigh;
    if (f.potMinBb) f.potMinBb=Number(f.potMinBb);
    if (f.threeBetPot) f.threeBetPot=f.threeBetPot==="yes";
    if(f.stat && !f.sample) f.sample="cases";
    const actions={};
    for(const [s,input] of Object.entries(streets)) if(input.value) actions[s]=input.value;
    if(Object.keys(actions).length)f.streetActions=actions;
    if(river.checked)f.riverCallLost=true;
    for(const key of ["from","to","tableSize","period"])if(initial[key]!=null)f[key]=initial[key];
    for(const [k,list] of Object.entries(combined))if(list.length)f[k]=[...list];
    if(f.startingHand?.includes(",")){
      const hands=[...new Set(f.startingHand.split(",").map(v=>v.trim()).filter(Boolean))];
      delete f.startingHand;
      const disjunction={any:hands.map(startingHand=>({startingHand}))};
      if(hands.length)f.all=[...(f.all||[]),disjunction];
    }
    return f;
  }
  return {node:result,read};
}
function filtersValid(f,depth=0,budget={n:0}) {
  if(depth>4 || ++budget.n>32 || !f || Object.getPrototypeOf(f)!==Object.prototype)return false;
  for(const [key,v] of Object.entries(f)) {
    if(["all","any","exclude"].includes(key)) {
      if(!Array.isArray(v) || !v.length || !v.every(child=>filtersValid(child,depth+1,budget)))return false;
    } else if(key==="startingHand"){if(typeof v!=="string" || !/^[2-9TJQKA]{2}[so]?$/.test(v))return false;}
    else if(key==="streetActions") {
      if(!v || Object.getPrototypeOf(v)!==Object.prototype ||
        !Object.entries(v).every(([s,a])=>Object.hasOwn(streetNames,s)&&typeof a==="string"&&Object.hasOwn(actionNames,a)))return false;
    } else if(key==="details"){
      if(!Array.isArray(v)||!v.length||v.length>10||!v.every(validDetail))return false;
    } else if(key==="wager"){
      if(typeof v!=="string" || !/^(?:(?:allin|shove|callShove|overbet):(?:any|preflop|flop|turn|river)|(?:bet|call):(?:preflop|flop|turn|river):[1-9]\d{0,4}bb|bet:(?:preflop|flop|turn|river):[1-9]\d{0,4}%)$/.test(v))return false;
    } else if(key==="stackBb"){
      if(!Array.isArray(v)||v.length!==2||!v.every(Number.isInteger)||v[0]<0||v[0]>v[1]||v[1]<1||v[1]>100000)return false;
    } else if(key==="potMinBb"){if(!Number.isInteger(v)||v<1||v>100000)return false;}
    else if(key==="namedPko"){if(v!==true)return false;}
    else if(key==="threeBetPot"){if(typeof v!=="boolean")return false;}
    else if(key==="riverCallLost"){if(typeof v!=="boolean")return false;}
    else if(key==="from" || key==="to"){if(!Number.isSafeInteger(v) || Math.abs(v)>253402300799)return false;}
    else if(key==="tableSize"){if(!Number.isInteger(v)||v<2||v>16)return false;}
    else if(key==="stat"){if(typeof v!=="string" || !/^[a-zA-Z][a-zA-Z0-9_]{0,79}$/.test(v))return false;}
    else if(key==="outcome"){if(!Object.hasOwn(outcomes,v))return false;}
    else if(key==="sample"){if(!["cases","opportunities"].includes(v))return false;}
    else if(Object.hasOwn(dimensions,key)){if(typeof v!=="string" || !v.trim()||v.length>96)return false;}
    else return false;
  }
  return !(f.sample&&!f.stat || f.from!=null && f.to!=null && f.from>=f.to);
}
function incompatibleDimensions(a,b) {
  // A stat sample may intersect another stat (for example VPIP / PFR). Only dimensions with
  // a single possible value per hand can demonstrate a contradiction without querying data.
  for(const k of [...Object.keys(dimensions),"outcome","startingHand"])
    if(a[k]!=null && b[k]!=null && a[k]!==b[k])return true;
  return Math.max(a.from??-Infinity,b.from??-Infinity)>=Math.min(a.to??Infinity,b.to??Infinity);
}
function parseRule(raw) {
  if(!raw || Object.getPrototypeOf(raw)!==Object.prototype || raw.schema!=="aiSuited.study-rule/v1" ||
    !["filter","stat"].includes(raw.kind) || typeof raw.name!=="string" || !raw.name.trim() ||
    raw.name.length>90 || (raw.description!=null && (typeof raw.description!=="string"||raw.description.length>320)) ||
    (raw.author!=null && (typeof raw.author!=="string"||raw.author.length>90))) throw new Error(tr("Definición de regla inválida."));
  const allowed=raw.kind==="stat"?["base","event"]:["filter"];
  const keys=["schema","kind","name","description","author",...allowed];
  if(Object.keys(raw).some(k=>!keys.includes(k)) || allowed.some(k=>!filtersValid(raw[k])))throw new Error(tr("Condiciones no admitidas."));
  if(raw.kind==="stat" && !Object.keys(raw.event).length)throw new Error(tr("El evento debe acotar las oportunidades."));
  if(raw.kind==="stat" && incompatibleDimensions(raw.base,raw.event))throw new Error(tr("Las condiciones se contradicen."));
  return Object.fromEntries(keys.filter(k=>Object.hasOwn(raw,k)).map(k=>[k,raw[k]]));
}
function storedDefinition(rule) {
  const {id,carpeta,...exported}=rule;
  return exported;
}
function ruleId() {
  const bytes=crypto.getRandomValues(new Uint8Array(12));
  return "custom-"+Array.from(bytes,x=>x.toString(16).padStart(2,"0")).join("");
}
async function installRule(raw,validateBackend=true) {
  const r=parseRule(raw);
  if(study.rules.filter(x=>!x.carpeta).length>=rulesLimit)throw new Error(tr("La colección está llena."));
  if(validateBackend) {
    if(r.kind==="filter")await countHands(r.filter);
    else await Promise.all([countHands(r.base),countHands(mergeFilters(r.base,r.event))]);
  }
  const id=ruleId();study.rules.push({id,...r});
  if(r.kind==="stat")study.metricIds.push(id);
  try { await saveStudyPreferences(); }
  catch(err) {
    study.rules=study.rules.filter(x=>x.id!==id);
    study.metricIds=study.metricIds.filter(value=>value!==id);
    store(storedPrefsKey,JSON.stringify(snapshotPreferences()));
    throw err;
  }
  if(study.report)drawCards(study.report);
}
function openBuilder(seed={},onSaved=openSpots) {
  const isStat=seed.kind==="stat";
  const body=showStudyDialog(isStat?"Crear estadística":"Crear filtro");
  const name=element("input");name.type="text";name.required=true;name.maxLength=90;name.value=seed.name||"";
  const description=element("input");description.type="text";description.maxLength=320;description.value=seed.description||"";
  const author=element("input");author.type="text";author.maxLength=90;author.value=seed.author||"";
  const meta=element("div",null,"form-grid");meta.append(formField("Nombre",name),formField("Descripción",description),formField("Autor",author));
  const form=element("form",null,"builder-form");
  const f=ruleFilterForm((isStat?seed.base:seed.filter) || {});
  const event=isStat?ruleFilterForm(seed.event||{}):null;
  form.append(meta,element("h3",tr(isStat?"¿Cuándo hubo oportunidad?":"Manos que cumplen")),f.node);
  if(event)form.append(element("h3",tr("¿Qué ocurrió?")),event.node);
  const preview=element("output",tr("Calculando muestra…"));
  const actions=element("div",null,"actions");
  if(!isStat)actions.append(control("Ver manos",()=>{
    const value=f.read();
    if(!filtersValid(value)){setStatus("study-dialog-status",tr("Condiciones no admitidas."));return;}
    setBase(value,name.value);byId("study-dialog").close();showView("manos",true);
  }));
  const save=element("button",tr("Guardar"));save.type="submit";actions.append(save);
  form.append(preview,actions);body.append(form);
  let sequence=0,timer;
  function update() {
    const seq=++sequence;clearTimeout(timer);
    preview.textContent=tr("Calculando muestra…");
    timer=setTimeout(async()=>{
      if(!form.isConnected)return;
      try {
        const base=f.read();
        const count=await countHands(base);
        const cases=event?await countHands(mergeFilters(base,event.read())):null;
        if(seq===sequence)preview.textContent=event?tr("{0} casos de {1} oportunidades",formatCount(cases),formatCount(count)):selectionCount(count);
      } catch(e){if(seq===sequence)preview.textContent=String(e?.message||e);}
    },250);
  }
  f.node.addEventListener("input",update);event?.node.addEventListener("input",update);update();
  form.onsubmit=async e=>{
    e.preventDefault();save.disabled=true;
    try {
      const data={schema:"aiSuited.study-rule/v1",kind:isStat?"stat":"filter",name:name.value.trim(),description:description.value.trim(),author:author.value.trim()};
      if(isStat){data.base=f.read();data.event=event.read();}else data.filter=f.read();
      await installRule(data);if(form.isConnected && byId("study-dialog").open)onSaved(data);
    } catch(err){setStatus("study-dialog-status",String(err?.message||err));}
    finally{save.disabled=false;}
  };
}
function openPrefs() {
  const body=showStudyDialog("Mis números"),search=element("input");search.type="search";
  const list=element("div",null,"vertical");
  function draw() {
    list.replaceChildren();
    const candidates=new Map([...study.catalog].map(([k,v])=>[k,{name:metricName(k),description:metricDescription(v)}]));
    for(const r of study.rules)if(r.kind==="stat")candidates.set(r.id,{name:r.name,description:r.description});
    const ids=[...new Set([...study.metricIds,...candidates.keys()])];
    const term=search.value.trim().toLocaleLowerCase();
    for(const id of ids) {
      const metric=candidates.get(id);
      if(!metric||term && !(metric.name+" "+metric.description).toLocaleLowerCase().includes(term))continue;
      const index=study.metricIds.indexOf(id),row=element("div",null,"rule-row");
      const label=element("label",null,"item-name"),chk=element("input");chk.type="checkbox";chk.checked=index>=0;
      label.append(chk," ",metric.name);label.title=metric.description;
      chk.onchange=()=>{study.metricIds=study.metricIds.filter(v=>v!==id);if(chk.checked)study.metricIds.push(id);changed();};
      row.append(label);
      if(index>=0)for(const [step,caption] of [[-1,"↑"],[1,"↓"]]) {
        const b=control(caption,()=>{
          [study.metricIds[index],study.metricIds[index+step]]=[study.metricIds[index+step],id];changed();
        });
        b.setAttribute("aria-label",tr(step<0?"Subir {0}":"Bajar {0}",metric.name));
        b.disabled=index+step<0||index+step>=study.metricIds.length;row.append(b);
      }
      list.append(row);
    }
  }
  function changed(){void saveStudyPreferences();if(study.report)drawCards(study.report);draw();}
  search.oninput=draw;body.append(formField("Buscar estadística",search),list,control("Restaurar selección inicial",()=>{study.metricIds=[...defStats];changed();}));
  draw();
}
function openSpots() {
  const body=showStudyDialog("Mis filtros y estadísticas"), menu=element("div",null,"actions");
  // «Crear filtro» abre el armado con clics; el formulario de siempre queda como «Modo avanzado».
  menu.append(control("Escenarios",()=>abrirEscenarios()),control("Crear filtro",()=>abrirConstructor()),control("Modo avanzado",()=>openBuilder()),control("Crear estadística",()=>openBuilder({kind:"stat"})),control("Importar regla",()=>ruleTransfer()));
  body.append(menu,element("h3",tr("Filtros oficiales")));
  for(const spot of spotDefaults) {
    const row=element("div",null,"rule-row");row.append(element("span",tr(spot.name),"item-name"),
      control("Aplicar",()=>{setBase(spot.filter,tr(spot.name));byId("study-dialog").close();showView("manos",true);}),
      control("Crear variante",()=>openBuilder({...spot,name:tr(spot.name)})));
    body.append(row);
  }
  body.append(control("Usar plantilla de defensa de BB",()=>openBuilder({
    name:tr("Mi call de BB frente a BTN"),kind:"stat",base:{stat:"bbCallBtnSteal",sample:"opportunities"},
    event:{stat:"bbCallBtnSteal",sample:"cases"}
  })),element("h3",tr("Mi colección")));
  const own=study.rules.filter(r=>!r.carpeta),fromFolder=study.rules.filter(r=>r.carpeta);
  if(!own.length)body.append(element("p",tr("Aún no has guardado reglas."),"subtle"));
  function ruleRow(r) {
    const row=element("div",null,"rule-row"), label=element("span",r.name,"item-name");
    if(r.author)label.append(element("small"," · "+r.author,"subtle"));
    if(r.carpeta)label.append(element("small"," · "+r.carpeta,"subtle"));
    row.append(label);
    if(r.kind==="filter")row.append(control("Aplicar",()=>{setBase(r.filter,r.name);byId("study-dialog").close();showView("manos",true);}));
    row.append(control("Crear variante",()=>openBuilder(r)),control("Compartir",()=>ruleTransfer(r)));
    // Una regla de la carpeta de personalización se quita borrando su archivo.
    if(!r.carpeta)row.append(control("Quitar",async()=>{
      study.rules=study.rules.filter(v=>v!==r);study.metricIds=study.metricIds.filter(v=>v!==r.id);
      // Si el guardado falla ya hay aviso; la lista se redibuja igual.
      await saveStudyPreferences().catch(()=>{});if(study.report)drawCards(study.report);openSpots();
    }));
    body.append(row);
  }
  own.forEach(ruleRow);
  if(fromFolder.length){body.append(element("h3",tr("De tu carpeta de personalización")));fromFolder.forEach(ruleRow);}
}
function ruleTransfer(rule) {
  if(rule?.kind==="filter")return compartirEscenario(rule);
  const body=showStudyDialog(rule?"Compartir regla":"Importar regla");
  const field=element("textarea");field.maxLength=16384;field.readOnly=!!rule;field.spellcheck=false;
  if(rule)field.value=JSON.stringify(storedDefinition(rule),null,2);
  body.append(formField(rule?"Copia esta definición para compartirla":"Pega la definición de aiSuited",field));
  if(rule){field.select();return;}
  const b=control("Instalar regla",async()=>{
    b.disabled=true;
    try{await installRule(JSON.parse(field.value));openSpots();}
    catch(err){setStatus("study-dialog-status",String(err?.message||err));}
    finally{b.disabled=false;}
  });body.append(b);
}
byId("btn-prefs").onclick=openPrefs;
byId("btn-builder").onclick=()=>{const f=handFilter(filter.checked);abrirConstructor({filter:filtersValid(f)?f:{}});};
byId("btn-spots").onclick=openSpots;
byId("btn-find-hands").onclick=()=>window.abrirLectura("salas");
byId("btn-csv").onclick=async()=>{
  const b=byId("btn-csv");b.disabled=true;
  try{
    const n=await invoke("export_study_csv",{filter:handFilter(filter.checked)});
    if(n!=null)setStatus("hand-count",tr("{0} manos exportadas.",formatCount(n)));
  }catch{setStatus("hand-count",tr("No se pudo exportar la selección."));}
  finally{b.disabled=!state.page.hands.length;}
};
