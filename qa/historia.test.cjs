const {test}=require("node:test");
const assert=require("node:assert/strict");
const fs=require("node:fs");
const path=require("node:path");
const vm=require("node:vm");
const {manos:[tournament,cash]}=require("./fixtures/replayer-montos.json");
const ctx=vm.createContext({
  Blob,File,byId:()=>({addEventListener(){}}),tr:(x,...args)=>x.replace(/\{(\d+)\}/g,(_,n)=>args[n]),numberFormatter:opts=>new Intl.NumberFormat("es-PE",opts),
  streets:{preflop:{label:"Preflop",cards:0},flop:{label:"Flop",cards:3},turn:{label:"Turn",cards:4},river:{label:"River",cards:5}}
});
vm.runInContext(fs.readFileSync(path.resolve(__dirname,"../ui/historia.js"),"utf8"),ctx);
const plain=value=>JSON.parse(JSON.stringify(value));

test("las opciones son decisiones del jugador, sin ciegas, reparto ni cobro",()=>{
  assert.deepEqual(plain(ctx.spotChoices(tournament)),[9,12,15]);
  assert.equal(ctx.spotAt(tournament,5),null);
  assert.equal(ctx.spotAt(tournament,6),null);
  assert.equal(ctx.spotAt(tournament,18),null);
  assert.deepEqual(plain(ctx.spotChoices(cash)),[2,7]);
});

test("el call descuenta la ciega propia y el stack ya descuenta el ante",()=>{
  const s=ctx.spotAt(tournament,9);
  assert.deepEqual([s.call,s.stack,s.pot,s.position],[2500,46000,8500,"BB"]);
  assert.equal(ctx.spotAmount(s,s.call),"1.25 bb");
  assert.deepEqual(plain(s.other),{position:"CO",stack:120650});
  assert.deepEqual(plain(s.board),[]);
  const flop=ctx.spotAt(tournament,12);
  assert.equal(flop.history.find(m=>m.player==="BB" && m.move==="Raise").amount,14000);
  assert.equal(flop.call,0);
  assert.equal(flop.board.length,3);
});

test("ni la respuesta ni el river posterior ni los datos privados cambian lo que se comparte",()=>{
  const s=ctx.spotAt(tournament,15);
  assert.deepEqual([s.stack,s.pot,s.board.length],[25000,48000,4]);
  for(const text of [tournament.id,...tournament.seats.map(p=>p.name),"Cobra","all-in"])
    assert.equal(JSON.stringify(s).includes(text),false,text);
  const edited=structuredClone(tournament);
  edited.steps[15].action="Pasa";
  edited.steps[15].amount=0;
  edited.steps.length=16;
  edited.steps[15].pot=0;
  edited.id="privado";
  edited.notes="nota privada";
  assert.deepEqual(ctx.spotAt(edited,15),s);
});

test("el call se limita a las fichas restantes, sin inventar ciegas ni posiciones",()=>{
  const hand=structuredClone(tournament);
  hand.bbAssumed=true;
  hand.positions=["Jugador secreto","CO","BTN","SB"];
  hand.table[8].stacks[0]=900;
  const s=ctx.spotAt(hand,9);
  assert.equal(ctx.spotAmount(s,s.call),"900 fichas");
  assert.equal(s.position,"P1");
  assert.equal(JSON.stringify(s).includes("secreto"),false);
  hand.heroCards[0]="texto privado";
  assert.equal(ctx.spotAt(hand,9),null);
});

test("el selector recibe un solo archivo sin texto ni datos de la mano",async()=>{
  const file=new File(["ejemplo"],"aiSuited.png",{type:"image/png"});
  assert.equal(ctx.shareableSpot({},file),false);
  assert.equal(ctx.shareableSpot({share(){},canShare(){throw new Error();}},file),false);
  assert.equal(ctx.shareableSpot({share(){},canShare:()=>false},file),false);
  let payload;
  const nav={share:data=>{payload=data;},canShare:data=>data.files[0]===file};
  assert.equal(ctx.shareableSpot(nav,file),true);
  await ctx.shareSpot(nav,file);
  assert.deepEqual(Object.keys(payload),["files"]);
  assert.equal(payload.files.length,1);
  assert.equal(payload.files[0],file);
});

