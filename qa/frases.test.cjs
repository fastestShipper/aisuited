const {test} = require("node:test");
const assert = require("node:assert/strict");
const {isDeepStrictEqual} = require("node:util");
const vm = require("node:vm"), fs = require("node:fs"), path = require("node:path");
const corpus = fs.readFileSync(path.join(__dirname,"fixtures/frases.jsonl"),"utf8").trim().split("\n").map(line=>JSON.parse(line));
const ctx = vm.createContext({byId:()=>({addEventListener(){}}),window:{addEventListener(){}},filter:{addEventListener(){}},tr:s=>s});
for (const file of ["study","consultas"]) vm.runInContext(fs.readFileSync(path.join(__dirname,"../ui",file+".js"),"utf8"),ctx);
test("Corpus de frases de jugadores: debe coincidir el filtro completo",()=>{
  const errors=[];
  assert.ok(corpus.length>=500);
  for(const lang of ["es","en","pt","de","zh","ru"]){
    const rows=corpus.filter(([l])=>l===lang);
    assert.ok(rows.length>=50);
    assert.equal(new Set(rows.map(r=>r[1].toLowerCase())).size,rows.length);
    ctx.activeLang=lang;
    let hits=0;
    for(const [,text,expected] of rows){
      const got=JSON.parse(JSON.stringify(ctx.consultaLocal(text)));
      if(isDeepStrictEqual(got,expected)) hits++;
      else errors.push(lang+" "+text+" => "+JSON.stringify(got)+" != "+JSON.stringify(expected));
    }
    console.log(lang,hits+"/"+rows.length);
  }
  console.log("TOTAL",(corpus.length-errors.length)+"/"+corpus.length);
  assert.ok(!errors.length,"\n"+errors.join("\n"));
});

test("Jerga fuera del corpus: roles, tamaños, combinaciones y límites",()=>{
  const query=s=>JSON.parse(JSON.stringify(ctx.consultaLocal(s)));
  for(const [s,f] of [
    ["Me fui all in desde la BB y perdí.",{position:"BB",wager:"allin:any",outcome:"lost"}],
    ["Pagué el shove en el turn y gané",{wager:"callShove:turn",outcome:"won"}],
    ["Show me hands where I called a shove on the river and lost",{wager:"callShove:river",outcome:"lost"}],
    ["Paguei o all-in no river",{wager:"callShove:river"}],
    ["bet 25% pot on the flop",{wager:"bet:flop:25%"}],
    ["pagué en el turn con 20bb",{streetActions:{turn:"c"},stackBb:[20,20]}],
    ["MiS 3beteos desde la BB",{stat:"threeBet",position:"BB"}],
    ["Fodlee el turn",{streetActions:{turn:"f"}}],
    ["Check-raise",{any:["flop","turn","river"].map(k=>({streetActions:{[k]:"xr"}}))}],
    ["me fui all-in en el river en showdown",{wager:"allin:river",stat:"showdown"}],
  ]) assert.deepEqual(query(s),f,s);
  for(const text of ["No pagué el shove","Jam bubble","Nunca me fui all in","call flop 25%",
    "shove 15bb","overbet river desconocido","no call river","fui all-in contra un rival tight",
    "raise to 3bb contra un jugador pasivo","pagué medio bote en flop","bet 0bb flop","aposté 50% del bote en el river sin showdown ni cbet",
    "Não paguei no river","I never shoved","我没有跟注","не колл ривер","kein Call am Flop"])
    assert.equal(query(text),null,text);
});

test("Un atajo se comparte sin el id local y se revisa antes de guardar",()=>{
  vm.runInContext(fs.readFileSync(path.join(__dirname,"../ui/vocabulario.js"),"utf8"),ctx);
  const entrada={id:"privado",frase:"Mi línea",filtro:{streetActions:{turn:"xr"},position:"BB"},hands:["privada"]};
  const texto=ctx.textoAtajo(entrada);
  assert.ok(!texto.includes("privad"));
  assert.deepEqual(JSON.parse(JSON.stringify(ctx.leerAtajo(texto))),{frase:entrada.frase,filtro:entrada.filtro});
  for(const cambio of [{id:"ajeno"},{schema:"otra"},{frase:" "},{frase:"x".repeat(181)},{filtro:{}},{filtro:{handIds:["privada"]}},{filtro:{wager:"shove:otra"}}]){
    assert.throws(()=>ctx.leerAtajo(JSON.stringify({...JSON.parse(texto),...cambio})));
  }
});

