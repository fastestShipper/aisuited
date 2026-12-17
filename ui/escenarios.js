"use strict";

// Mismas frases que GLOSARIO.md. Se interpretan al abrir la biblioteca
// para que hoy, ayer y el mes anterior usen la fecha local de ese momento.
const frasesEscenarios = [
  "Abrí desde el cutoff con 30 ciegas",
  "RFI HJ 20-30bb",
  "Me llegó limpia al botón",
  "Robé las ciegas",
  "Defendí la ciega grande contra el botón con 15 a 25 ciegas",
  "SB da walk",
  "Completé la ciega chica",
  "Mis 3beteos desde la BB",
  "Pagué el 3-bet con damas",
  "Foldeé al 4bet",
  "Pude hacer un squeeze desde la BB",
  "Mis limps con seises",
  "Aislé al limper en posición de botón",
  "Pagué en frío con sietes",
  "Me hicieron c-bet en el flop",
  "Subí la cbet del flop",
  "Fold BB vs cbet flop",
  "Triple barril",
  "Flop check turn bet river call",
  "3bet pot, x/c en el flop y x/r en turn",
  "Pasé y pagué en el flop",
  "Aposté las tres calles",
  "Fui al SD y perdí",
  "Enfrenté una apuesta en el river",
  "Gané al showdown",
  "Terminé en tablas con doses",
  "AK",
  "Rey as del mismo palo",
  "A diez offsuit",
  "K10s en el botón",
  "Pareja de jacks",
  "Pares de mano",
  "QQ+",
  "RFI con parejas de 22 a 66",
  "NLH en mesas de seis jugadores",
  "PLO de cinco cartas en GG Poker",
  "PLO8 en Coin Poker",
  "Cash en euros y AKo",
  "Torneos PKO de GG 8-max",
  "Hasta 25 ciegas en el botón",
  "Bote mínimo de 40bb",
  "BB 20-40bb sin botes 3bet",
  "3bet a 9bb",
  "Botes de más de 100bb",
  "Cbet en botes multiway",
  "Check-raise en botes heads up",
  "Botes de squeeze",
  "Botes 4bet con AK",
  "C-bet retrasada en el turn",
  "Limp detrás de otro limper",
  "Set mining con parejas bajas",
  "Suited gappers desde el botón",
  "Proyecto de color que no ligó",
  "Gutshot en el turn",
  "Dobles parejas en el river",
  "Hero call en el river",
  "Faroles en el river que me pagaron",
  "Hoy hice 3bet",
  "Ayer con mis reyes",
  "Mis manos de enero 2026 en iPoker",
  "El mes anterior en cash"
];

function ejemplosEscenarios() {
  return frasesEscenarios.map(name=>({name,filter:consultaLocal(name)})).filter(r=>r.filter);
}

// El escenario es una regla v1. Las etiquetas del catálogo, las rutas, la muestra
// del perfil y los identificadores internos no forman parte del intercambio.
function textoEscenario(texto) {
  return texto.normalize("NFD").replace(/\p{M}/gu,"").toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu," ").trim();
}
function escenariosBuscados(texto, grupo="all", ejemplos=null) {
  const palabras=textoEscenario(texto).split(" ");
  const candidatos=[];
  if(grupo==="all" || grupo==="mine") {
    for(const r of study.rules) if(r.kind==="filter") candidatos.push(r);
  }
  if((grupo==="all" || grupo==="examples") && activeLang==="es") {
    candidatos.push(...(ejemplos ?? ejemplosEscenarios()));
  }
  if(grupo==="all" || grupo==="official") {
    for(const r of spotDefaults) candidatos.push({name:tr(r.name),filter:r.filter});
    for(const [id,stat] of study.catalog) candidatos.push({
      name:metricTitle(stat),description:metricDescription(stat),filter:{stat:id}
    });
  }
  return candidatos.filter(r=>{
    const indice=textoEscenario([r.name,r.description,r.author,filterLabel(r.filter),r.filter.stat].join(" "));
    return palabras.every(p=>indice.includes(p));
  });
}

function validarEscenario(regla) {
  const r=parseRule(regla);
  if(r.kind!=="filter") throw new Error(tr("Definición de regla inválida."));
  function comprobar(f) {
    for(const [key,value] of Object.entries(f)) {
      if(key==="tournament" || (key==="stat" && value.startsWith("custom-")))
        throw new Error(tr("El escenario contiene identificadores privados. Crea una variante sin ellos."));
      if(["all","any","exclude"].includes(key)) value.forEach(comprobar);
    }
    if(!Object.entries(f).some(([k,v])=>k==="streetActions"?Object.keys(v).length:v!==false || k==="threeBetPot"))
      throw new Error(tr("Condiciones no admitidas."));
  }
  comprobar(r.filter);
  return r;
}
function escenarioPortable({name,filter}) {
  return validarEscenario({schema:"aiSuited.study-rule/v1",kind:"filter",name,filter});
}
function leerEscenario(text) {
  if(text.length>16384) throw new Error(tr("Definición de regla inválida."));
  let value;
  try { value=JSON.parse(text); }
  catch { throw new Error(tr("Definición de regla inválida.")); }
  return validarEscenario(value);
}
function escenarioExistente(r) {
  const ordenado=f=>JSON.stringify(f,(_,v)=>v && typeof v==="object" && !Array.isArray(v)
    ? Object.fromEntries(Object.entries(v).sort(([a],[b])=>a.localeCompare(b))) : v);
  return study.rules.find(x=>x.kind==="filter" && textoEscenario(x.name)===textoEscenario(r.name)
    && ordenado(x.filter)===ordenado(r.filter));
}

