const {test} = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const env=vm.createContext({
  byId:()=>({addEventListener(){}}), window:{addEventListener(){}},filter:{addEventListener(){}},
  activeLang:"es",tr:s=>s, metricTitle:m=>m.label, metricDescription:m=>m.description
});
for (const file of ["study","consultas","escenarios"])
  vm.runInContext(fs.readFileSync(path.join(__dirname,"..","ui",file+".js"),"utf8"),env);
const run=s=>vm.runInContext(s,env);
run(`const mock={schema:"aiSuited.study-rule/v1",kind:"filter",name:"Defensa del botón",filter:{all:[{position:"BB"},{threeBetPot:false}]}};
study.rules=[{...mock,id:"privado",author:"Equipo A",description:"Situación de estudio",carpeta:"mi ruta"}];`);

test("el buscador incluye reglas de carpeta, autor y condiciones sin depender de acentos",()=>{
  for(const q of ["defensa boton","equipo a","SITUACION","BB","sin botes 3bet"])
    assert.equal(run(`escenariosBuscados(${JSON.stringify(q)},"mine")[0]?.name`),"Defensa del botón");
  assert.equal(run('escenariosBuscados("ruta","mine").length'),0);
  assert.equal(run('escenariosBuscados("BTN","official").length')>0,true);
});
test("el escenario portable excluye metadatos locales y conserva condiciones anidadas",()=>{
  assert.equal(run('JSON.stringify(escenarioPortable(study.rules[0]))===JSON.stringify(mock)'),true);
  assert.equal(run('JSON.stringify(storedDefinition(study.rules[0])).includes("mi ruta")'),false);
  assert.equal(run('leerEscenario(JSON.stringify(mock)).filter.all[1].threeBetPot'),false);
});
test("rechaza reglas que revelarían identificadores, campos privados o instrucciones ejecutables",()=>{
  for(const f of [{all:[{tournament:"1234"}]},{handIds:["h1"]},{opponent:"villain"},{stat:"custom-abc"},{any:[{sql:"select"}]}, {},{streetActions:{}},{riverCallLost:false}])
    assert.throws(()=>run(`escenarioPortable({...mock,filter:${JSON.stringify(f)}})`));
  for(const payload of ['{','null','{"schema":"otro"}',' '.repeat(16385)])
    assert.throws(()=>run(`leerEscenario(${JSON.stringify(payload)})`));
  assert.throws(()=>run('leerEscenario(JSON.stringify({...mock,id:"custom-1"}))'));
  assert.throws(()=>run('leerEscenario(JSON.stringify({...mock,kind:"stat",base:{},event:{outcome:"won"}}))'));
});
test("la biblioteca distingue un duplicado de una variante",()=>{
  assert.equal(run("!!escenarioExistente(mock)"),true);
  assert.equal(run('!!escenarioExistente({...mock,filter:{outcome:"lost"}})'),false);
});

test("las frases del glosario abren filtros reales, portables y buscables",()=>{
  const table=fs.readFileSync(path.join(__dirname,"..","GLOSARIO.md"),"utf8").split("## Frases que puedes combinar")[1].split("## Cómo leer")[0];
  const phrases=[...table.matchAll(/«([^»]+)»/g)].map(m=>m[1]);
  assert.deepEqual(JSON.parse(run("JSON.stringify(ejemplosEscenarios().map(r=>escenarioPortable(r).name))")),phrases);
  assert.ok(run('escenariosBuscados("barril","examples").some(r=>r.name==="Triple barril")'));
});
