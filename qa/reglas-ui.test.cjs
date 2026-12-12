const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");
const root=path.join(__dirname,"..");
const context=vm.createContext({
  navigator:{languages:["zh-CN","es"]},
  localStorage:{getItem:()=>null},sessionStorage:{getItem:()=>null},
  NodeFilter:{SHOW_TEXT:4},
  document:{documentElement:{},body:{},getElementById:()=>null,createTreeWalker:()=>({nextNode:()=>null}),querySelectorAll:()=>[]},
  byId:()=>({addEventListener(){}}),window:{addEventListener(){}},filter:{addEventListener(){}},
});
for(const source of ["locale","metric-locales","study","apariencia"]){
  vm.runInContext(fs.readFileSync(path.join(root,"ui",source+".js"),"utf8"),context);
}
const run=source=>vm.runInContext(source,context);
test("elige un idioma regional y traduce las etiquetas y definiciones del catálogo",()=>{
  assert.equal(run("defaultLocale()"),"zh");
  const metrics=JSON.parse(fs.readFileSync(path.join(root,"escritorio/src/analisis/catalogo.json"),"utf8"));
  for(const lang of ["en","pt","de","zh","ru"]){
    run(`chooseLanguage("${lang}")`);
    for(const stat of metrics){
      assert.notEqual(run(`metricDescription(${JSON.stringify(stat)})`),stat.description,lang+" "+stat.id);
      assert.ok(run(`metricTitle(${JSON.stringify(stat)}).length`)>0);
    }
    assert.ok(run('tr("{0} casos de {1} oportunidades",3,8)').includes("8"));
  }
  run('chooseLanguage("es")');
});
test("la selección conserva condiciones solapadas y no admite datos privados en un paquete",()=>{
  assert.equal(run('JSON.stringify(mergeFilters({stat:"vpip",sample:"opportunities"},{stat:"pfr",sample:"cases"}))'),
    '{"all":[{"stat":"vpip","sample":"opportunities"},{"stat":"pfr","sample":"cases"}]}');
  assert.equal(run('filtersValid({all:[{any:[{startingHand:"AA"},{startingHand:"KK"}]}],exclude:[{outcome:"lost"}]})'),true);
  for(const forbidden of ['{opponent:"All"}','{handIds:["h1"]}','{sql:"SELECT * FROM hands"}','{any:[{hero:"Hero"}]}']){
    assert.equal(run(`filtersValid(${forbidden})`),false);
  }
  assert.equal(run('filtersValid({stat:"fold_a_3bet",sample:"cases"})'),true);
});
test("los desgloses repetidos no anidan la selección ni pierden el período",()=>{
  // Cada desglose repite formato y unidad; con el mismo valor se combinan sin «all».
  let base=run('mergeFilters({},{game:"NLHE",format:"cash",currency:"USD"})');
  base=run(`mergeFilters(${JSON.stringify({...base,from:100,to:200})},{position:"BTN",format:"cash",currency:"USD"})`);
  assert.deepEqual(JSON.parse(JSON.stringify(base)),{game:"NLHE",format:"cash",currency:"USD",from:100,to:200,position:"BTN"});
  for(let i=0;i<8;i++)base=run(`mergeFilters(${JSON.stringify(base)},{stake:"0.5/1",format:"cash",currency:"USD"})`);
  assert.equal(base.all,undefined);
  assert.equal(run('JSON.stringify(mergeFilters({format:"cash"},{format:"tournament"}))'),'{"all":[{"format":"cash"},{"format":"tournament"}]}');
});
test("solo se admiten colores y los indicadores siguen legibles con paletas extremas",()=>{
  assert.equal(run('readPaletteText(\'background="#ffffff"\\nforeground="#eeeeee"\\naccent="#eeeeee"\').colors.accent'),"#eeeeee");
  assert.throws(()=>run('readPaletteText(\'background="url(https://example.test)"\\nforeground="#ffffff"\\naccent="#111111"\')'));
  for(const background of ["#ffffff","#000000","#888888","#e4a233","#090419"]){
    for(const accent of ["#ffffff","#000000","#eeeeee","#111111","#ff77aa"]){
      const colors=JSON.stringify({background,foreground:background,accent});
      assert.ok(run(`(()=>{const p=paletteValues(${colors});return contrast(p.text,p.raised)>=4.5 && contrast(p["accent-ink"],p.accent)>=4.5 && contrast(p["accent-text"],p.raised)>=4.5;})()`),background+" "+accent);
    }
  }
});
test("acepta y rechaza las mismas reglas que el conector MCP",()=>{
  const casos=JSON.parse(fs.readFileSync(path.join(root,"qa/fixtures/reglas-paridad.json"),"utf8"));
  for(const regla of casos.validas)assert.doesNotThrow(()=>run(`parseRule(${JSON.stringify(regla)})`),JSON.stringify(regla));
  for(const regla of casos.invalidas)assert.throws(()=>run(`parseRule(${JSON.stringify(regla)})`),undefined,JSON.stringify(regla));
});