test("nivel real y aportes de la mesa, con bote inicial en cada calle y cinco acciones preflop",()=>{
  const s=ctx.spotAt(tournament,15);
  assert.equal(ctx.spotStakes(s),"Nivel 18    ·    Ciegas 1,000 / 2,000    ·    Ante 250");
  assert.equal(s.players.filter(p=>p.button)[0].position,"BTN");
  assert.equal(s.max,6);
  assert.equal(s.players.length,4);
  assert.equal(s.history.filter(m=>m.group==="posts").length,6);
  assert.deepEqual(plain(s.opening),{preflop:4000,flop:30000,turn:48000});
  assert.deepEqual(plain(s.history.filter(m=>m.group==="preflop").map(m=>m.move)),["Raise","Fold","Fold","Raise","Call"]);
  s.unit="native";
  assert.equal(ctx.spotAmount(s,48000),"48,000 fichas");
  const forced=ctx.spotSections(s)[1].items;
  assert.deepEqual(plain(forced.map(i=>i.text)),["4 × 250","1,000","2,000"]);
  assert.equal(ctx.spotStakes(ctx.spotAt(cash,7)),"Ciegas 0.50 / 1.00 USD");
});

test("todos los formatos conservan el orden de todas las jugadas al paginar",()=>{
  for(const f of vm.runInContext("spotFormats",ctx)) {
    const s=ctx.spotAt(tournament,15);
    for(let n=0;n<35;n++) s.history.push({group:"turn",player:"CO",move:"Raise",amount:(n+1)*2000});
    const {pages,sectionGap,rowHeight,capacity}=ctx.spotPages(s,f,(text,size)=>text.length*size*.58);
    assert.ok(pages.length>1);
    for(const p of pages) {
      assert.ok(p.length);
      assert.ok(p.reduce((h,g)=>h+sectionGap+g.rows.length*rowHeight,0)<=capacity);
    }
    const all=pages.flat().flatMap(group=>group.rows.flat()).map(m=>m.player+" "+m.text);
    assert.deepEqual(plain(all),plain(ctx.spotSections(s).flatMap(g=>g.items).map(m=>m.player+" "+m.text)));
    assert.equal(all.at(-1),"BB ?");
    assert.ok(!all.join(" ").includes("…"));
  }
});

test("mano completa incorpora el reparto y el all-in, solo con la selección explícita",()=>{
  const q=ctx.spotAt(tournament,15),full=ctx.spotAt(tournament,"full");
  assert.equal(q.board.length,4);
  assert.equal(full.board.length,5);
  assert.equal(q.history.some(m=>m.group==="paid"),false);
  assert.equal(full.history.at(-1).amount,98000);
  assert.equal(full.pot,98000);
  assert.equal(full.stack,98000);
  assert.equal(full.history.at(-1).group,"paid");
  assert.ok(full.history.some(m=>m.allIn));
  assert.ok(ctx.spotAt(cash,"full").history.some(m=>m.move==="Refund"));
  for(const text of [tournament.id,...tournament.seats.map(p=>p.name)]) assert.ok(!JSON.stringify(full).includes(text));
});

test("señala el ante individual cuando no es uniforme y no inventa un nivel",()=>{
  const hand=structuredClone(tournament);
  hand.level=null;
  hand.ante=null;
  hand.sb=null;
  hand.steps[0].amount=100;
  hand.steps[0].action+=" (all-in)";
  const s=ctx.spotAt(hand,9);
  assert.equal(s.ante,null);
  assert.equal(s.sb,1000);
  assert.equal(ctx.spotSections(s)[1].items.length,6);
  assert.equal(ctx.spotStakes(s),"Ciegas 1,000 / 2,000");
  hand.steps[1].action="etiqueta desconocida";
  assert.equal(ctx.spotAt(hand,9),null);
});

test("comparte la serie completa en orden y conserva el tamaño de cada archivo",async()=>{
  const files=[new File(["a"],"001.png"),new File(["bc"],"002.png")];
  let received;
  const nav={canShare:({files})=>files.length===2,share:({files})=>{received=files;}};
  assert.ok(ctx.shareableSpot(nav,files));
  await ctx.shareSpot(nav,files);
  assert.deepEqual(received,files);
  assert.deepEqual([...await ctx.spotSeries(files)],[1,0,0,0,97,2,0,0,0,98,99]);
});

