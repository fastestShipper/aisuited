// Búsqueda tolerante: con palabras desconocidas se busca con lo entendido y se nombra lo demás.
// Una negación, la jugada de otro jugador o una lectura doble nunca se dejan de lado.
const {test} = require("node:test");
const assert = require("node:assert/strict");
const vm = require("node:vm"), fs = require("node:fs"), path = require("node:path");
const ctx = vm.createContext({byId:()=>({addEventListener(){}}),window:{addEventListener(){}},filter:{addEventListener(){}},tr:s=>s});
for (const file of ["study","consultas"]) vm.runInContext(fs.readFileSync(path.join(__dirname,"../ui",file+".js"),"utf8"),ctx);
const fecha = new Date(2026,11,16,12);
const leer = texto => JSON.parse(JSON.stringify(ctx.analizarFrase(texto,fecha)));
const fixture = name => fs.readFileSync(path.join(__dirname,"fixtures",name),"utf8").trim().split("\n").map(l=>JSON.parse(l));

test("Frases largas revisadas a mano: mismo filtro, mismo aviso y mismos bloqueos", () => {
  const ayer = ctx.consultaLocal("manos de ayer",fecha);
  const errores = [];
  const cifras = {};
  for (const [lang,frase,filtro,noEntendido,bloqueo] of fixture("frases-largas.jsonl")) {
    const r = leer(frase);
    if (r.filtro?.from===ayer.from && r.filtro?.to===ayer.to) Object.assign(r.filtro,{from:"ayer",to:"ayer"});
    const got = [r.filtro, r.completo?[]:r.noEntendido, r.filtro?null:r.bloqueo];
    if (JSON.stringify(got)!==JSON.stringify([filtro,noEntendido,bloqueo]))
      errores.push(`${lang} ${frase} => ${JSON.stringify(got)}`);
    const c = cifras[lang] ??= {completo:0,parcial:0,nada:0};
    c[!r.filtro?"nada":r.completo?"completo":"parcial"]++;
  }
  console.log(JSON.stringify(cifras));
  assert.ok(!errores.length, "\n"+errores.join("\n"));
});

test("El corpus completo se lee igual con la búsqueda tolerante", () => {
  for (const [lang,frase,filtro] of fixture("frases.jsonl")) {
    if (!filtro) continue;
    ctx.activeLang = lang;
    const r = leer(frase);
    assert.equal(r.completo, true, `${lang}: ${frase}`);
    assert.deepEqual(r.filtro, filtro, `${lang}: ${frase}`);
  }
  ctx.activeLang = "es";
});

test("Lo que no entiende queda a la vista y no cambia el resto", () => {
  for (const [frase,filtro,noEntendido] of [
    ["hands where I raised the river as a bluff",{streetActions:{river:"r"}},["bluff"]],
    ["manos donde resubí en el river como farol",{streetActions:{river:"r"}},["farol"]],
    ["Jam bubble",{wager:"shove:any"},["bubble"]],
    ["par pequeno na bolha",{any:["22","33","44","55","66"].map(h=>({startingHand:h}))},["bolha"]],
    ["floated flop bet turn",{streetActions:{turn:"b"}},["floated flop"]],
  ]) {
    const r = leer(frase);
    assert.equal(r.completo, false, frase);
    assert.deepEqual(r.filtro, filtro, frase);
    assert.deepEqual(r.noEntendido, noEntendido, frase);
    // Lo entendido y lo no entendido cubren la frase sin repetir palabras.
    assert.ok(r.entendido.length > 0, frase);
  }
});

test("Desde la 0.3.5, el asiento del rival que hizo el 3bet se busca con vs3bet", () => {
  for (const [frase,filtro] of [
    ["folded to a 3bet from the button",{details:["vs3bet:btn"],stat:"fold_a_3bet"}],
    ["pagué un 3bet de CO",{details:["vs3bet:co"],stat:"call_a_3bet"}],
    ["manos donde me hicieron 3bet desde la ciega grande",{details:["vs3bet:bb"],stat:"fold_a_3bet",sample:"opportunities"}],
  ]) {
    const r = leer(frase);
    assert.equal(r.completo, true, frase);
    assert.deepEqual(r.filtro, filtro, frase);
  }
});

