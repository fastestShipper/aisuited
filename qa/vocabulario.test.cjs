const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs"), path = require("node:path"), vm = require("node:vm");
const root = path.resolve(__dirname, "..");
const catalog = new Set(JSON.parse(fs.readFileSync(path.join(root,"escritorio/src/analisis/catalogo.json"))).map(m=>m.id));
const ctx = vm.createContext({byId:()=>({addEventListener(){}}),window:{addEventListener(){}},filter:{addEventListener(){}}});
for (const file of ["study","consultas"]) vm.runInContext(fs.readFileSync(path.join(root,"ui",file+".js"),"utf8"), ctx);
function query(text) {
  return JSON.parse(JSON.stringify(ctx.consultaLocal(text)));
}
const opp = stat => ({stat,sample:"opportunities"});
const defend = {all:[opp("bbCallBtnSteal"),{stat:"defensa_bb",sample:"cases"}]};
const cases = [
  ["OR BTN en GG", {stat:"rfi",position:"BTN",site:"gg"}],
  ["Mis 3beteos desde la BB", {stat:"threeBet",position:"BB"}],
  ["Fold BB vs cbet flop", {stat:"fold_a_cbet_flop",position:"BB"}],
  ["BB vs c-bet en flop", {position:"BB",...opp("fold_a_cbet_flop")}],
  ["Manos en las que enfrenté un 3bet", opp("fold_a_3bet")],
  ["BB vs BTN y pagué la cbet en flop", {all:[opp("bbCallBtnSteal"),{stat:"call_a_cbet_flop"}]}],
  ["Me tiré ante una cbet en el flop", {stat:"fold_a_cbet_flop"}],
  ["3bet pot, x/c en el flop y x/r en turn", {threeBetPot:true,streetActions:{flop:"xc",turn:"xr"}}],
  ["Hice un check-raise en el flop con 20 a 30 ciegas", {stackBb:[20,30],streetActions:{flop:"xr"}}],
  ["Pagué el river y perdí con ases en Stars", {startingHand:"AA",riverCallLost:true,site:"pokerstars"}],
  ["Bote 3-beteado en GG", {site:"gg",threeBetPot:true}],
  ["Quiero ver mis manos de NLHE en las que di walk en la SB", {...opp("rfi_sb"),exclude:[{stat:"vpip"}],game:"NLHE"}],
  ["Check raise en el flop y segundo barrel", null],

  ["Enséñame mis opens desde el botón en MTT", {format:"tournament",position:"BTN",stat:"rfi"}],
  ["RFI HJ 20-30bb", {stat:"rfi",position:"MP2",stackBb:[20,30]}],
  ["Abrí desde el cutoff con 30 ciegas", {stat:"rfi",position:"CO",stackBb:[30,30]}],
  ["Open raise LJ", {stat:"rfi",position:"MP1"}],
  ["SB sin acción previa",opp("rfi_sb")],
  ["SB da walk 20 a 30 bb", {...opp("rfi_sb"),exclude:[{stat:"vpip"}],stackBb:[20,30]}],
  ["Completé la ciega chica", {...opp("rfi_sb"),exclude:[{stat:"rfi"}],all:[{stat:"vpip"}]}],
  ["Defendí la ciega grande contra el botón con 15 a 25 ciegas", {...defend,stackBb:[15,25]}],
  ["BB vs BTN 30bb", {...opp("bbCallBtnSteal"),stackBb:[30,30]}],
  ["Fold BB vs steal", {stat:"fold_bb_vs_robo"}],
  ["Defensa de SB ante robo", {stat:"sbDefend"}],
  ["3bet BB vs robo", {stat:"tresbet_bb_vs_robo"}],
  ["Foldeé la BB contra el open del BTN", {all:[opp("bbCallBtnSteal"),{stat:"fold_bb_vs_robo"}]}],
  ["3bet SB vs BTN", {all:[opp("fold_sb_vs_robo"),{stat:"threeBet"}]}],
  ["Call BB vs BTN y x/r flop", {stat:"bbCallBtnSteal",streetActions:{flop:"xr"}}],
  ["Quiero ver mis 3-bets desde la ciega grande", {stat:"threeBet",position:"BB"}],
  ["Hice una 3bet con AKo", {stat:"threeBet",startingHand:"AKo"}],
  ["Pagué el 3-bet con damas", {stat:"call_a_3bet",startingHand:"QQ"}],
  ["Fold vs 3b desde CO", {stat:"fold_a_3bet",position:"CO"}],
  ["4bet con ases", {stat:"cuatrobet",startingHand:"AA"}],
  ["Foldeé al 4bet", {stat:"fold_a_4bet"}],
  ["Botes 3beteados donde hice check raise en flop", {threeBetPot:true,streetActions:{flop:"xr"}}],
  ["Mis squeezes", {stat:"squeeze"}],
  ["Cold call en el botón", {stat:"cold_call",position:"BTN"}],
  ["ROL desde la SB", {stat:"iso_raise",position:"SB"}],
  ["BB fold a la c-bet del flop", {position:"BB",stat:"fold_a_cbet_flop"}],
  ["Foldeé a la apuesta de continuación en turn", {stat:"fold_a_cbet_turn"}],
  ["Pagué la cbet en flop y foldeé el turn", {stat:"call_a_cbet_flop",streetActions:{turn:"f"}}],
  ["Subí la cbet del flop", {stat:"raise_a_cbet_flop"}],
  ["Hice c-bet en el flop", {stat:"cbet_flop"}],
  ["Segundo barrel", {stat:"cbet_turn",streetActions:{flop:"b"}}],
  ["Triple barril", {stat:"cbet_river",streetActions:{flop:"b"}}],
  ["Probe bet en turn", {stat:"probe_turn"}],
  ["Donk bet flop", {stat:"donk_flop"}],
  ["XC flop XR turn bet/fold river", {streetActions:{flop:"xc",turn:"xr",river:"bf"}}],
  ["Manos donde calleé river y perdí en Stars", {site:"pokerstars",riverCallLost:true}],
  ["Botes de 30 ciegas o más", {potMinBb:30}],
  ["Torneos PKO de GG 8-max", {format:"tournament",namedPko:true,site:"gg",tableSize:8}],
  ["¿Dónde hice squeeze y cbet flop?", {all:[{stat:"squeeze"},{stat:"cbet_flop"}]}],
];
for (const [q,expected] of cases) test(q,()=>{
  assert.deepEqual(query(q),expected);
  JSON.stringify(expected,(key,value)=>{
    if(key==="stat") assert.ok(catalog.has(value),value);
    return value;
  });
});
test("no confunde confrontaciones, fases, rivales, límites ni condiciones sin soporte",()=>{
  for(const q of ["BB vs CO","BTN contra HJ","No defendí BB vs BTN","call river ICM","3bet 20bb efectivas",
    "SB da walk sin antes","squeeze en burbuja","Cbet flop multiway","BB contra 2 rivales","no hice 3bet",
    "fold vs cbet river","PKO cash","call a 4bet","open 2.2bb","open a 2bb o a 3bb","3bet a 8bb",
    "botes de más de 30bb","25.5bb","0bb","10-20bb y 30bb","BTN vs BTN","foldeé al 3bet o pagué",
    "triple barrel sin showdown ni all in","3bet del villano","call a cbet","cbet IP y OOP","BB sin 3betear","12bb en FT",
    "3bet de 8bb con stack de 25bb","pagué un open de 2bb","cbet 1/3 flop seco","3bet 20,5bb","botes 3bet de 30bb","efectivo de 20bb","no pagué river","stack 20-10bb","AA o KK","AKs y QQ"])assert.equal(query(q),null,q);
});