test("la mesa deja el asiento propio abajo y conserva orden, aportes y folds",()=>{
  const s=ctx.spotAt(tournament,9);
  const seats=ctx.spotSeats(s);
  assert.deepEqual(plain(seats.map(p=>p.position)),["BB","CO","BTN","SB"]);
  assert.deepEqual(plain(seats.map(p=>p.bet)),[2000,4500,0,1000]);
  assert.deepEqual(plain(seats.map(p=>p.folded)),[false,false,true,true]);
  assert.equal(seats[0].x,.5);
  assert.ok(seats[0].y>seats[1].y);
  assert.equal(seats.find(p=>p.button).position,"BTN");
  assert.deepEqual(plain(ctx.spotSeats({...s,position:"CO"}).map(p=>p.position)),["CO","BTN","SB","BB"]);
  const plainSeats=JSON.stringify(seats);
  for(const name of tournament.seats.map(p=>p.name)) assert.ok(!plainSeats.includes(name));
});

test("ambos diseños mantienen la secuencia paginada y ocultan el desenlace",()=>{
  const s=ctx.spotAt(tournament,15);
  for(const format of vm.runInContext("spotFormats",ctx)) {
    const pages=design=>ctx.spotPages({...s,design},format,(value,n)=>value.length*n*.6);
    assert.deepEqual(pages("table"),pages("classic"));
  }
  assert.deepEqual(plain(ctx.spotSeats(s).map(p=>p.bet)),[0,0,0,0]);
  assert.equal(ctx.spotSeats(s)[0].now,25000);
});

test("cada posición tiene un lugar distinto y visible desde heads-up hasta 32 jugadores",()=>{
  for(let n=2;n<=32;n++) {
    const players=Array.from({length:n},(_,i)=>({position:"P"+i}));
    const result=ctx.spotSeats({players,position:"P1"});
    assert.equal(result.length,n);
    assert.equal(result[0].position,"P1");
    assert.equal(new Set(result.map(p=>p.x+" "+p.y)).size,n);
    assert.ok(result.every(p=>p.x>0 && p.x<1 && p.y>0 && p.y<1));
  }
});

test("los avisos de guardar y copiar vienen de Rust tal cual, con traducción y sin pedir «.png»",()=>{
  const rust=fs.readFileSync(path.resolve(__dirname,"../escritorio/src/historia.rs"),"utf8");
  const reasons=["EXISTS","CLIPBOARD_BUSY","NO_CLIPBOARD"].map(name=>rust.match(new RegExp("const "+name+": &str =\\s*\"([^\"]+)\";"))[1]);
  assert.deepEqual(reasons,plain(vm.runInContext("spotReasons",ctx)));
  const [exists,busy,mac]=reasons;
  assert.equal(ctx.spotError("save",exists,1),exists);
  assert.equal(ctx.spotError("copy",busy,1),busy);
  assert.equal(ctx.spotError("copy",mac,1),mac);
  assert.match(mac,/macOS.*Guardar PNG/);
  assert.equal(ctx.spotError("copy","Formato de imagen inválido.",1),"No se pudo copiar la imagen. Prueba con Guardar PNG.");
  assert.equal(ctx.spotError("share",new Error("x"),1),"No se pudo compartir. Prueba con Guardar PNG.");
  assert.match(ctx.spotError("save","Formato de imagen inválido.",1),/carpeta con permiso de escritura/);
  assert.doesNotMatch(ctx.spotError("save","Formato de imagen inválido.",1),/\.png/);
  assert.equal(ctx.spotError("save","Formato de imagen inválido.",3),"No se pudieron guardar las imágenes.");
  assert.equal(ctx.spotError("save",Object.assign(new Error(),{name:"AbortError"}),1),"");
  assert.equal(ctx.spotError("reveal",Object.assign(new Error(),{name:"AbortError"}),1),"No se pudo mostrar el archivo guardado.");
  const locale=fs.readFileSync(path.resolve(__dirname,"../ui/locale.js"),"utf8");
  for(const reason of [...reasons,ctx.spotError("save",null,1),ctx.spotError("copy",null,1)])
    assert.equal(locale.split("\n").filter(line=>line.startsWith(reason+"|")).length,1,reason);
});