function abrirEscenarios(texto="", grupo="all") {
  const body=showStudyDialog("Escenarios");
  const search=element("input");
  search.type="search";
  search.id="scenario-search";
  search.value=texto;
  search.placeholder=tr("Busca por nombre, autor o jugada");
  search.setAttribute("aria-label",search.placeholder);
  const categories=element("select");
  categories.setAttribute("aria-label",tr("Escenarios"));
  for(const [key,label] of [["all","Todos"],["mine","Mi colección"],["official","Filtros oficiales"]])
    categories.append(option(key,tr(label)));
  const examples=activeLang==="es"?ejemplosEscenarios():[];
  if(examples.length) categories.append(option("examples",tr("Frases de ejemplo")));
  categories.value=grupo;
  const bar=element("div",null,"scenario-tools");
  bar.append(search,categories);
  const list=element("div",null,"scenario-list");
  const actions=element("div",null,"actions");
  actions.append(control("Importar escenario",importarEscenario,"tonal"),
    control("Crear filtro",()=>abrirConstructor({name:search.value.slice(0,90)})));
  body.append(bar,actions,list);
  function draw() {
    const matches=escenariosBuscados(search.value,categories.value,examples);
    list.replaceChildren();
    if(!matches.length) list.append(element("p",tr("No hay escenarios para esta búsqueda."),"subtle"));
    for(const r of matches) {
      const row=element("div",null,"scenario-row");
      const content=element("div");
      content.append(element("strong",r.name));
      if(r.author) content.append(element("small"," · "+r.author,"subtle"));
      const label=filterLabel(r.filter);
      if(label!==r.name) content.append(element("div",label,"subtle"));
      if(r.description) content.append(element("div",r.description,"subtle"));
      const preview=control("Revisar",()=>revisarEscenario(r,()=>abrirEscenarios(search.value,categories.value)),"tonal");
      row.append(content,preview);
      list.append(row);
    }
    list.scrollTop=0;
  }
  search.oninput=categories.onchange=draw;
  draw();
  search.focus();
}

function importarEscenario() {
  const body=showStudyDialog("Importar escenario");
  const field=element("textarea");
  field.id="scenario-import";
  field.spellcheck=false;
  const review=control("Revisar",()=>{
    try { revisarEscenario(leerEscenario(field.value),importarEscenario,true); }
    catch(err) { setStatus("study-dialog-status",err.message); }
  },"primario");
  body.append(formField("Pega la definición de aiSuited",field),review);
  field.focus();
}

async function revisarEscenario(r,volver,importado=false) {
  const body=showStudyDialog(importado?"Importar escenario":"Escenarios");
  const summary=element("div",null,"scenario-info");
  summary.append(element("strong",r.name));
  if(r.author) summary.append(element("span"," · "+r.author));
  if(r.description) summary.append(element("p",r.description));
  summary.append(element("p",filterLabel(r.filter)));
  const count=element("output",tr("Calculando muestra…"));
  const actions=element("div",null,"actions");
  actions.append(control("Volver",volver));
  body.append(summary,count,actions);
  try {
    const n=await countHands(r.filter);
    if(!summary.isConnected || !byId("study-dialog").open) return;
    count.textContent=selectionCount(n);
    if(n) actions.append(control("Ver manos",()=>{
      setBase(r.filter,r.name);
      byId("study-dialog").close();
      showView("manos",true);
    },"tonal"));
    if(importado) {
      const existing=escenarioExistente(r);
      if(existing) body.append(element("p",tr("Este escenario ya está en tu colección.")));
      else {
        const save=control("Guardar escenario",async()=>{
          save.disabled=true;
          try {
            await installRule(r);
            if(summary.isConnected && byId("study-dialog").open) abrirEscenarios(r.name,"mine");
          } catch(err) { save.disabled=false; setStatus("study-dialog-status",String(err?.message||err)); }
        },"primario");
        actions.append(save);
      }
    }
    actions.append(control("Editar con clics",()=>abrirConstructor({filter:r.filter,name:r.name})),
      control("Crear variante",()=>openBuilder(r,()=>abrirEscenarios("","mine"))),
      control("Compartir escenario",()=>compartirEscenario(r)));
  } catch {
    if(summary.isConnected) count.textContent=tr("Condiciones no admitidas.");
  }
}

function compartirEscenario(r) {
  const body=showStudyDialog("Compartir escenario");
  const name=element("input");
  name.maxLength=90;
  name.value=r.name.slice(0,90);
  const field=element("textarea");
  field.readOnly=true;
  field.id="scenario-share";
  field.rows=5;
  const copy=control("Copiar escenario",async()=>{
    field.focus();
    field.select();
    let ok=false;
    try { ok=document.execCommand("copy"); } catch { /* Selección manual disponible. */ }
    if(!ok && navigator.clipboard?.writeText) {
      try { await navigator.clipboard.writeText(field.value); ok=true; } catch { /* Copia manual. */ }
    }
    if(field.isConnected) setStatus("study-dialog-status",tr(ok?"Escenario copiado.":"Usa la opción Copiar del texto seleccionado."));
  },"primario");
  function refresh() {
    setStatus("study-dialog-status","");
    try {
      const value=escenarioPortable({name:name.value.trim(),filter:r.filter});
      field.value=JSON.stringify(value);
      copy.disabled=false;
    } catch(err) {
      field.value="";
      copy.disabled=true;
      setStatus("study-dialog-status",err.message);
    }
  }
  body.append(formField("Nombre",name),element("p",filterLabel(r.filter),"scenario-info"),
    element("p",tr("Revisa el nombre y las condiciones. Las fechas son fijas. Comparte solo esta definición."),"subtle"),
    formField("Copia esta definición para compartirla",field),copy,
    element("p",tr("Quien la reciba puede pegarla en Resumen → Escenarios → Importar escenario."),"subtle"));
  name.oninput=refresh;
  refresh();
}
