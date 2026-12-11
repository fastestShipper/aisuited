// Capa de personalización en la interfaz: reglas y temas de la carpeta, API window.aiSuited.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const root=path.join(__dirname,"..");
const listeners={};
const context=vm.createContext({
  navigator:{languages:["es"]},location:{protocol:"tauri:"},
  localStorage:{getItem:()=>null},sessionStorage:{getItem:()=>null},
  NodeFilter:{SHOW_TEXT:4},tauri:undefined,
  document:{documentElement:{},body:{},head:{append(){}},readyState:"complete",getElementById:()=>null,
    createTreeWalker:()=>({nextNode:()=>null}),querySelectorAll:()=>[],querySelector:()=>null},
  byId:()=>({addEventListener(){}}),filter:{addEventListener(){},checked:false},
  window:{addEventListener(type,fn){(listeners[type]??=[]).push(fn);}},
});
context.window.window=context.window;
for(const source of ["locale","metric-locales","study","apariencia","personalizacion"]){
  vm.runInContext(fs.readFileSync(path.join(root,"ui",source+".js"),"utf8"),context);
}
const run=source=>vm.runInContext(source,context);
const rule=(name,extra={})=>({schema:"aiSuited.study-rule/v1",kind:"filter",name,filter:{riverCallLost:true},...extra});
const palette={schema:"aiSuited.palette/v1",name:"Noche",author:"Yo",license:"CC0-1.0",version:"1",
  colors:{background:"#101010",foreground:"#f0f0f0",accent:"#ffaa00"}};

test("cada archivo tiene un identificador estable con el formato de las reglas guardadas",()=>{
  const a=run('personalId("reglas/river.json")'),b=run('personalId("reglas/river.json")'),c=run('personalId("reglas/river2.json")');
  assert.match(a,/^custom-[a-f0-9]{24}$/);
  assert.equal(a,b);
  assert.notEqual(a,c);
  const many=new Set(run('Array.from({length:2000},(_,i)=>personalId("reglas/r"+i+".json"))'));
  assert.equal(many.size,2000);
});

test("el conector MCP da a cada archivo de reglas el mismo identificador que la interfaz",()=>{
  const {idsDeLaCarpeta}=JSON.parse(fs.readFileSync(path.join(root,"qa/fixtures/reglas-paridad.json"),"utf8"));
  assert.ok(Object.keys(idsDeLaCarpeta).length>=3);
  for(const [archivo,id] of Object.entries(idsDeLaCarpeta))assert.equal(run(`personalId(${JSON.stringify(archivo)})`),id,archivo);
});

test("lee reglas y temas válidos de la carpeta y explica los que omite",()=>{
  // Como llegan de la app: JSON creado dentro de la página (mismo Object.prototype).
  const docs=[{archivo:"river.json",datos:rule("River pagado")},{archivo:"mala.json",datos:{schema:"otra"}},
    {archivo:"privada.json",datos:rule("Con SQL",{filter:{sql:"SELECT * FROM hands"}})}];
  const temas=[{archivo:"noche.json",datos:palette},{archivo:"url.json",datos:{...palette,colors:{...palette.colors,accent:"url(x)"}}}];
  run(`var docs=JSON.parse(${JSON.stringify(JSON.stringify(docs))}),temas=JSON.parse(${JSON.stringify(JSON.stringify(temas))})`);
  run('personal.avisos=[];personal.reglas=[];personal.temas=[];personalRead(docs,personalRule,personal.reglas);personalRead(temas,personalTheme,personal.temas)');
  assert.equal(run("personal.reglas.length"),1);
  assert.equal(run("personal.reglas[0].carpeta"),"river.json");
  assert.equal(run("personal.reglas[0].id"),run('personalId("river.json")'));
  assert.deepEqual(JSON.parse(run("JSON.stringify(personal.temas.map(t=>[t.name,t.carpeta]))")),[["Noche","noche.json"]]);
  const avisos=run("personal.avisos.join('\\n')");
  assert.match(avisos,/mala\.json/);assert.match(avisos,/privada\.json/);assert.match(avisos,/url\.json/);
  assert.equal(run("personalThemes().length"),1);
});

test("las reglas de la carpeta se suman a la colección sin reemplazar ni duplicar las guardadas",()=>{
  run('personal.reglas=[personalRule(docs[0].datos,"river.json")]');
  const folderId=run("personal.reglas[0].id");
  run(`study.rules=[{id:"custom-000000000000000000000001",...parseRule(${JSON.stringify(rule("Mía"))})}]`);
  run("mergePersonalRules();mergePersonalRules()");
  assert.deepEqual(JSON.parse(run("JSON.stringify(study.rules.map(r=>r.name))")),["Mía","River pagado"]);
  // Una regla guardada con el mismo identificador gana: la de la carpeta no la pisa.
  run(`study.rules=[{id:"${folderId}",...parseRule(${JSON.stringify(rule("Guardada"))})}];mergePersonalRules()`);
  assert.deepEqual(JSON.parse(run("JSON.stringify(study.rules.map(r=>r.name))")),["Guardada"]);
  // Lo que se guarda en la biblioteca excluye las reglas de la carpeta (workspace.js).
  run("mergePersonalRules();study.rules=[...study.rules,personal.reglas[0]]");
  assert.equal(run("study.rules.filter(r=>!r.carpeta).length"),1);
});

