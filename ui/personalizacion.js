"use strict";
// Capa de personalización (PERSONALIZACION.md). La carpeta del usuario vive fuera del
// código, junto a la biblioteca: ni git pull ni el instalador la tocan. Aquí se leen sus
// temas y reglas, se cargan sus estilos y scripts y se ofrece a esos scripts la API
// estable window.aiSuited. Las reglas de la carpeta no se guardan en la biblioteca:
// el archivo sigue siendo la fuente y basta con editarlo y volver a abrir la app.
const personal={carpeta:null,activa:false,temas:[],reglas:[],estilos:[],scripts:[],avisos:[],acciones:[],listos:[],cargada:false};
const personalApiVersion=1;

addTranslations(`
Personalización|Customization|Personalização|Anpassung|个性化|Настройка
Tu carpeta de personalización|Your customization folder|Sua pasta de personalização|Dein Anpassungsordner|你的个性化文件夹|Ваша папка настроек
Copiar ruta|Copy path|Copiar caminho|Pfad kopieren|复制路径|Копировать путь
Ruta copiada.|Path copied.|Caminho copiado.|Pfad kopiert.|路径已复制。|Путь скопирован.
Ni las actualizaciones ni el instalador cambian esta carpeta. Después de editar un archivo, cierra y vuelve a abrir aiSuited.|Updates and the installer never change this folder. After editing a file, close and reopen aiSuited.|Nem as atualizações nem o instalador alteram esta pasta. Depois de editar um arquivo, feche e abra o aiSuited de novo.|Updates und das Installationsprogramm ändern diesen Ordner nie. Schließe aiSuited nach dem Bearbeiten und öffne es erneut.|更新和安装程序都不会改动此文件夹。编辑文件后，请关闭并重新打开 aiSuited。|Обновления и установщик не меняют эту папку. После правки файла закройте и снова откройте aiSuited.
La personalización está apagada (modo seguro).|Customization is off (safe mode).|A personalização está desligada (modo seguro).|Anpassung ist aus (abgesicherter Modus).|个性化已关闭（安全模式）。|Настройка отключена (безопасный режим).
{0} temas · {1} reglas · {2} estilos · {3} scripts|{0} themes · {1} rules · {2} styles · {3} scripts|{0} temas · {1} regras · {2} estilos · {3} scripts|{0} Designs · {1} Regeln · {2} Stile · {3} Skripte|{0} 个主题 · {1} 条规则 · {2} 个样式 · {3} 个脚本|Темы: {0} · правила: {1} · стили: {2} · скрипты: {3}
Acciones de tus scripts|Actions from your scripts|Ações dos seus scripts|Aktionen deiner Skripte|脚本操作|Действия ваших скриптов
Archivos omitidos|Skipped files|Arquivos ignorados|Übersprungene Dateien|已跳过的文件|Пропущенные файлы
De tu carpeta de personalización|From your customization folder|Da sua pasta de personalização|Aus deinem Anpassungsordner|来自你的个性化文件夹|Из вашей папки настроек
No se pudo cargar.|Could not load.|Não foi possível carregar.|Konnte nicht geladen werden.|无法加载。|Не удалось загрузить.
`);