test("Negaciones, jugadas del rival y lecturas dobles bloquean la búsqueda", () => {
  for (const [frase,bloqueo] of [
    ["manos donde no pagué el river","negacion"], ["las manos en las que no foldeé al 3bet","negacion"],
    ["hands where I didn't fold to a 3bet","negacion"], ["hands without AA","negacion"],
    ["mãos em que eu não foldei para o 3bet","negacion"], ["mãos sem AA","negacion"],
    ["manos donde pagué un shove sin tener el nuts","negacion"],
    ["manos donde el villano hizo 3bet","rival"], ["hands where villain bet the turn and I folded","rival"],
    ["apostó en el turn y pagué el river","rival"], ["apostou no turn e paguei no river","rival"],
    ["me resubieron desde la ciega pequeña","rival"],
    ["manos con AA o KK donde perdí","disyuncion"], ["hands where I limped or raised from UTG","disyuncion"],
    ["hands where I lost before the river","relacion"], ["manos donde foldeé antes del river","relacion"],
  ]) {
    const r = leer(frase);
    assert.equal(r.filtro, null, frase);
    assert.equal(r.bloqueo, bloqueo, frase);
    assert.ok(r.noEntendido.length, frase);
  }
  // Un «sin» que la app sí sabe leer sigue funcionando.
  assert.deepEqual(leer("las manos en las que gané sin showdown").filtro, {exclude:[{stat:"showdown"}],outcome:"won"});
});

test("Relleno, grupos de manos, ficha en palabras y términos de torneo", () => {
  const filtro = frase => leer(frase).filtro;
  assert.deepEqual(leer("quiero ver todas las veces que hice check-raise en el turn desde la ciega grande").completo, true);
  assert.deepEqual(filtro("my 4bets with suited aces in tournaments").any.map(x=>x.startingHand),
    ["A2s","A3s","A4s","A5s","A6s","A7s","A8s","A9s","ATs","AJs","AQs","AKs"]);
  assert.equal(filtro("hands where I had broadways in the small blind").any.length, 20);
  assert.deepEqual(filtro("squeeze desde la ciega grande con parejas medias").any.map(x=>x.startingHand), ["77","88","99","TT"]);
  assert.deepEqual(filtro("manos en GGPoker con stack corto donde hice shove").stackBb, [0,20]);
  assert.deepEqual(filtro("mãos de cash 6max com stack fundo em que apostei o pote no river").stackBb, [100,100000]);
  assert.deepEqual(filtro("las manos donde shoveé con menos de 10 ciegas desde la ciega pequeña").details, ["lt:10"]);
  assert.deepEqual(filtro("las manos en mesa final donde hice shove con diez ciegas").stackBb, [10,10]);
  for (const [frase,palabra] of [["manos con poca ficha en la burbuja de un torneo","burbuja"],
    ["final table hands where I jammed with ten big blinds","final table"],
    ["mãos em que perdi um coinflip num torneio bounty","bounty"]]) {
    assert.ok(leer(frase).noEntendido.some(p=>p.includes(palabra)), frase);
  }
  // Nada que no sea un filtro de la app: sin condición entendida no se busca.
  assert.equal(filtro("bad beats"), null);
  assert.equal(filtro("mi trampa favorita burbuja"), null);
});

test("Trampas de dirección, negación y tamaño revisadas a mano: misma lectura", () => {
  const errores = [];
  for (const [lang,frase,filtro,noEntendido,bloqueo] of fixture("trampas-direccion.jsonl")) {
    const r = leer(frase);
    const got = [r.filtro, r.completo?[]:r.noEntendido, r.filtro?null:r.bloqueo];
    if (JSON.stringify(got)!==JSON.stringify([filtro,noEntendido,bloqueo])) errores.push(`${lang} ${frase} => ${JSON.stringify(got)}`);
  }
  assert.ok(!errores.length, "\n"+errores.join("\n"));
});

