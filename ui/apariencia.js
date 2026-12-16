"use strict";
// Apariencia: el tema regular «Cristal», Inkpaper, el modo ligero y las paletas personales.
// Una paleta rellena los tokens del tema (study.css). Del colors.toml de Omarchy se leen
// fondo, texto y acento y, si están, la selección, el gris, el borde de la ventana activa
// y los colores de estado, que pasan a los resultados, las gráficas y las luces del fondo.
// El tema regular conserva su identificador guardado, "grafito".
const paletteSchema="aiSuited.palette/v1",paletteSchemaOmarchy="aiSuited.palette/v2";
const paletteCore=["background","foreground","accent"];
const paletteExtras=["selection","muted","border","red","orange","yellow","green","cyan","blue","magenta"];
let palettes=[],activePalette=null;
// Colores de partida de un tema nuevo: los del tema Liquid Glass de Omarchy.
const glassColors={background:"#1c1c1e",foreground:"#ebebf5",accent:"#0091ff"};

function paletteState(){return {active:activePalette,items:palettes};}
// v1 lleva exactamente fondo, texto y acento. v2 añade colores opcionales de Omarchy.
function checkedPalette(raw){
  const invalid=()=>new Error(tr("Paleta inválida."));
  if(!raw||![paletteSchema,paletteSchemaOmarchy].includes(raw.schema)||Object.keys(raw).some(k=>!["schema","name","author","license","version","colors"].includes(k)))throw invalid();
  for(const key of ["name","author","license","version"])if(typeof raw[key]!=="string"||raw[key].length>100)throw invalid();
  if(!raw.name.trim()||!raw.version.trim()||!raw.colors||typeof raw.colors!=="object")throw invalid();
  const keys=Object.keys(raw.colors),extras=keys.filter(k=>!paletteCore.includes(k));
  if(paletteCore.some(k=>!keys.includes(k))||extras.some(k=>!paletteExtras.includes(k))||(raw.schema===paletteSchema&&extras.length))throw invalid();
  for(const value of Object.values(raw.colors))if(typeof value!=="string"||!/^#[\da-f]{6}$/i.test(value))throw new Error(tr("Usa colores hexadecimales de seis cifras."));
  return {schema:extras.length?paletteSchemaOmarchy:paletteSchema,name:raw.name.trim(),author:raw.author.trim(),license:raw.license.trim(),version:raw.version.trim(),colors:{...raw.colors}};
}
function readPaletteText(input) {
  if(!input || input.length>32768)throw new Error(tr("Paleta inválida."));
  if(input.trimStart().startsWith("{"))return checkedPalette(JSON.parse(input));
  // colors.toml: una clave por línea. El borde de Hyprland llega como "rgba(rrggbbaa)".
  const read={};
  for(const line of input.split(/\r?\n/)){
    const m=line.match(/^\s*([a-z][a-z0-9_]*)\s*=\s*["'](?:(#[0-9a-f]{6})|rgba?\(([0-9a-f]{6})(?:[0-9a-f]{2})?\))["']\s*(?:#.*)?$/i);
    if(m)read[m[1].toLowerCase()]=m[2]||"#"+m[3];
  }
  const colors={};
  for(const key of [...paletteCore,...paletteExtras])if(read[key])colors[key]=read[key];
  // Otros nombres de los mismos colores; la clave propia tiene prioridad.
  const alias=[["selection_background","selection"],["active_border_color","border"],["hyprland_active_border","border"],
    ["color1","red"],["color2","green"],["color3","yellow"],["color4","blue"],["color5","magenta"],["color6","cyan"]];
  for(const [from,to] of alias)if(!colors[to]&&read[from])colors[to]=read[from];
  return checkedPalette({schema:paletteSchemaOmarchy,name:"Omarchy",author:"",license:"",version:"1",colors});
}
function rgb(hex){return [1,3,5].map(i=>parseInt(hex.slice(i,i+2),16));}
function blend(a,b,w){
  const one=rgb(a),two=rgb(b);
  return "#"+one.map((n,i)=>Math.round(n*(1-w)+two[i]*w).toString(16).padStart(2,"0")).join("");
}
function relativeLuminance(hex){
  return rgb(hex).map(n=>n/255).map(n=>n<=0.04045?n/12.92:((n+0.055)/1.055)**2.4)
    .reduce((s,n,i)=>s+n*[.2126,.7152,.0722][i],0);
}
function contrast(a,b){
  const x=relativeLuminance(a),y=relativeLuminance(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05);
}
function readable(color,against,threshold=4.5){
  if(contrast(color,against)>=threshold)return color;
  const far=contrast("#ffffff",against)>contrast("#000000",against)?"#ffffff":"#000000";
  for(let i=1;i<=20;i++){const next=blend(color,far,i/20);if(contrast(next,against)>=threshold)return next;}
  return far;
}
// De la paleta a los tokens del tema. Todo color de texto o de dato se ajusta hasta ser
// legible sobre su superficie; `tono` dice si el cristal es claro u oscuro.
function paletteValues(colors) {
  const bg=colors.background,fg=readable(colors.foreground,bg,7),surface=blend(bg,fg,.045);
  const raised=blend(bg,fg,.09),text=readable(fg,raised,7),gray=readable(blend(bg,fg,.70),raised);
  const light=relativeLuminance(text)<relativeLuminance(raised),far=light?"#000000":"#ffffff";
  const accent=readable(colors.accent,raised,3.4),accentText=readable(colors.accent,raised);
  const accentInk=contrast("#ffffff",accent)>=4.5?"#ffffff":readable(blend(accent,"#000000",.82),accent);
  const inkDark=relativeLuminance(accentInk)<relativeLuminance(accent);
  const first=(...keys)=>{for(const key of keys)if(colors[key])return colors[key];return null;};
  return {
    bg,surface,"surface-solid":surface,"dialog-bg":surface,raised,"raised-hover":blend(bg,fg,.14),
    line:blend(bg,fg,.13),"line-strong":blend(bg,fg,.3),
    text,"text-strong":blend(text,far,.5),"text-2":gray,"text-3":readable(colors.muted||gray,raised),
    accent,"accent-hover":blend(accent,inkDark?"#ffffff":"#000000",.12),"accent-ink":accentInk,
    // Luz del botón primario (degradado y brillo): hacia el lado contrario de la tinta.
    "accent-luz":inkDark?"#ffffff":"#000000",
    "accent-bright":accentText,"accent-text":accentText,focus:readable(colors.accent,surface,4.5),
    win:readable(colors.green||"#30d158",surface),loss:readable(colors.red||"#ff4245",surface),
    "chart-1":accentText,"chart-2":readable(colors.magenta||"#db34f2",surface,3),
    "chart-3":readable(colors.green||"#30d158",surface,3),"chart-4":readable(first("yellow","orange")||"#ffd600",surface,3),
    seleccion:colors.selection||blend(bg,colors.accent,.3),borde:readable(colors.border||far,bg,3),
    "atm-1":colors.accent,"atm-2":first("orange","yellow","red")||blend(colors.accent,fg,.45),
    "atm-3":first("magenta","blue","cyan")||blend(colors.accent,bg,.35),
    "fondo-profundo":light?blend(bg,fg,.12):blend(bg,"#000000",.6),
    tono:light?"claro":"oscuro",
  };
}
function displayPalette(p) {
  const html=document.documentElement;
  if(!p||window.aisuitedEdicion?.lite){delete html.dataset.palette;delete html.dataset.tono;return;}
  const {tono,...values}=paletteValues(p.colors);
  for(const [key,val] of Object.entries(values))html.style.setProperty("--palette-"+key,val);
  html.dataset.palette="custom";html.dataset.tono=tono;
}
function restorePaletteState(raw) {
  const items=[];
  for(const entry of Array.isArray(raw?.items)?raw.items.slice(0,40):[]){
    try{
      if(typeof entry.id!=="string"|| !/^custom-[a-f0-9]{24}$/.test(entry.id) || items.some(x=>x.id===entry.id))continue;
      const {id,...data}=entry;items.push({id,...checkedPalette(data)});
    }catch{}
  }
  palettes=items;activePalette=items.find(x=>x.id===raw?.active)?.id??null;
  displayPalette(items.find(x=>x.id===activePalette));
}
function choosePalette(id) {
  activePalette=id;
  // "grafito" es el identificador guardado del tema regular (Cristal).
  displayPalette(palettes.find(p=>p.id===id));setTheme("grafito");return saveStudyPreferences();
}
function paletteSwatches(colors,keys) {
  const box=element("span",null,"palette-swatches");box.setAttribute("aria-hidden","true");
  for(const key of keys){if(!colors[key])continue;const dot=element("span");dot.style.backgroundColor=colors[key];box.append(dot);}
  return box;
}
// Montos de las manos: la misma preferencia que el interruptor del replayer (montos.js). Va
// primero: las paletas y la lista de temas pueden ser largas.
function amountUnitSection(body) {
  body.prepend(element("h3",tr("Montos de las manos")),amountUnitToggle(()=>[{format:"tournament"},{format:"cash"}]),
    element("p",tr("Stacks, apuestas, botes y resultados en el replayer y en las listas de manos y sesiones. Las stats en bb/100 no cambian."),"subtle"));
}
function openPaletteList() {
  const body=showStudyDialog("Apariencia"),inkpaper=document.documentElement.dataset.theme==="inkpaper";
  if(window.aisuitedEdicion?.lite){
    // aiSuited Lite tiene una sola interfaz; el cristal y las paletas viven en aiSuited.
    body.append(element("h3","aiSuited Lite"),
      element("p",tr("Interfaz Ultra Light: blanco y negro, sin transparencias ni animaciones, para computadoras con pocos recursos."),"subtle"),
      element("p",tr("Lee las mismas manos y calcula las mismas stats que aiSuited. El tema Cristal y las paletas están en aiSuited, que se instala aparte."),"subtle"));
    amountUnitSection(body);
    return;
  }
  const choice=(label,active,action)=>{const button=control(label,action);button.setAttribute("aria-pressed",String(active));return button;};
  const official=element("div",null,"actions");
  official.append(
    choice(tr("Regular · Cristal"),!inkpaper&&!activePalette,()=>{void choosePalette(null);openPaletteList();}),
    choice("Ultra Light · Inkpaper",inkpaper,()=>{setTheme("inkpaper");void saveStudyPreferences();openPaletteList();}));
  // Modo ligero: cristal sólido y sin movimiento. Se recuerda en este equipo (vidrio.js).
  const lite=element("input");lite.type="checkbox";lite.id="lite-mode";lite.checked=Boolean(window.vidrio?.ligero());
  lite.onchange=()=>window.vidrio?.ponerLigero(lite.checked);
  const liteField=element("label",null,"check");liteField.append(lite,tr("Modo ligero"));
  body.append(element("h3",tr("Oficiales")),official,liteField,
    element("p",tr("Sin desenfoque ni movimiento. En equipos lentos, el cristal se apaga solo."),"subtle"),
    element("h3",tr("Mis temas")));
  amountUnitSection(body);
  const gallery=element("div",null,"palette-gallery");
  body.insertBefore(gallery,body.lastElementChild);
  for(const file of ["aurora","arcilla","pacifico"]) {
    const tile=element("button");tile.type="button";tile.hidden=true;gallery.append(tile);
    fetch("temas/"+file+".json").then(response=>{
      if(!response.ok)throw new Error();
      return response.json();
    }).then(raw=>{
      const p=checkedPalette(raw);
      tile.style.setProperty("--tema-fondo",p.colors.background);
      tile.style.setProperty("--tema-texto",p.colors.foreground);
      tile.style.setProperty("--tema-acento",p.colors.accent);
      tile.append(element("strong",p.name),paletteSwatches(p.colors,["accent","green","red","magenta"]));
      tile.onclick=()=>editPalette(p);tile.hidden=false;
    }).catch(()=>tile.remove());
  }
  // Temas de la carpeta de personalización (personalizacion.js), después de los oficiales.
  for(const {carpeta,...p} of typeof personalThemes==="function"?personalThemes():[]) {
    const tile=element("button");tile.type="button";tile.title=carpeta;gallery.append(tile);
    tile.style.setProperty("--tema-fondo",p.colors.background);
    tile.style.setProperty("--tema-texto",p.colors.foreground);
    tile.style.setProperty("--tema-acento",p.colors.accent);
    tile.append(element("strong",p.name),paletteSwatches(p.colors,["accent","green","red","magenta"]));
    tile.onclick=()=>editPalette(p);
  }
  for(const p of palettes){
    const row=element("div",null,"rule-row");
    if(p.id===activePalette&&!inkpaper)row.setAttribute("aria-current","true");
    const meta=[p.author,p.version,p.license].filter(Boolean).join(" · ");
    row.append(paletteSwatches(p.colors,paletteCore),element("strong",p.name,"item-name"),element("small",meta,"subtle"),
      control("Aplicar",()=>{void choosePalette(p.id);openPaletteList();}),
      control("Crear variante",()=>editPalette(p)),
      control("Compartir",()=>paletteTransfer(p)),
      control("Quitar",()=>{
        palettes=palettes.filter(x=>x.id!==p.id);if(activePalette===p.id){activePalette=null;displayPalette(null);}
        void saveStudyPreferences();openPaletteList();
      }));
    body.append(row);
  }
  const actions=element("div",null,"actions");actions.append(control("Crear tema",()=>editPalette()),control("Importar paleta",()=>paletteTransfer()));body.append(actions);
}
function editPalette(example) {
  const body=showStudyDialog("Crear tema"), form=element("form",null,"builder-form");
  const p=example||{name:"",author:"",version:"1",license:"",colors:{...glassColors}};
  // Los colores de Omarchy que trae la paleta se conservan tal cual en la variante.
  const extras=Object.fromEntries(Object.entries(p.colors).filter(([key])=>paletteExtras.includes(key)));
  const fields={},meta=element("div",null,"form-grid");
  for(const [key,label] of [["name","Nombre"],["author","Autor"],["version","Versión"],["license","Licencia"]]){
    const inp=element("input");inp.type="text";inp.maxLength=100;inp.value=p[key];inp.required=["name","version"].includes(key);
    fields[key]=inp;meta.append(formField(label,inp));
  }
  const inputs={},colorFields=element("div",null,"scope-controls");
  for(const [key,label] of [["background","Fondo"],["foreground","Texto"],["accent","Acento"]]){
    const inp=element("input");inp.type="color";inp.value=p.colors[key];inputs[key]=inp;colorFields.append(formField(label,inp));
  }
  function get(){return {schema:paletteSchemaOmarchy,...Object.fromEntries(Object.entries(fields).map(([k,v])=>[k,v.value])),colors:{...extras,...Object.fromEntries(Object.entries(inputs).map(([k,v])=>[k,v.value]))}};}
  const preview=element("div",null,"palette-demo");
  const card=element("article",null,"stat-card");
  card.append(element("h3","VPIP"),element("strong","25 %","stat-value"),element("small",tr("{0} casos de {1} oportunidades",5,20)));
  const felt=element("div",null,"palette-felt");renderCards(felt,["As","Kh"]);
  const sample=element("span",tr("Importar manos"),"palette-primario");sample.setAttribute("aria-hidden","true");
  preview.append(card,felt,sample);
  function paint(){
    const {tono,...vals}=paletteValues(get().colors);
    for(const [k,v] of Object.entries(vals))preview.style.setProperty("--"+k,v);
    preview.dataset.tono=tono;
  }
  colorFields.addEventListener("input",paint);paint();
  const save=element("button",tr("Guardar y aplicar"));save.type="submit";
  form.append(meta,colorFields);
  const extraKeys=Object.keys(extras);
  if(extraKeys.length){
    const note=element("p",tr("Incluye {0} colores de Omarchy para estados y gráficos.",extraKeys.length),"subtle palette-extras");
    note.prepend(paletteSwatches(extras,paletteExtras));form.append(note);
  }
  form.append(preview,save);body.append(form);
  form.onsubmit=async e=>{
    e.preventDefault();save.disabled=true;
    try{
      if(palettes.length>=40)throw new Error(tr("La colección está llena."));
      const data=checkedPalette(get()),id=ruleId();palettes.push({id,...data});await choosePalette(id);openPaletteList();
    }catch(err){setStatus("study-dialog-status",err.message||String(err));}
    finally{save.disabled=false;}
  };
}
function paletteTransfer(p) {
  const body=showStudyDialog(p?"Compartir paleta":"Importar paleta"),field=element("textarea");field.maxLength=32768;
  if(p){const {id,...definition}=p;field.readOnly=true;field.value=JSON.stringify(definition,null,2);}
  body.append(formField(p?"Copia esta definición para compartirla":"Pega la paleta JSON o colors.toml",field));
  if(p){field.select();return;}
  const picker=element("input");picker.type="file";picker.accept=".toml,.json";
  picker.onchange=async()=>{
    const file=picker.files?.[0];if(!file)return;
    if(file.size>32768){setStatus("study-dialog-status",tr("Paleta inválida."));return;}
    try{editPalette(readPaletteText(await file.text()));}catch{setStatus("study-dialog-status",tr("Paleta inválida."));}
  };
  body.append(formField("Elegir archivo de paleta",picker),control("Vista previa",()=>{
    try{editPalette(readPaletteText(field.value));}catch{setStatus("study-dialog-status",tr("Paleta inválida."));}
  }));
}
byId("btn-appearance").onclick=()=>{help.close();openPaletteList();};