test("la API de extensiones es fija, valida filtros y reglas y no exige conexión",()=>{
  assert.equal(run("Object.isFrozen(window.aiSuited)"),true);
  assert.equal(run("window.aiSuited.version"),1);
  assert.throws(()=>run('"use strict";window.aiSuited.version=2'));
  assert.throws(()=>run('"use strict";window.aiSuited=null'));
  assert.throws(()=>run('window.aiSuited.aplicarFiltro({sql:"DROP TABLE hands"})'),/Condiciones no admitidas/);
  assert.throws(()=>run('window.aiSuited.registrarRegla({schema:"aiSuited.study-rule/v1",kind:"filter",name:"x",filter:{handIds:["h1"]}})'));
  run(`window.aiSuited.registrarRegla(${JSON.stringify(rule("Desde script"))},"mi-script")`);
  assert.ok(run('study.rules.some(r=>r.name==="Desde script" && r.carpeta==="script:mi-script")'));
  run(`window.aiSuited.registrarRegla(${JSON.stringify(rule("Desde script v2"))},"mi-script")`);
  assert.equal(run('personal.reglas.filter(r=>r.carpeta==="script:mi-script").length'),1);
  assert.throws(()=>run('window.aiSuited.agregarAccion("x","no es función")'),/alPulsar debe ser una función/);
  run('window.aiSuited.agregarAccion("Contar",()=>{})');
  assert.equal(run("personal.acciones.length"),1);
  // Sin Tauri (pruebas o navegador) la carga termina sin tocar la red ni lanzar errores.
  assert.equal(run("personal.cargada"),false);
  let llamado=false;context.marcar=()=>{llamado=true;};
  run("window.aiSuited.alListo(marcar);personal.cargada=true;for(const fn of personal.listos.splice(0))personalCall(fn,aiSuitedApi)");
  assert.equal(llamado,true);
});

test("los archivos se piden al protocolo propio en cada plataforma",()=>{
  assert.equal(run("personalBase()"),"aisuited-personal://localhost/");
  context.location.protocol="http:";
  assert.equal(run("personalBase()"),"http://aisuited-personal.localhost/");
  context.location.protocol="tauri:";
  const csp=JSON.parse(fs.readFileSync(path.join(root,"escritorio/tauri.conf.json"),"utf8")).app.security.csp;
  const directive=name=>csp.split(";").map(x=>x.trim()).find(x=>x.startsWith(name+" "))||"";
  for(const name of ["script-src","style-src"]){
    assert.match(directive(name),/ aisuited-personal: /,name);
    assert.match(directive(name),/ http:\/\/aisuited-personal\.localhost(;|$| )/,name);
  }
  // Un script de la carpeta no puede mandar datos a otro sitio: connect-src no cambia.
  assert.equal(directive("connect-src"),"connect-src 'self' ipc: http://ipc.localhost https://aisuited.net/api/pedidos");
  const pedido=fs.readFileSync(path.join(root,"ui/pedido.js"),"utf8");
  assert.ok(pedido.includes('https://aisuited.net/api/pedidos'));
});

test("una actualización con git no toca custom/ en un clon del repo",()=>{
  const {execFileSync}=require("node:child_process");
  const os=require("node:os");
  const tmp=fs.mkdtempSync(path.join(os.tmpdir(),"aisuited-custom-"));
  const git=(cwd,...args)=>execFileSync("git",["-c","user.name=Prueba","-c","user.email=prueba@example.test","-c","init.defaultBranch=main",...args],{cwd,encoding:"utf8",stdio:["ignore","pipe","pipe"]});
  try{
    const upstream=path.join(tmp,"oficial"),clone=path.join(tmp,"mio");
    fs.mkdirSync(upstream);git(upstream,"init","-q");
    fs.copyFileSync(path.join(root,".gitignore"),path.join(upstream,".gitignore"));
    fs.writeFileSync(path.join(upstream,"version.txt"),"0.3.0\n");
    git(upstream,"add","-A");git(upstream,"commit","-qm","0.3.0");
    git(tmp,"clone","-q",upstream,clone);
    const mine=path.join(clone,"custom","temas","mio.json");
    fs.mkdirSync(path.dirname(mine),{recursive:true});fs.writeFileSync(mine,JSON.stringify(palette));
    assert.equal(git(clone,"status","--porcelain"),"","custom/ no aparece como cambio");
    // Llega una versión nueva y el usuario actualiza, incluso de la forma más brusca.
    fs.writeFileSync(path.join(upstream,"version.txt"),"0.4.0\n");git(upstream,"commit","-qam","0.4.0");
    git(clone,"pull","-q","--ff-only");git(clone,"reset","-q","--hard","origin/main");git(clone,"clean","-fdq");
    assert.equal(fs.readFileSync(path.join(clone,"version.txt"),"utf8"),"0.4.0\n");
    assert.deepEqual(JSON.parse(fs.readFileSync(mine,"utf8")),palette);
  }finally{fs.rmSync(tmp,{recursive:true,force:true});}
});