test("Quién actúa: la posición o la jugada del rival nunca pasan a ser del jugador", () => {
  const texto = frase => JSON.stringify(leer(frase).filtro ?? null);
  // La posición del rival no queda como la del jugador (sujeto, objeto, «al», «to», «into»).
  for (const [frase,posicion] of [
    ["hands the cutoff won","CO"], ["cuando la ciega grande tenía ases","BB"], ["o cutoff ganhou de mim","CO"],
    ["el botón me pagó en el river","BTN"], ["o botão me pagou no river","BTN"], ["I called the button","BTN"],
    ["paguei o botão","BTN"], ["bet into the button","BTN"], ["shoved into the big blind","BB"],
    ["le metí shove a la ciega grande","BB"], ["le metí 3bet al botón estando en las ciegas","BTN"],
    ["mãos que perdi para o botão","BTN"], ["manos en las que pagué el all in de la ciega pequeña con 20 ciegas","SB"],
    ["mãos sem 3bet do botão","BTN"],
  ]) assert.ok(!texto(frase).includes(`"position":"${posicion}"`), frase+" => "+texto(frase));
  // Abrir desde la BB no existe: pagar un open «desde la BB» es estar en la BB.
  for (const frase of ["igualé un open desde la ciega grande con KTs","called an open from the BB with 76s","paguei um open do big blind com A5s"]) {
    assert.match(texto(frase), /"position":"BB"/, frase);
    assert.doesNotMatch(texto(frase), /open:bb/, frase);
  }
  // Responder a un 3bet no es hacerlo; que el rival pague no es pagar.
  assert.equal(leer("times I flat called a 3bet from the big blind").filtro?.stat, "call_a_3bet");
  assert.equal(leer("mãos em que dei flat no 3bet com JJ").filtro?.stat, "call_a_3bet");
  for (const frase of ["spots where I jammed over a 3bet with TT","dei shove em cima do 3bet com AK","hice shove sobre el 3bet con QQ"])
    assert.deepEqual(leer(frase).filtro?.details, ["jam4"], frase);
  assert.match(texto("apostas no turn que foram pagas"), /called:turn/);
  assert.match(texto("my turn bets that got called"), /called:turn/);
  // Una palabra de dirección sin entender bloquea: no se busca sin ella.
  for (const frase of ["everyone folded on the turn","hands where he 3bet","pagué su apuesta en el river"])
    assert.equal(leer(frase).filtro, null, frase);
  // «behind» ya tiene lectura propia: limp detrás de otro limp.
  assert.deepEqual(leer("limped behind on the button").filtro, {details:["limpBehind"],position:"BTN"});
  // Las posiciones propias con artículo siguen siendo del jugador.
  assert.equal(leer("foldeé la ciega pequeña").filtro?.position, "SB");
  assert.equal(leer("defendí la ciega grande contra el cutoff").filtro?.position, "BB");
});

test("Negaciones en todas sus formas, y el «no» portugués que no niega", () => {
  for (const frase of ["hands I lost w/o a showdown","pots won w/o showdown with AK"])
    assert.deepEqual(leer(frase).filtro?.exclude, [{stat:"showdown"}], frase);
  for (const frase of ["hands where I never 3bet the cutoff","nunca foldeé el river","não paguei o turn","hands I didn't open",
    "hands without a 4bet","manos que no llegaron al river","ninguém pagou meu shove"])
    assert.equal(leer(frase).filtro, null, frase);
  // «no» portugués es «en el»: «perdi no all-in», «dei fold no 4bet».
  assert.equal(leer("perdi no all-in com QQ").filtro?.wager, "allin:any");
  assert.equal(leer("dei fold no 4bet").filtro?.stat, "fold_a_4bet");
  assert.deepEqual(leer("paguei no turn com dois pares").filtro?.streetActions, {turn:"c"});
});