const sinSD={exclude:[{stat:"showdown"}]};
const everyCall=["preflop","flop","turn","river"].map(street=>({streetActions:{[street]:"c"}}));
const alternatives=(...values)=>values.map(startingHand=>({startingHand}));
const examples=[
  // Casos antes no representables: verificar el significado al aceptarlos.
  ["cbet IP",{details:["ip"],any:["flop","turn","river"].map(s=>({stat:"cbet_"+s}))}],
  ["sin showdown",sinSD],
  ["AK sin showdown",{...sinSD,any:alternatives("AKs","AKo")}],
  ["GG sin showdown",{...sinSD,site:"gg"}],
  ["Mis pagos perdidos",{outcome:"lost",any:everyCall}],
  ["My losing calls",{outcome:"lost",any:everyCall}],
  ["hice call sin showdown",{...sinSD,any:everyCall}],
  ["aposté 50% del bote en el river sin showdown",{...sinSD,wager:"bet:river:50%"}],
  ["triple barrel sin showdown",{...sinSD,stat:"cbet_river",streetActions:{flop:"b"}}],
  ["cbet del 50% del bote",{details:["cbet:any:50%"]}],
  ["cbet 1/3 flop",{details:["cbet:flop:1/3"]}],
  ["open a 2bb",{details:["raiseTo:200"],stat:"rfi"}],
  ["raise to 3bb",{details:["raiseTo:300"]}],
  ["menos de 30bb",{details:["lt:30"]}],
  // Combinar condiciones nuevas, variando el orden, el número y la calle.
  ["Torneos de menos de 17 ciegas",{format:"tournament",details:["lt:17"]}],
  ["entre 12 y 28",{stackBb:[12,28]}],
  ["from the cutoff under 19bb",{position:"CO",details:["lt:19"]}],
  ["Meus torneios entre 23 e 49bb",{format:"tournament",stackBb:[23,49]}],
  ["+57bb cash",{format:"cash",stackBb:[57,100000]}],
  ["ganhei sem showdown com mais de 33bb",{...sinSD,outcome:"won",details:["gt:33"]}],
  ["my queens won without showdown",{...sinSD,startingHand:"QQ",outcome:"won"}],
  ["abrí a 2,75x desde HJ",{details:["raiseTo:275"],stat:"rfi",position:"MP2"}],
  ["open raise 3bb desde el cutoff",{details:["raiseTo:300"],stat:"rfi",position:"CO"}],
  ["defended BB vs BTN open",{all:[{stat:"bbCallBtnSteal",sample:"opportunities"},{stat:"defensa_bb",sample:"cases"}]}],
  ["AQo 4bet shove",{stat:"cuatrobet",details:["jam4"],startingHand:"AQo"}],
  ["Hicimos una 3bet desde la SB",{stat:"threeBet",position:"SB"}],
  ["Foldeaste en el turn",{streetActions:{turn:"f"}}],
  ["Foldei pro shove do river",{details:["foldShove:river"]}],
  ["paguei o shove no turn e perdi",{wager:"callShove:turn",outcome:"lost"}],
  ["SB e eu paguei no turn",{position:"SB",streetActions:{turn:"c"}}],
  ["I folded to a c-bet on the flop",{stat:"fold_a_cbet_flop"}],
  ["my 3bet from the small blind against a cutoff open",{position:"SB",details:["open:co"],stat:"threeBet"}],
  ["cold call BTN vs CO open",{position:"BTN",details:["open:co"],stat:"cold_call"}],
  ["foldeé en BB vs CO open",{position:"BB",details:["open:co"],streetActions:{preflop:"f"}}],
  ["3bet vs BTN open",{details:["open:btn"],stat:"threeBet"}],
  ["3bet vs open del botón",{details:["open:btn"],stat:"threeBet"}],
  ["3bet CO vs UTG",{details:["open:utg"],position:"CO",stat:"threeBet"}],
  ["Cold call vs open de CO",{details:["open:co"],stat:"cold_call"}],
  ["Aposté un tercio del bote en el turn",{details:["bet:turn:1/3"]}],
  ["bet 2/3 pot on river",{details:["bet:river:2/3"]}],
  ["Donk bet en el turn con QJs",{details:["donk:turn"],startingHand:"QJs"}],
  ["Check-raise contra una c-bet desde BB",{details:["xrCbet:any"],position:"BB"}],
  ["Mis parejas bajas perdidas",{any:alternatives("22","33","44","55","66"),outcome:"lost"}],
  ["Small pocket pairs from under the gun",{any:alternatives("22","33","44","55","66"),details:["utg"]}],
  ["Show me my losing cash hands where I folded the river",{format:"cash",outcome:"lost",streetActions:{river:"f"}}],
  ["Pagué con top pair en el turn",{details:["topPair:turn"],streetActions:{turn:"c"}}],
];
for(const [text,expected] of examples)test("Condiciones completas · "+text,()=>{
  assert.deepEqual(JSON.parse(JSON.stringify(ctx.consultaLocal(text))),expected);
});

test("Una palabra desconocida, una fase no registrada o una intención no se convierten en filtros parciales",()=>{
  for(const text of ["torneos en burbuja","bolha com 15bb","bubble with kings","mesa final con AA",
    "bad beats de ayer","3bet light","4bet bluff A5s","3bet contra un jugador tight",
    "small pocket pairs on a dry flop","pocket pairs contra un rival débil",
    "sem showdown nem all-in","I never called a shove","no resubí desde SB",
    "pagué una apuesta en el river y no perdí","não dei call no river","paguei no river contra blefe",
    "bet 50% flop seco","shove 20bb","UTG y BB","menos de 15bb y 60bb",
    "call con segundo par contra un farol","all in preflop con cartas desconocidas","perdí 20bb","won over 10bb",
    "fold to an unknown raise","me fizeram algo raro no turn","AA sin showdown en burbuja"]){
    assert.equal(ctx.consultaLocal(text),null,text);
  }
  for(const extra of ["burbuja","bolha","bubble","misterio"]){
    const aviso={};
    assert.equal(ctx.consultaLocal("call river "+extra,new Date(),aviso),null);
    assert.ok(aviso.resto.includes(extra));
  }
});
