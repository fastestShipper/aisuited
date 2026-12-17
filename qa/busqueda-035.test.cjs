// Búsqueda 0.3.5: conceptos nuevos que se filtran con la mano guardada y lecturas que nunca deben cambiar de sentido.
// El criterio de cada concepto está en GLOSARIO.md.
const {test} = require("node:test");
const assert = require("node:assert/strict");
const vm = require("node:vm"), fs = require("node:fs"), path = require("node:path");
const ctx = vm.createContext({byId:()=>({addEventListener(){}}),window:{addEventListener(){}},filter:{addEventListener(){}},tr:s=>s});
for (const file of ["study","consultas"]) vm.runInContext(fs.readFileSync(path.join(__dirname,"../ui",file+".js"),"utf8"),ctx);
const fecha = new Date(2026,11,16,12);
const leer = texto => JSON.parse(JSON.stringify(ctx.analizarFrase(texto,fecha)));
const filtro = texto => leer(texto).filtro;
const pequenas = ["22","33","44","55","66"].map(h=>({startingHand:h}));

test("Lo publicado en 0.3.4 que se leía al revés: el call no es una jugada propia y el set o la posición del rival no son del jugador", () => {
  // Un verbo de call delante de la jugada: nunca «hice 4bet».
  for (const frase of ["llamé un 4bet","le di call al 4bet","called the 4bet","calleé el 4bet"])
    assert.ok(!/cuatrobet|fourBet/.test(JSON.stringify(filtro(frase) ?? {})), frase);
  assert.deepEqual(filtro("llamé el 3bet desde la BB"), {stat:"call_a_3bet",position:"BB"});
  // «al del botón», «pro cara do botão»: la posición es la del rival y queda fuera.
  for (const [frase,fuera] of [["al del botón le hice 3bet","al del botón"],["3bet al de la ciega","al de la ciega"],
    ["dei 3bet pro cara do botão","pro cara do botão"],["el del botón me pagó en el river","el del botón"]]) {
    const r = leer(frase);
    assert.ok(!/"position"/.test(JSON.stringify(r.filtro ?? {})), frase);
    assert.ok(r.noEntendido.join(" ").includes(fuera), frase);
  }
  // El set del rival: «vsset», nunca un set propio.
  for (const frase of ["perdí contra un set","perdi pra set","lost to a set","ran my overpair into a set","perdi pra set com overpair"]) {
    const texto = JSON.stringify(filtro(frase));
    assert.match(texto, /"vsset"/, frase);
    assert.doesNotMatch(texto, /"set:/, frase);
  }
  // Bote 4bet, hecho o enfrentado.
  for (const frase of ["4bet pot","bote de 4bet","pote 4bet","pots that were 4bet"])
    assert.deepEqual(filtro(frase), {details:["fourBetPot"]}, frase);
});

test("Botes multiway y heads-up, c-bet retrasada, limp detrás y botes de squeeze", () => {
  for (const [frase,esperado] of [
    ["botes multiway donde hice cbet en el flop",{details:["multiway:flop"],stat:"cbet_flop"}],
    ["potes com três jogadores no flop",{details:["players:3"]}],
    ["four-way pots on the flop",{details:["players:4"]}],
    ["pots that went to the river multiway",{details:["multiway:river"]}],
    ["check-raise no flop em potes heads up",{details:["headsUp:flop"],streetActions:{flop:"xr"}}],
    ["heads up on the river",{details:["headsUp:river"]}],
    ["cbet retrasada en el turn",{details:["delayedCbet"]}],
    ["delayed c-bets after checking the flop",{details:["delayedCbet"]}],
    ["hice limp detrás de otro limper",{details:["limpBehind"]}],
    ["overlimp do cutoff",{details:["limpBehind"],position:"CO"}],
    ["squeeze pots I won",{details:["squeezePot"],outcome:"won"}],
    ["potes 4bet com AK",{details:["fourBetPot"],any:[{startingHand:"AKs"},{startingHand:"AKo"}]}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // La mesa de dos sigue siendo la mesa; «heads up» con un all-in y nada más no se adivina.
  assert.deepEqual(filtro("mesas heads up"), {tableSize:2});
  assert.deepEqual(filtro("heads up tables"), {tableSize:2});
  assert.ok(leer("shove heads up").noEntendido.includes("heads up"));
});

test("Tamaño de la subida y del bote final, con «más de» y «menos de» en su sentido", () => {
  for (const [frase,esperado] of [
    ["manos con 3bet a 9bb",{details:["raiseTo:900"],stat:"threeBet"}],
    ["3bet to 12bb out of position",{details:["raiseTo:1200","oop"],stat:"threeBet"}],
    ["4bet para 22bb",{details:["raiseTo:2200"],stat:"cuatrobet"}],
    ["abri para 2,5bb no hijack",{details:["raiseTo:250"],stat:"rfi",position:"MP2"}],
    ["botes de más de 100bb que perdí",{details:["potGt:100"],outcome:"lost"}],
    ["pots under 20bb",{details:["potLt:20"]}],
    ["potes menores que 20bb",{details:["potLt:20"]}],
    ["final pot over 200bb",{details:["potGt:200"]}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // «3bet de 12bb» puede ser el stack: el tamaño queda fuera y no se lee como stack.
  const r = leer("3bet de 12bb fuera de posición");
  assert.deepEqual(r.filtro, {details:["oop"],stat:"threeBet"});
  assert.deepEqual(r.noEntendido, ["de 12bb"]);
  // Un «raise a 10bb» después del flop no es el tamaño de la apertura.
  assert.equal(filtro("raised to 10bb on the flop"), null);
});

test("Set mining, gappers, proyectos y manos hechas", () => {
  for (const [frase,esperado] of [
    ["pagué con parejas chicas para ligar set",{details:["callRaise"],any:pequenas}],
    ["set mining on the button",{details:["callRaise"],position:"BTN",any:pequenas}],
    ["paguei um aumento com 76s",{details:["callRaise"],startingHand:"76s"}],
    ["suited gappers desde el botón",{position:"BTN",any:["42s","53s","64s","75s","86s","97s","T8s","J9s","QTs","KJs","AQs"].map(h=>({startingHand:h}))}],
    ["proyecto de color que no ligó en el river",{details:["missedFlush"]}],
    ["missed straight draw and I bet the river",{details:["missedStraight"],streetActions:{river:"b"}}],
    ["projetos furados no river",{details:["missedDraw"]}],
    ["proyecto de escalera abierto en el flop",{details:["oesd:flop"]}],
    ["gutshot no turn",{details:["gutshot:turn"]}],
    ["all in en el flop con proyecto de color",{details:["flushDraw:flop"],wager:"allin:flop"}],
    ["dobles parejas en el river y perdí",{details:["twoPair:river"],outcome:"lost"}],
    ["flopped two pair",{details:["twoPair:flop"]}],
    ["trips on the flop",{details:["trips:flop"]}],
    ["trinca no turn",{details:["threeKind:turn"]}],
    ["ganhei com sequência no river",{details:["straight:river"],outcome:"won"}],
    ["foldeé con trío en el river",{details:["threeKind:river"],streetActions:{river:"f"}}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // Un proyecto nunca es la mano hecha: ni color ni escalera.
  for (const frase of ["doble barril con proyecto de color","double barrel with a flush draw","double barrel com projeto de flush",
    "flush draw no flop e foldei o turn","missed flush on the river and lost","escalera de color en el river"])
    assert.doesNotMatch(JSON.stringify(filtro(frase) ?? {}), /"(?:flush|straight):/, frase);
});

test("Hero call, hero fold, farol en el river y respuestas a una subida", () => {
  for (const [frase,esperado] of [
    ["hero call en el river",{details:["heroCall"]}],
    ["fiz hero call e ganhei",{details:["heroCall"],outcome:"won"}],
    ["hero folds on the river",{details:["heroFold"]}],
    ["faroles en el river que me pagaron",{details:["riverBluff","called:river"]}],
    ["river bluffs",{details:["riverBluff"]}],
    ["me resubieron en el flop",{details:["facingRaise:flop"]}],
    ["check-raised the turn and got reraised",{details:["facingRaise:turn"],streetActions:{turn:"xr"}}],
    ["folded to a flop check-raise",{details:["foldXR:flop"]}],
    ["paguei check-raise no turn",{details:["callXR:turn"]}],
    ["me han hecho check raise y foldeé",{details:["foldXR:any"]}],
    ["limp-raise preflop",{details:["limpRaise"]}],
    ["limp-called a raise",{details:["limpCall"]}],
    ["3bet pots where I was the caller",{threeBetPot:true,stat:"call_a_3bet"}],
    ["botes 3bet como agresor desde el botón",{threeBetPot:true,stat:"threeBet",position:"BTN"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // El farol pagado y la mano contra la que se perdió son del rival: nunca propios.
  for (const frase of ["pagué un farol en el river","called a river bluff","paguei um blefe no river",
    "lost to two pair","perdi pra dois pares","lost to a straight","perdí contra un full"])
    assert.equal(filtro(frase), null, frase);
  assert.deepEqual(filtro("lost with two pair"), {details:["twoPair:last"],outcome:"lost"});
  // La calle nombrada tras «heads up» o «multiway» vale para la c-bet y para el bote.
  assert.deepEqual(filtro("cbet heads up on the flop"), {details:["headsUp:flop"],stat:"cbet_flop"});
  assert.deepEqual(filtro("cbet multiway no turn"), {details:["multiway:turn"],stat:"cbet_turn"});
  // «from BTN» es la posición propia; «del botón», la del limper.
  assert.deepEqual(filtro("iso raise limper from BTN"), {stat:"iso_raise",position:"BTN"});
  assert.deepEqual(filtro("aislé al limper del botón"), {details:["limper:btn"],stat:"iso_raise"});
  // La escalera de color no se filtra ni se lee como escalera o color.
  assert.equal(filtro("escalera real en el river"), null);
  assert.equal(filtro("perdi pra set mining"), null);
  // Un farol fuera del river no tiene criterio: queda fuera.
  assert.equal(filtro("mis faroles en el turn"), null);
  // La posición desde la que resubió el rival nunca pasa a ser la del jugador.
  for (const frase of ["me resubieron desde la ciega pequeña","got reraised from the big blind","tomei reraise do botão"])
    assert.equal(filtro(frase), null, frase);
});

test("«vs» con la posición del que abrió cuando la jugada ya dice quién actúa", () => {
  for (const [frase,esperado] of [
    ["3bet vs btn y perdí",{details:["open:btn"],outcome:"lost",stat:"threeBet"}],
    ["3bet desde la ciega pequeña contra el botón",{details:["open:btn"],stat:"threeBet",position:"SB"}],
    ["3bet the cutoff from the button",{details:["open:co"],stat:"threeBet",position:"BTN"}],
    ["dei 3bet no cutoff do botão",{details:["open:co"],stat:"threeBet",position:"BTN"}],
    ["3bet ante UTG",{details:["open:utg"],stat:"threeBet"}],
    ["KK facing a 4bet",{stat:"fold_a_4bet",sample:"opportunities",startingHand:"KK"}],
    ["iso raise contra limper del cutoff",{details:["limper:co"],stat:"iso_raise"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // La apertura o el robo del rival nunca pasan a ser propios.
  for (const frase of ["I 3bet the small blind's open","3bet the button steal","3bet vs BTN open"])
    assert.doesNotMatch(JSON.stringify(filtro(frase)), /"(?:rfi|robo)"/, frase);
  // Subir sobre un limper no es un 3bet: no se adivina.
  for (const frase of ["3bet a un limper","3bet a limper","3bet em um limper"]) assert.equal(filtro(frase), null, frase);
  // Desde la 0.3.5, la posición del rival como sujeto del 3bet es la del rival (vs3bet), nunca la del jugador.
  const bb = leer("abrí el botón y la BB me hizo 3bet");
  assert.deepEqual(bb.filtro, {details:["vs3bet:bb"],all:[{stat:"fold_a_3bet",sample:"opportunities"},{stat:"rfi"}],position:"BTN"});
  assert.equal(bb.completo, true);
});

test("Ronda 2 · el tamaño que va con «ante», «vs», «a un» o «contra» es del rival: nunca va a raiseTo", () => {
  for (const frase of ["foldeé la BB ante un min raise","folded the BB to a min raise","pagué un min raise en la BB",
    "pagué un minraise en la BB","defending the big blind vs a min-raise"]) {
    const r = leer(frase);
    assert.doesNotMatch(JSON.stringify(r.filtro ?? {}), /raiseTo/, frase);
  }
  assert.deepEqual(filtro("foldeé la BB ante un min raise"),
    {position:"BB",stat:"defensa_bb",sample:"opportunities",exclude:[{stat:"defensa_bb"}]});
  assert.deepEqual(filtro("pagué un min raise en la BB"), {stat:"cold_call",position:"BB"});
  // El min raise propio sigue siendo una subida a 2 ciegas.
  assert.deepEqual(filtro("I min raised from the button"), {details:["raiseTo:200"],position:"BTN"});
  // Todas las formas del bote 4bet, con o sin resultado.
  for (const frase of ["4bet pots ganados","4bet pote ganho","botes 4bet con AK","el bote fue 4beteado"])
    assert.match(JSON.stringify(filtro(frase)), /"fourBetPot"/, frase);
  assert.deepEqual(filtro("3bet pote ganho"), {threeBetPot:true,outcome:"won"});
});

test("Ronda 2 · varias condiciones claras se suman en vez de bloquear", () => {
  for (const [frase,esperado] of [
    ["iso a 4bb sobre un limper",{details:["raiseTo:400"],stat:"iso_raise"}],
    ["check fold en el turn",{streetActions:{turn:"xf"}}],
    ["reshove 25bb",{all:[{any:[{details:["jam3"]},{details:["jam4"]}]}],stackBb:[25,25]}],
    ["open shove 10bb",{wager:"shove:any",stackBb:[10,10],stat:"rfi"}],
    ["abrí a 3x y me pagaron dos",{details:["players:3","called:preflop","raiseTo:300"],stat:"rfi"}],
    ["me 3betearon con 40bb y pagué",{stackBb:[40,40],stat:"call_a_3bet"}],
    ["all-in con menos de 15bb y me pagaron",{details:["shoveCalled:any","lt:15"],wager:"allin:any"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  const ases = filtro("3bet con ases suited y me pagaron");
  assert.equal(ases.stat, "threeBet");
  assert.deepEqual(ases.details, ["called:preflop"]);
  // Un «shove 15bb» suelto puede ser el tamaño de un all-in postflop: sigue sin filtro.
  assert.equal(filtro("shove 15bb"), null);
});

test("Ronda 2 · la jugada del rival contra el jugador usa su filtro «frente a»; lo que no se sabe sigue bloqueado", () => {
  for (const [frase,esperado] of [
    ["he 3bet me",{stat:"fold_a_3bet",sample:"opportunities"}],
    ["villain 4bet me",{stat:"fold_a_4bet",sample:"opportunities"}],
    ["el rival me hizo check-raise y pagué",{details:["callXR:any"]}],
    ["me dieron check-raise en el flop y foldeé",{details:["foldXR:flop"]}],
    ["villain check-raised me on the turn and I called",{details:["callXR:turn"]}],
    ["villain donked into me",{details:["facingDonk:any"]}],
    ["o vilão deu donk no turn",{details:["facingDonk:turn"]}],
    ["me hicieron squeeze y pagué",{details:["callSqueeze"]}],
    ["got squeezed and folded",{details:["foldSqueeze"]}],
    ["tomei squeeze",{details:["facingSqueeze"]}],
    ["he 4bet me and I called",{details:["callFourBet"]}],
    ["levei 4bet e paguei",{details:["callFourBet"]}],
    ["llamé un 4bet",{details:["callFourBet"]}],
    ["call a 4bet",{details:["callFourBet"]}],
    ["paguei o 4bet",{details:["callFourBet"]}],
    ["he called my 3bet",{details:["called:preflop"],stat:"threeBet"}],
    ["villain folded",{outcome:"won",exclude:[{stat:"showdown"}]}],
    ["se tiró",{outcome:"won",exclude:[{stat:"showdown"}]}],
    ["el rival se tiró en el river",{outcome:"won",exclude:[{stat:"showdown"}],all:[{any:[{streetActions:{river:"b"}},{streetActions:{river:"r"}}]}]}],
    ["villain folded preflop",{outcome:"won",exclude:[{stat:"showdown"}],all:[{streetActions:{preflop:"r"}}],details:["noFlop"]}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  for (const frase of ["villain bet the turn","villain limped","el rival hizo squeeze","villain folded to my 3bet",
    "villain was an angry reg","sentí que el rival tenía nuts","villain had the nuts"])
    assert.equal(filtro(frase), null, frase);
});

test("Ronda 2 · negaciones con una lectura positiva segura; las demás siguen bloqueadas", () => {
  for (const [frase,esperado] of [
    ["no vi flop",{details:["noFlop"]}],
    ["didn't see a flop",{details:["noFlop"]}],
    ["não vi o flop",{details:["noFlop"]}],
    ["no pagué el 3bet",{stat:"fold_a_3bet",sample:"opportunities",exclude:[{stat:"call_a_3bet"}]}],
    ["não paguei o 3bet",{stat:"fold_a_3bet",sample:"opportunities",exclude:[{stat:"call_a_3bet"}]}],
    ["didn't c-bet as the raiser",{stat:"cbet_flop",sample:"opportunities",exclude:[{stat:"cbet_flop"}]}],
    ["didn't c-bet the turn",{stat:"cbet_turn",sample:"opportunities",exclude:[{stat:"cbet_turn"}]}],
    ["proyecto que no pegó",{details:["missedDraw"]}],
    ["flush draw que no pegó",{details:["missedFlush"]}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  for (const frase of ["no gané con AA","no abrí desde UTG","nunca hice 3bet","no vi el river","no pagué la cbet, resubí","no abrí y pagué un 3bet"]) {
    const r = leer(frase);
    assert.equal(r.filtro, null, frase);
    assert.equal(r.bloqueo, "negacion", frase);
  }
});

test("Ronda 2 · abreviaturas, cifras con signo y erratas de una letra en palabras de poker largas", () => {
  for (const frase of ["bvb","blind v blind","blind vs blind","blinds vs blinds"])
    assert.deepEqual(filtro(frase), {details:["bvb"]}, frase);
  for (const frase of ["resteal","re-steal"])
    assert.deepEqual(filtro(frase), {all:[{any:[{details:["open:co"]},{details:["open:btn"]},{details:["open:sb"]}]}],stat:"threeBet"}, frase);
  for (const frase of ["reshove","re-shove"])
    assert.deepEqual(filtro(frase), {all:[{any:[{details:["jam3"]},{details:["jam4"]}]}]}, frase);
  assert.deepEqual(filtro("<12bb"), {details:["lt:12"]});
  assert.deepEqual(filtro(">40bb"), {details:["gt:40"]});
  assert.deepEqual(filtro("-15bb"), {details:["lt:15"]});
  assert.deepEqual(filtro("triple barel"), filtro("triple barrel"));
  assert.deepEqual(filtro("check raize"), filtro("check raise"));
  assert.deepEqual(filtro("showdwon"), {stat:"showdown"});
  // Plurales y palabras reales no se «corrigen»; dos letras de diferencia tampoco.
  assert.deepEqual(filtro("Disparei dois barris"), filtro("disparei dois barris"));
  assert.notEqual(filtro("Disparei dois barris"), null);
  assert.equal(filtro("triple barell"), null);
});

test("Ronda 2 · términos de torneo sin filtro: «No entendí» y búsqueda parcial con el resto", () => {
  for (const [frase,fuera] of [["mesa final y abrí desde el botón","mesa final"],["en la burbuja hice shove con 10bb","burbuja"],
    ["spots de ICM en la BB","ICM"],["final table open shove con 12bb","final table"]]) {
    const r = leer(frase);
    assert.ok(r.filtro, frase);
    assert.equal(r.completo, false, frase);
    assert.ok(r.noEntendido.join(" ").includes(fuera), frase);
  }
  assert.equal(filtro("mesa final"), null);
});

test("Ronda 2 · la respuesta del jugador con la cifra de stack en medio, y el tamaño de la resubida del rival fuera", () => {
  for (const [frase,esperado] of [
    ["got 3bet with 30bb and folded",{stackBb:[30,30],stat:"fold_a_3bet"}],
    ["tomei 3bet com 50bb e paguei",{stackBb:[50,50],stat:"call_a_3bet"}],
    ["got 4bet with 60bb and called",{details:["callFourBet"],stackBb:[60,60]}],
    ["limped with 12bb and got raised",{details:["raisedAfterLimp"],stackBb:[12,12],stat:"limp"}],
    ["dei limp e tomei raise",{details:["raisedAfterLimp"],stat:"limp"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  for (const [frase,esperado,fuera] of [
    ["pagué un 3bet a 11bb",{stat:"call_a_3bet"},"a 11bb"],
    ["folded to a 4bet to 25bb",{stat:"fold_a_4bet"},"to 25bb"],
  ]) {
    const r = leer(frase);
    assert.deepEqual(r.filtro, esperado, frase);
    assert.ok(r.noEntendido.join(" ").includes(fuera), frase);
  }
  // El tamaño de tu propia resubida sigue siendo raiseTo.
  assert.deepEqual(filtro("3bet a 9bb"), {details:["raiseTo:900"],stat:"threeBet"});
});

test("Ronda 3 · con «em mim», «on me» o una posición como sujeto, la jugada es del rival y nunca del jugador", () => {
  for (const [frase,esperado] of [
    ["o cara deu shove em mim",{details:["facingShove:any"]}],
    ["ele deu shove pra mim",{details:["facingShove:any"]}],
    ["o reg deu 3bet em mim",{stat:"fold_a_3bet",sample:"opportunities"}],
    ["ela deu check-raise em mim",{details:["facingXR:any"]}],
    ["el tipo me metió shove",{details:["facingShove:any"]}],
    ["el reg me tiró un all-in",{details:["facingShove:any"]}],
    ["shoved on me",{details:["facingShove:any"]}],
    ["villain jammed into me",{details:["facingShove:any"]}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // Sin filtro «frente a», sigue bloqueada; nunca como apuesta o subida propia.
  for (const frase of ["o vilão deu raise em mim","o reg deu bet em mim","he bet into me on the river","villain min-raised me"])
    assert.equal(filtro(frase), null, frase);
  // La posición que hace la jugada contra el jugador queda fuera.
  for (const [frase,fuera] of [["el botón me metió shove","el botón"],["the button shoved on me","the button"],["BB shoved on me","BB"],
    ["el cutoff me shoveó","el cutoff"]]) {
    const r = leer(frase);
    assert.ok(r.filtro, frase);
    assert.doesNotMatch(JSON.stringify(r.filtro), /"position"/, frase);
    assert.ok(r.noEntendido.join(" ").includes(fuera), frase);
  }
  // El 3bet o el squeeze del rival sujeto se busca por su asiento (vs3bet desde la 0.3.5).
  for (const frase of ["o SB deu 3bet em mim","the SB 3bet me","la SB me hizo 3bet"])
    assert.deepEqual(filtro(frase), {details:["vs3bet:sb"],stat:"fold_a_3bet",sample:"opportunities"}, frase);
  assert.equal(filtro("SB folded to me"), null);
  assert.deepEqual(filtro("folded to me in the SB"), {stat:"rfi",sample:"opportunities",position:"SB"});
  assert.deepEqual(filtro("desde la BB me tiré").position, "BB");
});

test("Ronda 3 · resteal: la posición nombrada de quien abrió manda; sin ella, CO, BTN o SB", () => {
  for (const [frase,esperado] of [
    ["3bet de resteal al cutoff",{details:["open:co"],stat:"threeBet"}],
    ["resteal vs CO",{details:["open:co"],stat:"threeBet"}],
    ["resteal contra el botón",{details:["open:btn"],stat:"threeBet"}],
    ["resteal desde la SB al botón",{details:["open:btn"],stat:"threeBet",position:"SB"}],
    ["resteal con A5s al cutoff",{details:["open:co"],stat:"threeBet",startingHand:"A5s"}],
    ["resteal desde la BB",{all:[{any:[{details:["open:co"]},{details:["open:btn"]},{details:["open:sb"]}]}],stat:"threeBet",position:"BB"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
});

test("Ronda 3 · «escalera perdida» es perder con escalera, como «AA perdidos»; el proyecto «perdido» es ambiguo", () => {
  for (const [frase,esperado] of [
    ["escalera perdida",{details:["straight:last"],outcome:"lost"}],
    ["color perdido",{details:["flush:last"],outcome:"lost"}],
    ["sequência perdida",{details:["straight:last"],outcome:"lost"}],
    ["AA perdidos",{startingHand:"AA",outcome:"lost"}],
    ["proyecto de escalera fallado",{details:["missedStraight"]}],
    ["no ligué la escalera",{details:["missedStraight"]}],
    ["não liguei o flush",{details:["missedFlush"]}],
    ["didn't hit my flush",{details:["missedFlush"]}],
    ["missed straight draw",{details:["missedStraight"]}],
    ["flush draws I lost",{details:["flushDraw:any"],outcome:"lost"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  for (const frase of ["proyecto perdido","proyecto de color perdido","flush draw perdido","lost flush draws","gutshot perdido"]) {
    const r = leer(frase);
    assert.equal(r.filtro, null, frase);
    assert.equal(r.bloqueo, "ambigua", frase);
  }
});

test("Ronda 4 · el sujeto rival manda sobre su verbo y los verbos unidos a él, aunque no haya «me» ni «em mim»", () => {
  // Con un filtro «frente a» y una jugada del jugador en la frase, se busca eso; la posición del rival queda fuera.
  for (const [frase,esperado,fuera] of [
    ["abri no CO e o botão deu 3bet",{all:[{stat:"fold_a_3bet",sample:"opportunities"},{stat:"rfi"}],position:"CO"},"o botão"],
    ["abrí del CO y el botón metió 3bet",{all:[{stat:"fold_a_3bet",sample:"opportunities"},{stat:"rfi"}],position:"CO"},"el botón"],
    ["opened the CO and the button 3bet",{all:[{stat:"fold_a_3bet",sample:"opportunities"},{stat:"rfi"}],position:"CO"},"the button"],
    ["abrí el botón y la BB hizo 3bet y pagué",{all:[{stat:"call_a_3bet"},{stat:"rfi"}],position:"BTN"},"la BB"],
    ["I opened and the button squeezed",{details:["facingSqueeze"],stat:"rfi"},"the button"],
  ]) {
    const r = leer(frase);
    assert.deepEqual(r.filtro, esperado, frase);
    assert.ok(r.noEntendido.join(" ").includes(fuera), frase);
  }
  for (const [frase,esperado] of [
    ["ele pagou meu 3bet e deu donk no flop",{details:["facingDonk:flop","called:preflop"],stat:"threeBet"}],
    ["he called my 3bet and donked the flop",{details:["facingDonk:flop","called:preflop"],stat:"threeBet"}],
    ["el rival pagó mi 3bet y donkeó el flop",{details:["facingDonk:flop","called:preflop"],stat:"threeBet"}],
    ["abri e o cara deu shove",{details:["facingShove:any"],stat:"rfi"}],
    ["I opened and villain shoved",{details:["facingShove:any"],stat:"rfi"}],
    ["apostei no flop e o cara deu raise",{details:["facingRaise:flop"],streetActions:{flop:"b"}}],
    ["I bet the flop and villain raised",{details:["facingRaise:flop"],streetActions:{flop:"b"}}],
    ["dei 3bet e o cara deu 4bet",{all:[{stat:"fold_a_4bet",sample:"opportunities"},{stat:"threeBet"}]}],
    ["el rival hizo 3bet y pagué",{stat:"call_a_3bet"}],
    ["villain 3bet and I folded",{stat:"fold_a_3bet"}],
    ["hands where the villain check-raised the river and I called",{details:["callXR:river"]}],
    ["he called my 3bet and folded the flop",{outcome:"won",exclude:[{stat:"showdown"},{details:["headsUp:turn"]},{details:["multiway:turn"]}],all:[{any:[{streetActions:{flop:"b"}},{streetActions:{flop:"r"}}]}],details:["called:preflop"],stat:"threeBet"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // Sin filtro «frente a», sin jugada propia, con la mano o el tamaño del rival, o después del flop: no se busca.
  for (const frase of ["o vilão deu 3bet","a BB deu 3bet","o SB deu shove","o botão deu raise","the button 3bet",
    "villain called my 3bet and bet the flop","o cara pagou meu 3bet e apostou no flop","el rival pagó mi 3bet y apostó el flop",
    "villain 3bet with AK and I called","o cara deu 3bet com AK e eu paguei","he 3bet to 12bb and I called",
    "aumentei no flop e o cara deu 3bet","I raised the flop and he 3bet","I opened and the button raised","villain had AK"]) {
    const r = leer(frase);
    assert.equal(r.filtro, null, frase);
    assert.equal(r.bloqueo, "rival", frase);
  }
  // Lo que ya se leía con su sujeto o en primera persona sigue igual.
  assert.deepEqual(filtro("se tiró"), {outcome:"won",exclude:[{stat:"showdown"}]});
  assert.doesNotMatch(JSON.stringify(filtro("al del botón le hice 3bet")), /"position"/);
  assert.deepEqual(leer("floated flop bet turn").filtro, {streetActions:{turn:"b"}});
});

test("Ronda 5 · la respuesta del jugador a una jugada del rival va en la calle de esa jugada", () => {
  const calles = ["flop","turn","river"];
  for (const c of calles) {
    for (const [frase,esperado] of [
      [`el villano me metió all in en el ${c} y pagué`,{wager:`callShove:${c}`}],
      [`he shoved the ${c} and I folded`,{details:[`foldShove:${c}`]}],
      [`o cara deu shove no ${c} e eu aumentei`,{details:[`raiseShove:${c}`]}],
      [`el rival me hizo donk en el ${c} y pagué`,{details:[`facingDonk:${c}`],streetActions:{[c]:"c"}}],
      [`he donked the ${c} and I raised`,{details:[`facingDonk:${c}`],streetActions:{[c]:"r"}}],
      [`ele deu donk no ${c} e eu foldei`,{details:[`facingDonk:${c}`],streetActions:{[c]:"f"}}],
      [`el rival me hizo check-raise en el ${c} y resubí`,{details:[`raiseXR:${c}`]}],
      [`ele me deu check-raise no ${c} e eu aumentei`,{details:[`raiseXR:${c}`]}],
      [`he raised my cbet on the ${c} and I called`,{details:[`facingRaise:${c}`],stat:`cbet_${c}`,streetActions:{[c]:"c"}}],
      [`el rival me subió la cbet en el ${c} y foldeé`,{details:[`facingRaise:${c}`],stat:`cbet_${c}`,streetActions:{[c]:"f"}}],
    ]) assert.deepEqual(filtro(frase), esperado, frase);
  }
  for (const [frase,esperado] of [
    // Sin calle en la jugada del rival, el shove pagado o foldeado vale en cualquier calle.
    ["me metió all in y pagué",{wager:"callShove:any"}],
    ["he shoved and I folded",{details:["foldShove:any"]}],
    ["he shoved the turn then I called",{wager:"callShove:turn"}],
    ["villain jammed the river and I snap called",{wager:"callShove:river"}],
    ["el rival me metió shove en el turn y le pagué",{wager:"callShove:turn"}],
    // La respuesta se suma a lo que el jugador ya hizo en esa calle.
    ["aposté el turn y me resubieron y pagué",{details:["facingRaise:turn"],streetActions:{turn:"bc"}}],
    ["I bet the turn, he raised and I folded",{details:["facingRaise:turn"],streetActions:{turn:"bf"}}],
    ["el rival me hizo donk en el flop y pagué y en el turn foldeé",{details:["facingDonk:flop"],streetActions:{turn:"f",flop:"c"}}],
    // «donk bet» en portugués e inglés: el donk es del rival y el 3bet se pagó antes del flop.
    ["ele pagou meu 3bet e deu donk bet no flop",{details:["facingDonk:flop","called:preflop"],stat:"threeBet"}],
    ["me pagó el 3bet y me donkeó el flop",{details:["facingDonk:flop","called:preflop"],stat:"threeBet"}],
    ["pagou meu 3bet e donkou no flop",{details:["facingDonk:flop","called:preflop"],stat:"threeBet"}],
    ["he called my 3bet and donk bet the flop",{details:["facingDonk:flop","called:preflop"],stat:"threeBet"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // Desde la ronda 6, el probe y el overbet del rival tienen filtro «frente a» y la respuesta va en su calle.
  for (const [frase,esperado] of [
    ["el rival me hizo probe en el turn y pagué",{details:["facingProbe:turn"],streetActions:{turn:"c"}}],
    ["he overbet the river and I called",{details:["facingOverbet:river"],streetActions:{river:"c"}}],
    ["ele deu probe no turn e eu paguei",{details:["facingProbe:turn"],streetActions:{turn:"c"}}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
});

test("Ronda 6 · «resubir» sin calle: 3bet o 4bet antes del flop, o la subida después del flop en su calle", () => {
  const postflop = a => ["flop","turn","river"].map(c=>({details:[`facingRaise:${c}`],streetActions:{[c]:a}}));
  for (const [frase,esperado] of [
    ["me resubieron y pagué",{any:[{stat:"call_a_3bet"},{details:["callFourBet"]},...postflop("c")]}],
    ["got re-raised and folded",{any:[{stat:"fold_a_3bet"},{stat:"fold_a_4bet"},...postflop("f")]}],
    ["tomei reraise e paguei",{any:[{stat:"call_a_3bet"},{details:["callFourBet"]},...postflop("c")]}],
    ["me resubieron y resubí",{any:[{stat:"cuatrobet"},{details:["fiveBet"]},...postflop("r")]}],
    // Con «preflop», solo antes del flop; con calle, solo esa calle.
    ["me resubieron preflop y pagué",{any:[{stat:"call_a_3bet"},{details:["callFourBet"]}]}],
    ["got re-raised preflop and folded",{any:[{stat:"fold_a_3bet"},{stat:"fold_a_4bet"}]}],
    ["me resubieron en el flop y pagué",{details:["facingRaise:flop"],streetActions:{flop:"c"}}],
    ["me resubieron y pagué el turn",{details:["facingRaise:turn"],streetActions:{turn:"c"}}],
    // Lo propio que vino antes dice cuál fue la resubida.
    ["abrí y me resubieron y pagué",{all:[{stat:"call_a_3bet"},{stat:"rfi"}]}],
    ["I opened and got re-raised and folded",{all:[{stat:"fold_a_3bet"},{stat:"rfi"}]}],
    ["dei 3bet e levei reraise e foldei",{all:[{stat:"fold_a_4bet"},{stat:"threeBet"}]}],
    ["me resubieron",{any:[{stat:"fold_a_3bet",sample:"opportunities"},{stat:"fold_a_4bet",sample:"opportunities"},{details:["facingRaise:any"]}]}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
});

test("Ronda 6 · huecos de cobertura con filtro exacto", () => {
  const pares = ["22","33","44","55","66","77","88","99","TT","JJ","QQ","KK","AA"].map(h=>({startingHand:h}));
  const sinSet = [{details:["set:flop"]},{details:["set:turn"]},{details:["set:river"]}];
  const sinShowdown = {outcome:"won",exclude:[{stat:"showdown"}]};
  const foldCbet = {all:[{any:[{stat:"fold_a_cbet_flop"},{stat:"fold_a_cbet_turn"}]}]};
  for (const [frase,esperado] of [
    // La reacción del rival a la jugada propia.
    ["aposté el flop y se fue",{...sinShowdown,exclude:[{stat:"showdown"},{details:["headsUp:turn"]},{details:["multiway:turn"]}],streetActions:{flop:"b"}}],
    ["aposté el turn y todos foldearon",{...sinShowdown,exclude:[{stat:"showdown"},{details:["headsUp:river"]},{details:["multiway:river"]}],streetActions:{turn:"b"}}],
    ["aposté el flop y nadie pagó",{...sinShowdown,exclude:[{stat:"showdown"},{details:["headsUp:turn"]},{details:["multiway:turn"]}],streetActions:{flop:"b"}}],
    ["I bet the flop and everyone folded",{...sinShowdown,exclude:[{stat:"showdown"},{details:["headsUp:turn"]},{details:["multiway:turn"]}],streetActions:{flop:"b"}}],
    ["apostei no flop e todos largaram",{...sinShowdown,exclude:[{stat:"showdown"},{details:["headsUp:turn"]},{details:["multiway:turn"]}],streetActions:{flop:"b"}}],
    ["aposté el flop y él pagó",{details:["called:flop"],streetActions:{flop:"b"}}],
    ["apostei no river e ele pagou",{details:["called:river"],streetActions:{river:"b"}}],
    ["aposté el flop y los dos pagaron",{details:["players:3","called:flop"],streetActions:{flop:"b"}}],
    ["apostei no flop e os dois pagaram",{details:["players:3","called:flop"],streetActions:{flop:"b"}}],
    // Los jugadores se cuentan en el flop: en el turn solo se sabe que el bote es multiway.
    ["I bet the turn and both called",{details:["multiway:turn","called:turn"],streetActions:{turn:"b"}}],
    ["farol en el river que pagaron",{details:["riverBluff","called:river"]}],
    ["failed bluff on the river",{details:["riverBluff","called:river"]}],
    ["blefe que falhou no turn",{details:["called:turn"],streetActions:{turn:"b"}}],
    // El resultado de la mano propia.
    ["AK que perdió",{any:[{startingHand:"AKs"},{startingHand:"AKo"}],outcome:"lost"}],
    ["AK que perdeu",{any:[{startingHand:"AKs"},{startingHand:"AKo"}],outcome:"lost"}],
    ["potes 3bet como o que pagou",{threeBetPot:true,stat:"call_a_3bet"}],
    // Fold a la c-bet.
    ["fold vs cbet",foldCbet],["fold a la cbet",foldCbet],["folded to cbet",foldCbet],["fold pra cbet",foldCbet],
    ["larguei pra cbet",foldCbet],["no pagué la cbet",foldCbet],["didn't call the cbet",foldCbet],
    ["no pagué la cbet del turn",{stat:"fold_a_cbet_turn"}],
    ["en el turn foldeé a la cbet",{stat:"fold_a_cbet_turn"}],
    // Negaciones de jugada propia.
    ["no abrí y pagué un raise",{details:["callRaise"]}],
    ["didn't open, called a raise",{details:["callRaise"]}],
    ["no abrí y pagué un raise desde el botón",{stat:"cold_call",position:"BTN"}],
    ["no defendí la ciega",{all:[{any:[{stat:"fold_bb_vs_robo"},{stat:"fold_sb_vs_robo"}]}]}],
    ["didn't defend my blind",{all:[{any:[{stat:"fold_bb_vs_robo"},{stat:"fold_sb_vs_robo"}]}]}],
    ["no defendí BB",{stat:"fold_bb_vs_robo"}],
    ["won no showdown",sinShowdown],["gané sin llegar a mostrar",sinShowdown],
    ["no aposté el flop",{streetActions:{flop:"x"}}],
    // Iso con tamaño, stack corto con número y parejas sin set.
    ["subí a 4bb sobre un limp",{details:["raiseTo:400"],stat:"iso_raise"}],
    ["iso a 5bb over a limper",{details:["raiseTo:500"],stat:"iso_raise"}],
    ["isolei a 4bb em cima do limp",{details:["raiseTo:400"],stat:"iso_raise"}],
    ["stack corto 15bb",{stackBb:[12,18]}],["short stack 12bb",{stackBb:[10,14]}],["stack curto de 18bb",{stackBb:[15,21]}],
    ["pares que no hicieron set",{exclude:sinSet,any:pares}],
    ["pairs that missed the set",{exclude:sinSet,any:pares}],
    ["pares que não fizeram set",{exclude:sinSet,any:pares}],
    // Probe y overbet del rival, con la respuesta en su calle.
    ["el rival me hizo overbet en el river y pagué",{details:["facingOverbet:river"],streetActions:{river:"c"}}],
    ["he probed the turn and I folded",{details:["facingProbe:turn"],streetActions:{turn:"f"}}],
    ["ele deu overbet no flop e eu foldei",{details:["facingOverbet:flop"],streetActions:{flop:"f"}}],
    ["he probed and I called",{any:[{details:["facingProbe:turn"],streetActions:{turn:"c"}},{details:["facingProbe:river"],streetActions:{river:"c"}}]}],
    ["heads up en el flop fuera de posición",{details:["headsUp:flop","oop"]}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // Lo que cambiaría quién actúa o el sentido sigue sin buscarse.
  for (const frase of ["the villain called and I bet the turn","ninguém pagou meu shove","everyone folded on the turn",
    "manos que ganó la ciega grande","no pagué la cbet, resubí","no abrí y pagué un 3bet","me hizo probe en el flop y pagué",
    "aposté el flop y se fue all in"])
    assert.equal(filtro(frase), null, frase);
  // En portugués, «no showdown» es «en el showdown».
  assert.deepEqual(filtro("maos que ganhei no showdown"), {stat:"wsd"});
});

test("Ronda 7 · «todos foldearon» es en la calle de la jugada propia y «me subieron» tras una apuesta, en su calle", () => {
  const sinShowdown = {outcome:"won",exclude:[{stat:"showdown"}]};
  const preflop = {...sinShowdown,all:[{streetActions:{preflop:"r"}}],details:["noFlop"]};
  const enFlop = {outcome:"won",exclude:[{stat:"showdown"},{details:["headsUp:turn"]},{details:["multiway:turn"]}]};
  for (const [frase,esperado] of [
    // Tras una jugada preflop, se ganó antes del flop.
    ["abrí y todos foldearon",{...preflop,stat:"rfi"}],
    ["abri e ninguém pagou",{...preflop,stat:"rfi"}],
    ["opened and everyone folded",{...preflop,stat:"rfi"}],
    ["hice 3bet y se fue",{...preflop,stat:"threeBet"}],
    ["robé y nadie pagó",{...preflop,stat:"robo"}],
    ["iso y todos foldearon",{...preflop,stat:"iso_raise"}],
    ["subí a 3x y todos foldearon",{...preflop,details:["noFlop","raiseTo:300"]}],
    ["raised from the hijack and everybody folded",{...preflop,position:"MP2"}],
    ["aumentei do botão e todos largaram",{...preflop,position:"BTN"}],
    // Tras una apuesta en una calle, se ganó en esa calle: la mano no siguió.
    ["aposté el flop y todos foldearon",{...enFlop,streetActions:{flop:"b"}}],
    ["abrí, me pagaron, aposté el flop y se fue",{...enFlop,details:["called:preflop"],stat:"rfi",streetActions:{flop:"b"}}],
    // Sin calle, la jugada y el final van en la misma calle de cada alternativa.
    ["shove y nadie pagó",{...sinShowdown,any:[{wager:"shove:preflop",details:["noFlop"]},
      {wager:"shove:flop",exclude:[{details:["headsUp:turn"]},{details:["multiway:turn"]}]},
      {wager:"shove:turn",exclude:[{details:["headsUp:river"]},{details:["multiway:river"]}]},{wager:"shove:river"}]}],
    // Tras un call o un check, el rival no se retira en esa calle: no se fija la calle.
    ["pagué el flop y se fue",{...sinShowdown,streetActions:{flop:"c"}}],
    ["pagué el 3bet y se fue",{...sinShowdown,stat:"call_a_3bet"}],
    // Lo pagado tras la apertura es la apertura, aunque después se nombre el flop.
    ["abrí y me pagaron y aposté el flop",{details:["called:preflop"],stat:"rfi",streetActions:{flop:"b"}}],
    // «me subieron» tras una apuesta propia postflop: la subida en la calle de esa apuesta.
    ["apuestas de 1/3 de bote en el flop que me subieron",{details:["facingRaise:flop","bet:flop:1/3"]}],
    ["c-bet al turn y me resubieron",{details:["facingRaise:turn"],stat:"cbet_turn"}],
    ["apostei meio pote no flop e tomei raise",{wager:"bet:flop:50%",details:["facingRaise:flop"]}],
    ["cbeteé el flop y me hicieron raise",{details:["facingRaise:flop"],stat:"cbet_flop"}],
    ["hice cbet y me subieron",{any:[{stat:"cbet_flop",details:["facingRaise:flop"]},{stat:"cbet_turn",details:["facingRaise:turn"]},{stat:"cbet_river",details:["facingRaise:river"]}]}],
    ["I bet and got raised",{any:[{streetActions:{flop:"b"},details:["facingRaise:flop"]},{streetActions:{turn:"b"},details:["facingRaise:turn"]},{streetActions:{river:"b"},details:["facingRaise:river"]}]}],
    ["robé y me resubieron",{all:[{stat:"fold_a_3bet",sample:"opportunities"},{stat:"robo"}]}],
    // El tamaño y la calle juntos.
    ["1/3 de bote en el flop",{details:["bet:flop:1/3"]}],
    ["half pot on the turn",{wager:"bet:turn:50%"}],
    ["meio pote no flop",{wager:"bet:flop:50%"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  for (const frase of ["abrí y todos foldearon menos la BB","me hicieron raise y pagué","tomei raise e paguei","robé al botón"])
    assert.equal(filtro(frase), null, frase);
});

test("0.3.5 · el asiento del rival que hizo el 3bet o el squeeze, el limper y el squeeze desde las ciegas", () => {
  const ciegas = {all:[{any:[{position:"SB"},{position:"BB"}]}]};
  for (const [frase,esperado] of [
    ["Abrí desde el HJ y pagué el 3bet del CO",{details:["vs3bet:co"],all:[{stat:"call_a_3bet"},{stat:"rfi"}],position:"MP2"}],
    ["el 3bet del BTN",{details:["vs3bet:btn"],stat:"fold_a_3bet",sample:"opportunities"}],
    ["me hicieron 3bet desde la BB",{details:["vs3bet:bb"],stat:"fold_a_3bet",sample:"opportunities"}],
    ["el squeeze del SB",{details:["facingSqueeze","vs3bet:sb"]}],
    ["Abrí desde el HJ y me hicieron squeeze del CO y foldeé",{details:["foldSqueeze","vs3bet:co"],stat:"rfi",position:"MP2"}],
    ["I opened from the CO and called the 3bet from the BTN",{details:["vs3bet:btn"],all:[{stat:"call_a_3bet"},{stat:"rfi"}],position:"CO"}],
    ["dei fold pro 3bet do botão",{details:["vs3bet:btn"],stat:"fold_a_3bet"}],
    // El rival como sujeto: «el botón me metió 3bet», «the button 3bet me», «o botão me deu 3bet».
    ["el botón me metió 3bet y pagué",{details:["vs3bet:btn"],stat:"call_a_3bet"}],
    ["the button 3bet me and I called",{details:["vs3bet:btn"],stat:"call_a_3bet"}],
    ["o botão me deu 3bet e eu paguei",{details:["vs3bet:btn"],stat:"call_a_3bet"}],
    ["got squeezed by the CO and folded",{details:["foldSqueeze","vs3bet:co"]}],
    ["I isolated the UTG limper",{details:["limper:utg"],stat:"iso_raise"}],
    ["isolated the MP1 limper from the HJ",{details:["limper:mp1"],stat:"iso_raise",position:"MP2"}],
    // El limper del MP1 no es el asiento del jugador.
    ["Aislé al limper del MP1 desde el HJ",{details:["limper:mp1"],stat:"iso_raise",position:"MP2"}],
    ["iso al limper del MP1",{details:["limper:mp1"],stat:"iso_raise"}],
    // El squeeze contra un open: quien abrió y, si se dice, el asiento del jugador.
    ["Hice squeeze desde la SB vs open BTN",{position:"SB",details:["open:btn"],stat:"squeeze"}],
    ["squeeze vs open BTN",{details:["open:btn"],stat:"squeeze"}],
    ["squeeze from the SB vs a BTN open",{position:"SB",details:["open:btn"],stat:"squeeze"}],
    ["squeeze desde las ciegas vs un open",{...ciegas,stat:"squeeze"}],
    ["fiz squeeze nas blinds contra um open",{...ciegas,stat:"squeeze"}],
    // «desde» con un call, un fold o el propio 3bet es el asiento del jugador.
    ["Hice cold call al 3bet desde el HJ",{details:["cold3"],position:"MP2"}],
    ["pagué el 3bet desde la BB",{stat:"call_a_3bet",position:"BB"}],
    ["hice 3bet desde el BTN",{stat:"threeBet",position:"BTN"}],
    ["my 3bet from the button",{stat:"threeBet",position:"BTN"}],
  ]) assert.deepEqual(filtro(frase), esperado, frase);
  // El rival del 3bet no puede estar en el asiento del jugador.
  assert.equal(filtro("abrí desde el BTN y me hicieron 3bet del BTN"), null);
  // Un solo rival hace el 3bet: dos asientos no son una mano posible.
  assert.equal(filtro("el botón me metió 3bet desde la BB"), null);
  // Con el rival como sujeto, «desde / from / das <asiento o ciegas>» es su asiento, nunca el del jugador.
  const ciegasRival = {any:[{details:["vs3bet:sb"]},{details:["vs3bet:bb"]}]};
  for (const frase of ["I opened and he 3bet me from the blinds","abrí y me hicieron 3bet desde las ciegas","abri e ele me deu 3bet das blinds"])
    assert.deepEqual(filtro(frase), {all:[ciegasRival,{stat:"fold_a_3bet",sample:"opportunities"},{stat:"rfi"}]}, frase);
  assert.deepEqual(filtro("abrí desde el CO y me hicieron 3bet desde las ciegas"),
    {all:[ciegasRival,{stat:"fold_a_3bet",sample:"opportunities"},{stat:"rfi"}],position:"CO"});
  assert.deepEqual(filtro("I opened and he 3bet me from the BB"), {details:["vs3bet:bb"],all:[{stat:"fold_a_3bet",sample:"opportunities"},{stat:"rfi"}]});
  assert.deepEqual(filtro("me hicieron squeeze desde las ciegas y foldeé"), {all:[ciegasRival],details:["foldSqueeze"]});
  // Con el jugador como sujeto, las ciegas son su posición.
  for (const frase of ["I 3bet from the blinds","le hice 3bet desde las ciegas","dei 3bet das blinds"])
    assert.deepEqual(filtro(frase), {all:[{any:[{position:"SB"},{position:"BB"}]}],stat:"threeBet"}, frase);
  // El 4bet o el shove del rival no tienen filtro de asiento: el asiento queda en «No entendí» y nunca es del jugador.
  for (const [frase,fuera] of [["got 4bet from the blinds","from the blinds"],["me hicieron 4bet desde la BB","desde la BB"],
    ["got shoved on from the SB","from the SB"],["levei shove da BB","da BB"],["abrí desde el CO y me shovearon desde la SB","desde la SB"]]) {
    const r = leer(frase);
    assert.ok(r.filtro && !r.completo, frase);
    assert.doesNotMatch(JSON.stringify(r.filtro), /"position":"(?:SB|BB)"/, frase);
    assert.ok(r.noEntendido.join(" ").includes(fuera), frase);
  }
  for (const frase of ["got reraised from the blinds","me resubieron desde las ciegas"]) assert.equal(filtro(frase), null, frase);
});