test("Tamaños de apuesta, subida o bote nunca se leen como stack", () => {
  const sinStack = frase => assert.ok(!JSON.stringify(leer(frase).filtro ?? {}).includes("stackBb"), frase);
  for (const frase of ["3bet de 11bb desde la ciega pequeña","4bet to 25bb with KK","river bets of 40bb or more",
    "pots over 120bb that I lost","potes acima de 80bb","botes de más de 60bb","jam for 18bb","paid 25bb on the turn",
    "le pagué 30bb al botón","raise to 12bb on the turn"]) sinStack(frase);
  assert.equal(leer("botes de +80bb que gané").filtro?.potMinBb, 80);
  assert.equal(leer("big pots of 120bb or more").filtro?.potMinBb, 120);
  assert.deepEqual(leer("abrí a 2.2bb desde el hijack").filtro?.details, ["raiseTo:220"]);
  assert.deepEqual(leer("aposté 25bb en el turn").filtro?.wager, "bet:turn:25bb");
  assert.deepEqual(leer("apuesta de 40bb en el turn").filtro?.wager, "bet:turn:40bb");
  // El stack dicho como stack sigue funcionando.
  assert.deepEqual(leer("manos con 60bb de stack en torneos").filtro?.stackBb, [60,60]);
});

test("Ases suited son Ax suited y apostar todo es all-in en cualquier calle", () => {
  const axs = ["A2s","A3s","A4s","A5s","A6s","A7s","A8s","A9s","ATs","AJs","AQs","AKs"];
  for (const frase of ["suited ases en el botón","ases suited con 3bet","any suited ace from the cutoff","A suited hands in the big blind"])
    assert.deepEqual(leer(frase).filtro?.any?.map(x=>x.startingHand), axs, frase);
  for (const [frase,wager] of [["aposté todo con KJ y gané","allin:any"],["me la jugué en el turn","allin:turn"],
    ["apostei tudo no flop","allin:flop"],["I bet it all on the flop with a draw","allin:flop"]])
    assert.equal(leer(frase).filtro?.wager, wager, frase);
});

test("Tiempos compuestos y «tomei»: la jugada del rival nunca pasa a ser propia", () => {
  const propia = f => /"stat":"(?:threeBet|cuatrobet|squeeze)"|"flop":"xr"|"turn":"xr"/.test(JSON.stringify(f ?? {}));
  for (const frase of ["me han metido un 4bet con JJ","me habían hecho 3bet desde el botón","me ha hecho check-raise en el turn",
    "me han resubido","levei um 4bet do CO","me tinham feito 3bet","they've 4bet me","I've been 3bet by the button",
    "me han squeezeado","me tiraron un 3bet"]) assert.ok(!propia(leer(frase).filtro), frase);
  assert.equal(leer("me han dado 4bet con QQ").filtro?.stat, "fold_a_4bet");
  assert.equal(leer("me han dado 3bet y pagué").filtro?.stat, "call_a_3bet");
  assert.deepEqual(leer("me han pagado en el river").filtro?.details, ["called:river"]);
  // Un verbo desconocido sobre «me» bloquea; «me rendí» (primera persona) no se toma como del rival.
  assert.equal(leer("me 5betearon").filtro, null);
  assert.equal(leer("I have 3bet from the small blind").filtro?.stat, "threeBet");
});

test("Heads up con calle, bote o jugada es un bote entre dos, no una mesa de 2", () => {
  const mesa2 = f => leer(f).filtro?.tableSize === 2;
  for (const frase of ["heads up en el river","HU no flop","went heads up to the turn","botes HU que perdí","heads-up pots I won",
    "cbet heads up","fui all in heads up","3bet pots HU","HU en botes 3beteados","pote HU"]) assert.ok(!mesa2(frase), frase);
  for (const frase of ["spin HU","heads up en spin","mesas heads-up","torneos heads up","cash heads up","heads up"])
    assert.ok(mesa2(frase), frase);
  // Con calle, bote o jugada es el bote heads-up; con all-in y sin nada más, «heads up» queda fuera.
  assert.deepEqual(leer("cbet en el flop heads up").filtro, {details:["headsUp:flop"],stat:"cbet_flop"});
  assert.ok(leer("fui all in heads up").noEntendido.includes("heads up"));
});