function personalBase() {
  // Linux y macOS sirven la app como tauri://localhost; Windows, como http://tauri.localhost.
  return location.protocol==="tauri:"?"aisuited-personal://localhost/":location.protocol+"//aisuited-personal.localhost/";
}
// Identificador estable por origen («custom-» y 24 cifras hexadecimales, como las reglas
// guardadas): una estadística de la carpeta conserva su lugar en «Mis números».
function personalId(text) {
  let a=0x811c9dc5,b=0x9e3779b9^text.length,c=0x27d4eb2f;
  for(let i=0;i<text.length;i++){
    const k=text.charCodeAt(i);
    a=Math.imul(a^k,0x01000193);b=Math.imul(b^k,0x5bd1e995);c=Math.imul(c+k,0x85ebca6b)^(c>>>13);
  }
  return "custom-"+[a,b,c].map(n=>(n>>>0).toString(16).padStart(8,"0")).join("");
}
function personalRule(raw,origin) {
  return {id:personalId(origin),carpeta:origin,...parseRule(raw)};
}
function personalTheme(raw,origin) {
  return {...checkedPalette(raw),carpeta:origin};
}
function personalAdd(list,item) {
  const index=list.findIndex(x=>x.carpeta===item.carpeta);
  if(index>=0)list[index]=item;else list.push(item);
}
function personalRead(docs,build,list) {
  for(const doc of Array.isArray(docs)?docs:[]){
    try{personalAdd(list,build(doc.datos,doc.archivo));}
    catch(err){personal.avisos.push(doc.archivo+": "+(err?.message||String(err)));}
  }
}
// Une las reglas de la carpeta a la colección. Las guardadas por el jugador van primero
// y una regla de la carpeta nunca reemplaza a una guardada con el mismo identificador.
function mergePersonalRules() {
  const own=study.rules.filter(r=>!r.carpeta);
  study.rules=[...own,...personal.reglas.filter(r=>!own.some(x=>x.id===r.id))];
}
function personalThemes() { return personal.temas; }
function personalRefresh() {
  mergePersonalRules();
  if(study.report)drawCards(study.report);
}
function personalLoad(tag,attributes) {
  return new Promise(resolve=>{
    const node=document.createElement(tag);
    Object.assign(node,attributes);node.dataset.personal="";
    node.onload=()=>resolve(true);
    node.onerror=()=>{personal.avisos.push((attributes.src||attributes.href).slice(personalBase().length)+": "+tr("No se pudo cargar."));resolve(false);};
    document.head.append(node);
  });
}
function personalCall(fn,...args) {
  try{const result=fn(...args);if(result?.catch)result.catch(err=>personal.avisos.push(String(err?.message||err)));}
  catch(err){personal.avisos.push(String(err?.message||err));}
}
function personalValidFilter(f) {
  if(!filtersValid(f))throw new Error(tr("Condiciones no admitidas."));
  return JSON.parse(JSON.stringify(f));
}

// API para los scripts de la carpeta. Es estable dentro de la misma versión (aiSuited.version);
// lo que no está aquí es interno y puede cambiar en cualquier actualización.
const aiSuitedApi=Object.freeze({
  version:personalApiVersion,
  carpeta:()=>personal.carpeta,
  idioma:()=>activeLang,
  traducir:(text,...values)=>tr(text,...values),
  crear:(tag,text,className)=>element(tag,text,className),
  // Se llama una vez, cuando la app y todos los scripts de la carpeta ya cargaron.
  alListo(fn){if(personal.cargada)personalCall(fn,aiSuitedApi);else personal.listos.push(fn);},
  // Cada vez que se dibuja el resumen; recibe el reporte de la selección actual.
  alReporte(fn){
    window.addEventListener("study-report",e=>personalCall(fn,e.detail));
    if(study.report)personalCall(fn,study.report);
  },
  alCambiarBiblioteca(fn){window.addEventListener("library-changed",()=>personalCall(fn));},
  seleccion:()=>JSON.parse(JSON.stringify(handFilter(filter.checked))),
  aplicarFiltro(f,titulo=""){setBase(personalValidFilter(f),String(titulo).slice(0,90));},
  contarManos:f=>countHands(personalValidFilter(f)),
  reporte:f=>invoke("study_report",{filter:personalValidFilter(f)}),
  manos(f,{desde=0,limite=100}={}){
    return invoke("study_hands",{filter:personalValidFilter(f),offset:Math.max(0,desde|0),limit:Math.min(100,Math.max(1,limite|0))});
  },
  registrarRegla(raw,nombre){
    const origin="script:"+String(nombre??raw?.name??"").slice(0,80);
    personalAdd(personal.reglas,personalRule(raw,origin));personalRefresh();
  },
  registrarTema(raw,nombre){personalAdd(personal.temas,personalTheme(raw,"script:"+String(nombre??raw?.name??"").slice(0,80)));},
  agregarAccion(texto,alPulsar){
    if(typeof alPulsar!=="function")throw new TypeError("alPulsar debe ser una función");
    personal.acciones.push({texto:String(texto).slice(0,60),alPulsar});
  },
  abrirPanel:titulo=>showStudyDialog(String(titulo).slice(0,90)),
});
Object.defineProperty(window,"aiSuited",{value:aiSuitedApi,enumerable:true});