vm.runInContext(fs.readFileSync(path.join(root,"ui/consultas.js"),"utf8"),context);
function query(s) {
  return JSON.parse(run("JSON.stringify(consultaLocal("+JSON.stringify(s)+"))"));
}
test("preguntas locales combinan condiciones explícitas y no dejan pasar búsquedas parciales",()=>{
  assert.deepEqual(query("¿En qué manos pagué en el river y perdí?"),{riverCallLost:true});
  assert.deepEqual(query("call no river BB"),{position:"BB",streetActions:{river:"c"}});
  assert.deepEqual(query("BB 20–40bb"),{stackBb:[20,40],position:"BB"});
  assert.deepEqual(query("AKs cash"),{format:"cash",startingHand:"AKs"});
  assert.deepEqual(query("call BB vs BTN"),{stat:"bbCallBtnSteal"});
  assert.deepEqual(query("3bet BTN"),{position:"BTN",stat:"threeBet"});
  assert.deepEqual(query("BB 20-40bb ahora solo PKO excluye los pozos 3beteados"),{position:"BB",stackBb:[20,40],namedPko:true,threeBetPot:false});
  assert.deepEqual(query("CO 3bet pot"),{position:"CO",threeBetPot:true});
  assert.deepEqual(query("MTT sin botes 3bet"),{format:"tournament",threeBetPot:false});
  assert.deepEqual(query("check-call flop check-raise turn"),{streetActions:{flop:"xc",turn:"xr"}});
  assert.deepEqual(query("Botes de 30bb+"),{potMinBb:30});
  assert.deepEqual(query("Muéstrame todas las manos donde defendí BB contra BTN entre 20 y 40bb y terminé pagando tres calles"),{
    stackBb:[20,40],all:[{stat:"bbCallBtnSteal",sample:"opportunities"},{stat:"defensa_bb",sample:"cases"}],
    streetActions:{flop:"c",turn:"c",river:"c"}});
  for(const s of ["","BB vs CO","BB 50-1bb","GG sin showdown","NLHE PLO4","no gané","AA o KK","call river cash PKO","call river burbuja","BB con 40bb efectivas"])assert.equal(query(s),null,s);
});
test("acotar conserva la pregunta completa sin reutilizar un filtro desconocido",()=>{
  assert.equal(run('ampliarConsulta("Ahora solo PKO","call river")'),"call river solo PKO");
  assert.equal(run('ampliarConsulta("ahora solo PKO","")'),"");
  assert.equal(run('ampliarConsulta("ahora solo PKO","A".repeat(179))'),"");
  assert.equal(run('ampliarConsulta("BB","BTN")'),"BB");
});
test("la definición compartida omite la ruta local y se puede volver a importar",()=>{
  assert.equal(run('parseRule(storedDefinition({id:"local",carpeta:"privada.json",name:"BB",schema:"aiSuited.study-rule/v1",kind:"filter",filter:{position:"BB"}})).name'),"BB");
});
test("la práctica evita cobros, devoluciones y acciones obligatorias",()=>{
  assert.equal(run('pasoParaPracticar({hero:"Yo",steps:["Pone la ciega grande","Iguala (all-in)","Cobra del bote"].map(action=>({actor:"Yo",action}))})'),1);
  assert.equal(run('pasoParaPracticar({hero:"Yo",steps:[{actor:"Yo",action:"Pone el ante"}]})'),-1);
});
test("la comparación de meses cruza el año sin superponer períodos",()=>{
  assert.equal(run("compararMeses(new Date(2026,0,2),true).map(x=>localDay(x.from)).join()"),"2025-10-01,2025-11-01,2025-12-01");
  assert.equal(run("compararMeses(new Date(2026,0,2)).map(x=>[localDay(x.from),localDay(x.to)]).join()"),"2025-12-01,2026-01-01,2026-01-01,2026-02-01");
});