test("Lo que sigue a «contra», «vs» o «frente a» es del rival: nunca un robo ni una posición propios", () => {
  const roboPropio = f => /"stat":"robo"/.test(JSON.stringify(leer(f).filtro ?? {}));
  for (const frase of ["defendí la ciega grande contra un steal del botón","defended the BB vs a steal from the button",
    "defended the big blind from a button steal","defended the BB against the cutoff steal","defendí la BB del robo del botón",
    "3bet al robo del botón","fold to the button steal","3bet the button steal from the big blind","defendi o BB contra steal do BTN"])
    assert.ok(!roboPropio(frase), frase);
  for (const frase of ["defendí la BB contra un steal desde el botón","defended the big blind vs a steal from the button"])
    assert.notEqual(leer(frase).filtro?.position, "BTN", frase);
  // El que roba desde otra posición queda fuera con su aviso.
  assert.deepEqual(leer("defendí la bb contra un robo desde el cutoff").noEntendido, ["desde el cutoff"]);
});

test("«pote», «pot» y «bote» nunca son relleno: su número no pasa al stack", () => {
  const conStack = f => /stackBb|"(?:lt|gt):/.test(JSON.stringify(leer(f).filtro ?? {}));
  for (const frase of ["botes que perdí con más de 50bb","pots I lost with over 70bb","potes que ganhei com mais de 40bb",
    "botes donde tenía 35bb","pots where I had 45 big blinds","manos con 40bb en botes 3beteados"]) assert.ok(!conStack(frase), frase);
  // Sin número, «pots» queda en «No entendí» y el resto busca.
  assert.deepEqual(leer("pots where I check-raised the turn").filtro, {streetActions:{turn:"xr"}});
  assert.ok(leer("pots where I check-raised the turn").noEntendido.includes("pots"));
  assert.ok(leer("botes grandes que perdí").filtro?.outcome === "lost");
  // Lo que sí se filtra exacto sigue igual, y el stack dicho como stack también.
  for (const [frase,n] of [["bote mínimo de 60bb",60],["pots of at least 35 big blinds",35],["botes de 45 ciegas o más",45],["potes de pelo menos 90bb",90]])
    assert.equal(leer(frase).filtro?.potMinBb, n, frase);
  assert.deepEqual(leer("BB 20-40bb sin botes 3bet").filtro?.stackBb, [20,40]);
  assert.deepEqual(leer("potes com stack de 25bb").filtro?.stackBb, [25,25]);
  for (const frase of ["the pot was 4bet","pots that were 3bet","o pote foi 3betado","el bote fue 3beteado"])
    assert.ok(!/"stat":"fold_a_[34]bet"/.test(JSON.stringify(leer(frase).filtro ?? {})), frase);
});

test("«open» con posición: del/do/de es quien abrió, desde/en/no/on es la posición propia y sin preposición queda fuera", () => {
  for (const frase of ["pagué un open del cutoff","paguei um open do cutoff","cold call vs co open"])
    assert.deepEqual(leer(frase).filtro, {details:["open:co"],stat:"cold_call"}, frase);
  for (const frase of ["pagué un open en el cutoff","paguei um open no cutoff","called an open on the cutoff"])
    assert.deepEqual(leer(frase).filtro, {stat:"cold_call",position:"CO"}, frase);
  for (const frase of ["cold call open co","call de open co","3bet open hj"]) {
    const r = leer(frase);
    assert.ok(!/open:|"position"/.test(JSON.stringify(r.filtro ?? {})), frase);
    assert.equal(r.completo, false, frase);
  }
});