function openPersonal() {
  help.close();
  const body=showStudyDialog("Personalización");
  if(!personal.activa){body.append(element("p",tr("La personalización está apagada (modo seguro)."),"subtle"));}
  else{
    const path=element("code",personal.carpeta),row=element("div",null,"rule-row");
    row.append(path,control("Copiar ruta",()=>{
      navigator.clipboard?.writeText(personal.carpeta).then(()=>setStatus("study-dialog-status",tr("Ruta copiada.")),()=>{});
    }));
    body.append(element("h3",tr("Tu carpeta de personalización")),row,
      element("p",tr("Ni las actualizaciones ni el instalador cambian esta carpeta. Después de editar un archivo, cierra y vuelve a abrir aiSuited."),"subtle"),
      element("p",tr("{0} temas · {1} reglas · {2} estilos · {3} scripts",personal.temas.length,personal.reglas.length,
        personal.estilos.length,personal.scripts.length)));
  }
  if(personal.acciones.length){
    const actions=element("div",null,"actions");
    for(const a of personal.acciones)actions.append(control(a.texto,()=>personalCall(a.alPulsar),null,false));
    body.append(element("h3",tr("Acciones de tus scripts")),actions);
  }
  if(personal.avisos.length){
    const list=element("ul");
    for(const text of personal.avisos.slice(-50))list.append(element("li",text));
    body.append(element("h3",tr("Archivos omitidos")),list);
  }
}
(function personalButton(){
  const menu=document.querySelector(".ayuda-accesos");if(!menu)return;
  const button=element("button");button.type="button";button.id="btn-personal";
  const icon=document.createElementNS("http://www.w3.org/2000/svg","svg");icon.setAttribute("class","ic");icon.setAttribute("aria-hidden","true");
  const use=document.createElementNS("http://www.w3.org/2000/svg","use");use.setAttribute("href","#ic-ajustes");icon.append(use);
  button.append(icon,element("span",tr("Personalización")));button.onclick=openPersonal;menu.append(button);
})();
// Un script de otro origen (el protocolo propio) llega con el error «silenciado»: sin
// archivo ni mensaje. Mientras se carga cada script se sabe cuál es y se le atribuye.
let personalCurrent=null;
window.addEventListener("error",e=>{
  const base=personalBase(),fromFile=typeof e.filename==="string" && e.filename.startsWith(base);
  if(!fromFile && !personalCurrent)return;
  const name=fromFile?e.filename.slice(base.length):"scripts/"+personalCurrent;
  personal.avisos.push(name+(e.lineno?":"+e.lineno:"")+": "+(e.message||tr("No se pudo cargar.")));
});

async function startPersonal() {
  if(!tauri?.core?.invoke)return;
  let inv;
  try{inv=await tauri.core.invoke("personalizacion");}catch{return;}
  personal.carpeta=inv.carpeta;personal.activa=Boolean(inv.activa);personal.avisos.push(...(inv.avisos||[]));
  personalRead(inv.temas,personalTheme,personal.temas);
  personalRead(inv.reglas,personalRule,personal.reglas);
  personal.scripts=Array.isArray(inv.scripts)?inv.scripts:[];
  // Las hojas se cargan en orden alfabético y después de las de la app: ganan en empate.
  personal.estilos=Array.isArray(inv.estilos)?inv.estilos:[];
  for(const name of personal.estilos)void personalLoad("link",{rel:"stylesheet",href:personalBase()+"estilos/"+encodeURIComponent(name)});
  personalRefresh();
  if(document.readyState==="loading")await new Promise(resolve=>document.addEventListener("DOMContentLoaded",resolve,{once:true}));
  // Los scripts corren uno tras otro, en orden alfabético, cuando la interfaz ya está lista.
  for(const name of personal.scripts){
    personalCurrent=name;
    await personalLoad("script",{src:personalBase()+"scripts/"+encodeURIComponent(name),async:false});
    personalCurrent=null;
  }
  personal.cargada=true;
  for(const fn of personal.listos.splice(0))personalCall(fn,aiSuitedApi);
}
void startPersonal();
