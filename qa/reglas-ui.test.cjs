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
  for(const s of ["","BB vs CO","BB 50-1bb","GG sin showdown en burbuja","NLHE PLO4","no gané","AA o KK","call river cash PKO","call river burbuja","BB con 40bb efectivas"])assert.equal(query(s),null,s);
});
test("acotar conserva la pregunta completa sin reutilizar un filtro desconocido",()=>{
  assert.equal(run('ampliarConsulta("Ahora solo PKO","call river")'),"call river solo PKO");
  assert.equal(run('ampliarConsulta("ahora solo PKO","")'),"");
  assert.equal(run('ampliarConsulta("ahora solo PKO","A".repeat(179))'),"");
  assert.equal(run('ampliarConsulta("BB","BTN")'),"BB");
});
test("busca calls perdidos con lenguaje corriente y puntuación final",()=>{
  for(const q of ["Muéstrame las manos donde pagué en el river y perdí",
    "Muéstrame las manos donde pagué en el river y perdí.",
    "Manos donde hice call en el river y perdí", "¿En qué manos hice un call en river y perdí?",
    "Show me hands where I called on the river and lost.",
    "Mãos em que paguei no river e perdi."]) assert.deepEqual(query(q),{riverCallLost:true},q);
});
test("no elimina negaciones ni descarta condiciones desconocidas",()=>{
  for(const q of ["No hice call en el river y perdí.", "Manos donde no pagué en el river y perdí",
    "Pagué river y no perdí.", "Nunca hice call en el river", "hice call en el river y perdí con proyecto fallido.",
    "hice call sin showdown contra top pair", "No call river", "BB sin pagar", "no 3bet","BB y sin", "20.5-40bb", "Manos donde hice call en el river y perdí. Sin burbuja",
    "call river y", "BB con", "AKs pero no GG"]) assert.equal(query(q),null,q);
});
test("la búsqueda de la guía distingue la oportunidad de robo de haber pagado preflop",()=>{
  assert.deepEqual(query("Busca las manos donde pagué el river y perdí en la BB contra un robo del BTN."),{
    stat:"bbCallBtnSteal",sample:"opportunities",riverCallLost:true});
});
test("las frases visibles funcionan en los seis idiomas y el contador usa el singular",()=>{
  for (const lang of ["es","en","pt","de","zh","ru"]) {
    run(`chooseLanguage("${lang}")`);
    for (const label of ["Pagué en el river y perdí","BB vs BTN 20–40 bb","Fold a la c-bet del flop","AKs cash"])
      assert.deepEqual(query(run(`tr("${label}")`)),query(label),lang+" "+label);
  }
  run('chooseLanguage("es")');
  assert.equal(run("selectionCount(1)"),"1 mano en la selección");
  assert.equal(run("selectionCount(2)"),"2 manos en la selección");
});
test("el resumen de una búsqueda expresa la situación y conserva los filtros añadidos",()=>{
  run('chooseLanguage("es")');
  run('study.catalog.set("call_a_cbet_flop",{id:"call_a_cbet_flop",label:"Call a c-bet flop"})');
  const label = text => run("resumenConsulta(consultaLocal("+JSON.stringify(text)+"))");
  assert.equal(label("Completé la SB en Stars con 100bb"),"Completé la SB · Stack inicial 100 bb · PokerStars");
  assert.equal(label("SB da walk en GG"),"Di walk desde la SB · GGPoker");
  assert.equal(label("BB vs BTN 20-40bb"),"BB ante apertura del BTN · Stack inicial 20–40 bb");
  assert.equal(label("Defendí BB vs BTN y pagué river"),"Defendí BB contra BTN · River · Call");
  assert.match(label("BB vs BTN y pagué la cbet del flop"), /BB ante apertura del BTN.*c-bet flop/i);
  assert.equal(label("SB sin acción previa"),"SB sin acción previa");
  assert.equal(label("SB da walk"),label("Regalé un walk en la SB"));
});
