const {test}=require("node:test");
const assert=require("node:assert/strict");
const vm=require("node:vm"), fs=require("node:fs"), path=require("node:path");
const root=path.join(__dirname,"..");
const catalog=JSON.parse(fs.readFileSync(path.join(root,"escritorio/src/analisis/catalogo.json")));
const ctx=vm.createContext({
  byId:()=>({addEventListener(){}}), window:{addEventListener(){}}, filter:{addEventListener(){}},
  activeLang:"es", tr:s=>s, metricTitle:m=>m.label, catalog,
});
for(const file of ["study","consultas"])
  vm.runInContext(fs.readFileSync(path.join(root,"ui",file+".js"),"utf8"),ctx);
vm.runInContext("for (const m of catalog) study.catalog.set(m.id,m)",ctx);
const query=q=>JSON.parse(JSON.stringify(ctx.consultaLocal(q,new Date(2026,0,3,13))));
const opp=stat=>({stat,sample:"opportunities"});
const any=(...hands)=>({any:hands.map(startingHand=>({startingHand}))});
const group=(...stats)=>({all:stats.map(stat=>({stat}))});
const plays=streetActions=>({streetActions});
const cases=[
  ["Quiero encontrar mis manos en las que abrí desde el dealer en cash games", {stat:"rfi",position:"BTN",format:"cash"}],
  ["Manos en las que hice openraise desde early position", {stat:"rfi",position:"EP"}],
  ["Opené en el cut-off", {stat:"rfi",position:"CO"}],
  ["Me llegó limpia al botón", {position:"BTN",...opp("rfi")}],
  ["Oportunidades de abrir en la SB",{position:"SB",...opp("rfi")}],
  ["Pude hacer un squeeze desde la BB", {position:"BB",...opp("squeeze")}],
  ["Oportunidades de 3-bet con AQs", {startingHand:"AQs",...opp("threeBet")}],
  ["Me hicieron una 3bet en el cutoff", {position:"CO",...opp("fold_a_3bet")}],
  ["Me hicieron 4-bet", opp("fold_a_4bet")],
  ["Tresbetee desde la ciega mayor", {stat:"threeBet",position:"BB"}],
  ["Manos donde hice four bet con los cohetes", {stat:"cuatrobet",startingHand:"AA"}],
  ["Me retiré frente a una three bet con nueves", {stat:"fold_a_3bet",startingHand:"99"}],
  ["Call al tribet con pareja de ochos", {stat:"call_a_3bet",startingHand:"88"}],
  ["Aislé al limper en posición de botón", {stat:"iso_raise",position:"BTN"}],
  ["Subí sobre limpers desde CO", {stat:"iso_raise",position:"CO"}],
  ["Hice un squeeze preflop", {stat:"squeeze"}],
  ["Coldcall desde SB", {stat:"cold_call",position:"SB"}],
  ["Pagué en frío con sietes", {stat:"cold_call",startingHand:"77"}],
  ["Mis limps con seises", {stat:"limp",startingHand:"66"}],
  ["Oportunidades de robo en el botón", {position:"BTN",...opp("robo")}],
  ["Robé las ciegas", {stat:"robo"}],
  ["Defendí la big blind ante el open del dealer",{all:[opp("bbCallBtnSteal"),{stat:"defensa_bb",sample:"cases"}]}],
  ["Defendí la small blind ante un steal",{stat:"sbDefend"}],
  ["Completé desde la ciega pequeña con cincos",{...opp("rfi_sb"),exclude:[{stat:"rfi"}],all:[{stat:"vpip"}],startingHand:"55"}],
  ["Hice una apuesta de continuación en la cuarta calle",{stat:"cbet_turn"}],
  ["Me hicieron c-bet en el flop",opp("fold_a_cbet_flop")],
  ["C-betear el flop y la cbet del turn",group("cbet_flop","cbet_turn")],
  ["Flop c-bet y turn c-bet",group("cbet_flop","cbet_turn")],
  ["Pasé y pagué en el flop",plays({flop:"xc"})],
  ["Pasé y subí en el turn",plays({turn:"xr"})],
  ["Aposté y foldeé en river",plays({river:"bf"})],
  ["Bet call en quinta calle",plays({river:"bc"})],
  ["Checkeé en flop y aposté en turn",plays({flop:"x",turn:"b"})],
  ["Doble barrel y check river",{stat:"cbet_turn",...plays({flop:"b",river:"x"})}],
  ["Flop check turn bet river call", plays({flop:"x",turn:"b",river:"c"})],
  ["Flop check-call turn check-raise river bet-fold", plays({flop:"xc",turn:"xr",river:"bf"})],
  ["Hice 3bet pot en QQ", {threeBetPot:true,stat:"threeBet",startingHand:"QQ"}],
  ["CB flop", {stat:"cbet_flop"}],
  ["Pagué las tres calles y perdí",{riverCallLost:true,...plays({flop:"c",turn:"c"})}],
  ["Checkeé las tres calles",plays({flop:"x",turn:"x",river:"x"})],
  ["Aposté las tres calles",plays({flop:"b",turn:"b",river:"b"})],
  ["Enfrenté una apuesta en el river",opp("paga_river")],
  ["Tuve que pagar en el turn",opp("paga_turn")],
  ["Vi el flop con pareja de cuatros",{stat:"vio_flop",startingHand:"44"}],
  ["Llegué al showdown con treses",{stat:"showdown",startingHand:"33"}],
  ["Fui al SD y perdí",{stat:"showdown",outcome:"lost"}],
  ["Gané al showdown",{stat:"wsd"}],
  ["Gané tras ver el flop",{stat:"wwsf"}],
  ["Vi el flop y llegué al showdown",group("vio_flop","showdown")],
  ["Terminé en tablas con doses",{outcome:"even",startingHand:"22"}],
  ["Manos que acabaron en positivo con pocket aces",{outcome:"won",startingHand:"AA"}],
  ["Manos en negativo con reinas",{outcome:"lost",startingHand:"QQ"}],
  ["Quiero ver AK de distinto palo", {startingHand:"AKo"}],
  ["Rey as del mismo palo", {startingHand:"AKs"}],
  ["As dama suited", {startingHand:"AQs"}],
  ["A diez offsuit", {startingHand:"ATo"}],
  ["K10s en el botón", {startingHand:"KTs",position:"BTN"}],
  ["Pareja de 10",{startingHand:"TT"}],
  ["Pareja de jacks",{startingHand:"JJ"}],
  ["Pareja de 7",{startingHand:"77"}],
  ["AK",{...any("AKs","AKo")}],
  ["Pagué river con KA",{...any("AKs","AKo"),...plays({river:"c"})}],
  ["QQ+ desde el botón", {position:"BTN",...any("QQ","KK","AA")}],
  ["Pares de mano",any("22","33","44","55","66","77","88","99","TT","JJ","QQ","KK","AA")],
  ["RFI con parejas de 22 a 66",{stat:"rfi",...any("22","33","44","55","66")}],
  ["Mis 3bets con TT-JJ",{stat:"threeBet",...any("TT","JJ")}],
  ["SB con AK suited y gané", {position:"SB",startingHand:"AKs",outcome:"won"}],
  ["No Limit Hold'em en mesas de dinero real", {game:"NLHE",format:"cash"}],
  ["Texas Holdem sin límite en Poker Stars", {game:"NLHE",site:"pokerstars"}],
  ["NLH en mesas de seis jugadores", {game:"NLHE",tableSize:6}],
  ["PLO de cinco cartas en GG Poker",{game:"PLO5",site:"gg"}],
  ["Omaha pot limit de seis cartas", {game:"PLO6"}],
  ["PLO8 en Coin Poker", {game:"PLO4 Hi/Lo",site:"coinpoker"}],
  ["PLO de 4 cartas heads up", {game:"PLO4",tableSize:2}],
  ["MTT en Americas Cardroom 9 handed", {format:"tournament",site:"wpn",tableSize:9}],
  ["Torneos de knockout progresivo", {format:"tournament",namedPko:true}],
  ["Progressive knockout en GG", {namedPko:true,site:"gg"}],
  ["Mesas HU de cash en dólares", {tableSize:2,format:"cash",currency:"USD"}],
  ["Cash en euros y AKo", {format:"cash",currency:"EUR",startingHand:"AKo"}],
  ["Stack inicial de hasta 40bb",{stackBb:[0,40]}],
  ["Hasta 25 ciegas en el botón",{stackBb:[0,25],position:"BTN"}],
  ["Bote mínimo de 40bb",{potMinBb:40}],
  ["Pots de al menos 25 ciegas",{potMinBb:25}],
  ["Call river en diciembre de 2025",{period:"2025-12",...plays({river:"c"})}],
  ["Mis manos de enero 2026 en iPoker",{period:"2026-01",site:"ipoker"}],
  ["El mes anterior en cash",{period:"2025-12",format:"cash"}],
  ["Ayer con mis reyes",{startingHand:"KK",from:new Date(2026,0,2)/1000,to:new Date(2026,0,3)/1000}],
  ["Hoy hice 3bet",{stat:"threeBet",from:new Date(2026,0,3)/1000,to:new Date(2026,0,4)/1000}],
];
for(const [phrase,expected] of cases) test("Jerga · "+phrase,()=>{
  const actual=query(phrase);
  assert.deepEqual(actual,expected);
  JSON.stringify(actual,(key,value)=>{
    if(key==="stat")assert.ok(catalog.some(m=>m.id===value),value);
    return value;
  });
  ctx.raw=JSON.stringify({schema:"aiSuited.study-rule/v1",kind:"filter",name:phrase,filter:actual});
  assert.doesNotThrow(()=>vm.runInContext("parseRule(JSON.parse(raw))",ctx));
});
test("El resumen expresa manos alternativas y condiciones negativas",()=>{
  assert.match(ctx.resumenConsulta(ctx.consultaLocal("AK")) ,/AKs.*AKo/);
  assert.match(ctx.resumenConsulta({stat:"showdown",exclude:[{startingHand:"AA"}]}),/Excluir.*AA/);
});
test("La cantidad pagada o apostada ya no se confunde con el stack",()=>{
  assert.deepEqual(query("pagué 22bb en el river"),{wager:"call:river:22bb"});
  assert.deepEqual(query("hice bet 15bb en el turn"),{wager:"bet:turn:15bb"});
});
test("No perder matices, negaciones, tamaños ni roles",()=>{
  for(const phrase of [
    "No vi el flop", "No defendí BB", "sin showdown ni cbet", "AK sin showdown nunca", "nunca hice tribet",
    "Pagué al rival en flop", "cold call con el rival de la SB", "no limit holdem sin 3betear",
    "cash en euros y dólares", "pagué a 3bb", "bote de hasta 50bb", "open hasta 5bb", "menos de 30bb efectivos",
    "abrí por 3bb", "cash o MTT", "QQs","AAo","QQ+ o 88", "AKs-AJs","AK y QJs","AA+ y 22",
    "TT-77","AK suited offsuit","A10s y 88","AA en PLO5","PLO4 con AK","PLO8 con TT+",
    "jugué contra alguien con reyes", "no limit holdem donde no pagué", "3bet de 5bb","pagué 22bb sin indicar calle","hice bet 15bb en el turn seco",
    "cbet del 50% del bote sin posición desconocida", "cbet en flop seco", "3bet ante UTG", "AJo vs HJ",
    "vi el flop con pareja en mesa", "AA el mes pasado y hoy", "stack efectivo hasta 30bb",
    "stack hasta 20bb y 25bb", "AA con top pair", "fold a donk flop", "cbet a 2bb",
    "me hicieron squeeze", "me hicieron donk flop","3bet 25.5bb","MTT en USD",
    "no vi showdown","torneos mystery bounty", "vs open del CO", "fold frente a cbet del river",
    "en enero sin año", "ayer en burbuja", "AA en mesas de 20 jugadores", "full ring",
  ])assert.equal(query(phrase),null,phrase);
});
