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
