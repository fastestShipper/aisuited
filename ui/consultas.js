"use strict";

// Gramática local y acotada. Si sobran palabras, no aplicar una búsqueda parcial.
function consultaLocal(texto, fecha = new Date()) {
  let s = texto.toLowerCase().normalize("NFD").replace(/\p{M}/gu,"")
    .replace(/[¿?¡!,]/g," ").replace(/[–—]/g,"-").trim().replace(/\s+/g," ");
  const f = {}, actions = {};
  let conflict = false;
  function set(obj,key,value) {
    if (Object.hasOwn(obj,key) && JSON.stringify(obj[key]) !== JSON.stringify(value)) conflict = true;
    obj[key] = value;
  }
  function read(pattern,add) {
    s = s.replace(pattern,(...args) => { add(...args); return " "; }).replace(/\s+/g," ").trim();
  }
  read(/\b(?:entre |from |between )?(\d+)\s*(?:bb)?\s*(?:-|a|y|and|to|e)\s*(\d+)\s*bb\b/g,
    (_,a,b)=>set(f,"stackBb",[+a,+b]));
  read(/\b(?:pozos?|botes?|pots?|potes?)\s+(?:de |desde |at least )?(\d+)\s*bb\+?(?= |$)/g,(_,n)=>set(f,"potMinBb",+n));
  read(/\b(?:sin |excluye |without |sem )?(?:(?:los )?(?:pozos?|botes?|pots?|potes?) )?3-?bet(?:eados?| pots?)?\b/g,m=>{
    if(/^3-?bet$/.test(m))set(f,"stat","threeBet");
    else set(f,"threeBetPot",!/^(sin|excluye|without|sem) /.test(m));
  });
  read(/\bpko\b/g,()=>set(f,"namedPko",true));
  read(/\b(?:este mes|this month|mes pasado|last month|mes passado)\b/g,m=>{
    const month=fecha.getMonth()-Number(/pasado|passado|last/.test(m));
    const start=new Date(fecha.getFullYear(),month,1);
    set(f,"period",start.getFullYear()+"-"+String(start.getMonth()+1).padStart(2,"0"));
  });
  read(/\b(?:pague|paguei|call|called) (?:un steal de btn desde bb|bb (?:vs|contra|frente a) btn|btn from bb)\b/g,
    ()=>set(f,"stat","bbCallBtnSteal"));
  read(/\b(?:defendi|defensa de|defend|defended) (?:la )?bb (?:vs|contra|frente a) btn\b/g,()=>{
    set(f,"all",[{stat:"bbCallBtnSteal",sample:"opportunities"},{stat:"defensa_bb",sample:"cases"}]);
  });
  read(/\b(?:defendi|defensa de|defend|defended) (?:la )?bb\b/g,()=>set(f,"stat","defensa_bb"));
  read(/\b(?:pague|pagando|called|call|paguei) (?:las |the |as )?(?:tres|3|three) (?:calles|streets|ruas)\b/g,()=>{
    for (const street of ["flop","turn","river"]) set(actions,street,"c");
  });
  const action = {calls:"c",call:"c",called:"c",pague:"c",paguei:"c",bet:"b",aposte:"b",raise:"r",subi:"r",check:"x",fold:"f","check-call":"xc","check-raise":"xr"};
  read(/\b(calls?|called|paguei?|bet|aposte|raise|subi|check-call|check-raise|check|fold) (?:(?:de|en|el|the|no|na|on) )*(preflop|flop|turn|river)\b/g,
    (_,a,street)=>set(actions,street,action[a]));
  read(/\b(preflop|flop|turn|river) (calls?|bet|raise|check-call|check-raise|check|fold)\b/g,
    (_,street,a)=>set(actions,street,action[a]));
  read(/\b(ggpoker|gg|pokerstars|ipoker|coinpoker|wpn|acr)\b/g,m=>set(f,"site",({ggpoker:"gg",acr:"wpn"})[m]||m));
  read(/\b(torneos?|torneios?|mtts?|tournaments?|cash)\b/g,m=>set(f,"format",m==="cash"?"cash":"tournament"));
  read(/\b(nlhe|plo[456])\b/g,m=>set(f,"game",m.toUpperCase()));
  read(/\b(btn|sb|bb|co|mp1|mp2|ep)\b/g,m=>set(f,"position",m.toUpperCase()));
  read(/\b([2-9tjqka]{2})([so]?)\b/g,(_,cards,suit)=>set(f,"startingHand",cards.toUpperCase()+suit));
  read(/\b(perdi|perdidas|lost|gane|ganhei|ganadas|won)\b/g,m=>set(f,"outcome",/perdi|lost/.test(m)?"lost":"won"));
  read(/\b(vpip|pfr|showdown|squeeze|limp|cbet flop|cbet turn|cbet river)\b/g,m=>set(f,"stat",m.replace(" ","_")));
  s = s.replace(/\b(muestrame|busca|buscar|quiero|revisar|donde|que|manos|veces|ahora|mis|todas|las|los|el|me|desde|en|y|de|con|la|termine|solo|show|my|hands|where|i|and|in|on|from|with|the|minhas|maos|na|e|com)\b/g,
    "").trim();
  if(s || conflict || (f.namedPko && f.format==="cash")) return null;
  if(actions.river==="c" && f.outcome==="lost") {
    delete actions.river;
    delete f.outcome;
    f.riverCallLost=true;
  }
  if(Object.keys(actions).length) f.streetActions=actions;
  return Object.keys(f).length && filtersValid(f) ? f : null;
}

// Al acotar, la consulta entera queda a la vista y se puede repetir desde el historial.
function ampliarConsulta(texto, anterior) {
  const q=texto.trim();
  if(!/^(ahora |y ahora |now |agora )/i.test(q))return q.length<=180?q:"";
  const added=q.replace(/^(?:y )?(?:ahora|now|agora) (?:only |so )?/i,"");
  const full=anterior+" "+added;
  return anterior && added && full.length<=180 ? full : "";
}

function compararMeses(fecha = new Date(), tresCompletos = false) {
  const mes = n=>new Date(fecha.getFullYear(),fecha.getMonth()+n,1).getTime()/1000;
  if(tresCompletos)return [-3,-2,-1].map(n=>({from:mes(n),to:mes(n+1)}));
  return [{from:mes(-1),to:mes(0)},{from:mes(0),to:mes(1)}];
}

// La última decisión voluntaria, nunca una ciega, una devolución ni el cobro.
function pasoParaPracticar(hand) {
  return hand.steps.findLastIndex(s=>s.actor===hand.hero &&
    /^(Pasa|Iguala|Apuesta|Sube|Se retira)( \(all-in\))?$/.test(s.action));
}
