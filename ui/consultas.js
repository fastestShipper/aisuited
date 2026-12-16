"use strict";

// Rangos escritos con palabras. Una pareja siempre se representa sin palo.
function cartasConsulta(s) {
  const rangos = {
    as:"a",ace:"a",rey:"k",king:"k",reina:"q",dama:"q",queen:"q",jota:"j",jack:"j",
    diez:"t",ten:"t",10:"t",nueve:"9",ocho:"8",siete:"7",seis:"6",cinco:"5",cuatro:"4",tres:"3",dos:"2"
  };
  const pares = {
    ases:"a",aces:"a",cohetes:"a",reyes:"k",kings:"k",damas:"q",reinas:"q",queens:"q",
    jotas:"j",jacks:"j",dieces:"t",tens:"t",nueves:"9",ochos:"8",sietes:"7",seises:"6",
    cincos:"5",cuatros:"4",treses:"3",doses:"2"
  };
  const plural = new RegExp("\\b(?:par de |pareja de |pocket )?("+Object.keys(pares).join("|")+")\\b","g");
  const rank = "("+Object.keys(rangos).join("|")+"|[akqjt2-9])";
  return s
    .replace(plural,(_,v)=>pares[v].repeat(2))
    .replace(new RegExp("\\b(?:par de |pareja de |pocket )"+rank+"\\b","g"),(_,v)=>(rangos[v]||v).repeat(2))
    .replace(new RegExp("\\b"+rank+" "+rank+"\\b","g"),(m,a,b)=>{
      if((a==="a" && (!rangos[b] || /^\d/.test(b))) || /^\d/.test(a))return m;
      return (rangos[a]||a)+(rangos[b]||b);
    })
    .replace(/\b([akqjt2-9])10([so]?)\b/g,"$1t$2")
    .replace(/\b10([akqjt2-9])([so]?)\b/g,"t$1$2")
    .replace(/\b([akqjt2-9]{2}) (?:del mismo palo|suited)\b/g,"$1s")
    .replace(/\b([akqjt2-9]{2}) (?:de (?:distinto palo|diferente palo|palos distintos|palos diferentes)|off[ -]?suit|off)\b/g,"$1o");
}

function contextoConsulta(s) {
  return s
    .replace(/\b(?:early position|posicion temprana)\b/g,"ep")
    .replace(/\b(?:posicion de )?dealer\b/g,"btn")
    .replace(/\b(?:ciega mayor|blind grande)\b/g,"bb")
    .replace(/\b(?:blind pequena|blind chica)\b/g,"sb")
    .replace(/\b(?:la )?(?:cuarta calle|fourth street)\b/g,"turn")
    .replace(/\b(?:la )?(?:quinta calle|fifth street)\b/g,"river")
    .replace(/\bpre[ -]flop\b/g,"preflop")
    .replace(/\b(?:cash games?|mesas? de (?:cash|dinero real)|partidas? de cash)\b/g,"cash")
    .replace(/\b(?:knockout progresivo|progressive (?:knockout|ko))\b/g,"pko")
    .replace(/\bcoin poker\b/g,"coinpoker")
    .replace(/\b(?:america'?s cardroom|america'?s card room|winning poker network)\b/g,"wpn")
    .replace(/\b(?:nlh|(?:texas )?hold'?em (?:sin limite|nl))\b/g,"nlhe")
    .replace(/\b(?:pot limit omaha|omaha pot limit)\b/g,"plo")
    .replace(/\bplo (?:de )?(cuatro|cinco|seis|[456])(?: cartas?)?\b/g,(_,n)=>"plo"+({cuatro:4,cinco:5,seis:6}[n]||n))
    .replace(/\b(?:plo8|plo(?:4)? hi[ /-]*lo)\b/g,"plo8")
    .replace(/\b(?:mesas? )?(?:heads?[ -]?up|hu)\b/g,"2max")
    .replace(/\b(?:mesas? de )?(dos|tres|cuatro|cinco|seis|siete|ocho|nueve|diez|\d{1,2})[ -](?:jugadores|handed)\b/g,
      (_,n)=>({dos:2,tres:3,cuatro:4,cinco:5,seis:6,siete:7,ocho:8,nueve:9,diez:10}[n]||n)+"max")
    .replace(/\b(?:dolares|dollars)\b/g,"usd")
    .replace(/\beuros\b/g,"eur")
    .replace(/\b(?:el mes anterior|mes anterior|ultimo mes calendario)\b/g,"mes pasado");
}

// Solo equivalencias de vocabulario. Los datos no representables deben
// quedar visibles como condiciones no reconocidas.
function vocabularioPoker(s) {
  return cartasConsulta(contextoConsulta(s))
    .replace(/\b(?:en posicion de|situado en)\b/g,"en")
    .replace(/\b(?:acabaron |acabe )?en positivo\b/g,"gane")
    .replace(/\b(?:acabaron |acabe )?en negativo\b/g,"perdi")
    .replace(/\b(?:en tablas|break[ -]?even|quede a cero|sali hecho)\b/g,"even")
    .replace(/\b(?:sd|show down)\b/g,"showdown")
    .replace(/\b(?:gane|won) (?:al |en el |at )showdown\b/g,"wsd")
    .replace(/\bgane (?:tras|despues de) ver (?:el )?flop\b/g,"wwsf")
    .replace(/\b(?:fui al|llegue al|vi el|went to) showdown\b/g,"showdown")
    .replace(/\b(?:vi el flop|vi flop|saw (?:the )?flop)\b/g,"vioflop")
    .replace(/\b(?:aisle (?:al |a los? )?limpers?|subi sobre limpers?|raise over limp(?:ers?)?|isole|isolee)\b/g,"aisle")
    .replace(/\b(?:limps|limpear)\b/g,"limp")
    .replace(/\b(?:pague en frio|coldcalls?|cold calls?)\b/g,"cold call")
    .replace(/\b(?:squeezear|squeeze preflop|squeezeee)\b/g,"squeeze")
    .replace(/\b(?:robe (?:las )?ciegas|robar (?:las )?ciegas)\b/g,"robo")
    .replace(/\b(?:tri|tres|three)[ -]?bet(?:ee|s|eos?)?\b/g,"3bet")
    .replace(/\b(?:cuatro|four)[ -]?bet(?:ee|s|eos?)?\b/g,"4bet")
    .replace(/\b(?:checkee|checkear|pase|chequee)\b/g,"check")
    .replace(/\b(?:apostar|aposte|betee|betear)\b/g,"bet")
    .replace(/\b(?:c[ -]?betear|cbetee|cb)\b/g,"cbet")
    .replace(/\btuve que pagar\b/g,"enfrente apuesta")
    .replace(/\b(?:me hicieron|me metieron|recibi|enfrente) (?:un |una )?(?=(?:[34][ -]?bet|c[ -]?bet)\b)/g,"vs ")
    .replace(/\b(?:me llego limpia|me llego foldeada|foldeada hasta mi|folded to me)\b/g,"oportunidad rfi")
    .replace(/\b(?:oportunidades? (?:de |para )?|pude (?:hacer )?(?:un |una )?)(?:hacer (?:un |una )?)?/g,"oportunidad ")
    .replace(/\b(?:openee|opene|openraise|openraised)\b/g,"rfi")
    .replace(/\b(?:ciega grande|big blind)\b/g,"bb")
    .replace(/\b(?:ciega (?:pequena|chica|menor)|small blind)\b/g,"sb")
    .replace(/\b(?:boton|button|bu)\b/g,"btn")
    .replace(/\bcut[ -]?off\b/g,"co")
    .replace(/\b(?:hijack|hi-jack|hj)\b/g,"mp2")
    .replace(/\b(?:lojack|lo-jack|lj)\b/g,"mp1")
    .replace(/\b(\d+) *(?:ciegas(?: grandes)?|bbs)\b/g,"$1bb")
    .replace(/\b(?:poker stars|stars)\b/g,"pokerstars")
    .replace(/\bgg poker\b/g,"ggpoker")
    .replace(/\b(?:foldee|foldear|foldeando|me tire|me retire|folds)\b/g,"fold")
    .replace(/\b(?:callee|callear|iguale|pagar|pague)\b/g,"call")
    .replace(/\b(?:resubi|raisee|subi)\b/g,"raise")
    .replace(/\b(check|bet) y (call|raise|fold)\b/g,"$1-$2")
    .replace(/\b(?:check[ \/-]?raise|x[ \/-]?r)\b/g,"check-raise")
    .replace(/\b(?:check[ \/-]?call|x[ \/-]?c)\b/g,"check-call")
    .replace(/\b(?:bet[ \/-]?fold|b[ \/-]?f)\b/g,"bet-fold")
    .replace(/\b(?:bet[ \/-]?call|b[ \/-]?c)\b/g,"bet-call")
    .replace(/\b(?:c[ -]?bets?|apuesta de continuacion|continuation bet|cbetee)\b/g,"cbet")
    .replace(/\b(fold|call|raise) (?:to |vs )?(flop|turn|river) cbet\b/g,"$1 vs cbet $2")
    .replace(/\b([34])[ -]?b(?:ets?|etee|eteos?)?\b/g,"$1bet")
    .replace(/\b(hice|meti) (?:un |una )?3bet (?:pot|bote)\b/g,"hice 3bet 3bet pot")
    .replace(/\b(?:hice|meti) (?:un |una )?(?=rfi|call|fold|raise|check|bet|cbet|[34]bet|open|limp|squeeze|probe|donk|cold call)/g,"")
    .replace(/\boportunidad rfi al\b/g,"oportunidad rfi en")
    .replace(/\b(cbet|probe|donk) el (?=flop|turn|river)/g,"$1 ")
    .replace(/\b(?:en el |al |del |en )(?=flop\b|turn\b|river\b|preflop\b)/g,"")
    .replace(/\b(?:enfrente|contra|frente a|ante|versus|vs\.?) (?=(?:el |la |una? )?(?:robo|steal|open|btn|sb|[34]bet|cbet)\b)/g,"vs ")
    .replace(/\bvs (?:el |un )?(?:robo|steal|open) (?:de |del )?(?=btn\b)/g,"vs ")
    .replace(/\bvs (?:el )?btn\b/g,"vs btn")
    .replace(/\b(?:defensa de|defensa|defender|defend|defended)\b/g,"defendi")
    .replace(/\b(defendi|fold|call|3bet) (?:desde |en |de )?(?:la )?(bb|sb)\b/g,"$1 $2")
    .replace(/\b(fold|call|raise) (bb|sb|btn|co|mp1|mp2|ep) vs (?=(?:cbet|[34]bet)\b)/g,"$2 $1 vs ")
    .replace(/^or (?=(?:bb|sb|btn|co|mp1|mp2|ep)\b)/,"rfi ")
    .replace(/\b(?:abre|abri|abrir|aperturas?|opens?(?:[ -]raise)?|raise first in)\b/g,"rfi")
    .replace(/\b(?:encontrar|filtrame|ensename|mostrame|dame|ver|traeme|buscame|selecciona|spots?|situaciones|jugadas|jugue|hubo)\b/g," ")
    .replace(/\s+/g," ").trim();
}

// Gramática local y acotada. Si sobran palabras, no aplicar una búsqueda parcial.
function consultaLocal(texto, fecha = new Date(), aviso = {}) {
  if (texto.length > 180 || /\d[.,]\d/.test(texto)) return null;
  let s = texto.toLowerCase().normalize("NFD").replace(/\p{M}/gu,"")
    .replace(/[¿?¡!,]/g," ").replace(/\.+\s*$/,"").replace(/[–—]/g,"-").trim().replace(/\s+/g," ");
  // Solo se aceptan exclusiones explícitas del catálogo. En portugués
  // «call no river» usa la preposición no, nunca se quita un «no» inicial.
  if (!s || /\b(y|and|e|con|entre|sin|de|en|desde|o|with|vs|contra|solo)$/.test(s)) return null;
  s = s.replace(/\bno[ -]limit (?:texas )?hold'?em\b/g,"nlhe");
  s = s.replace(/\b(calls?|paguei) no (flop|turn|river|preflop)\b/g,"$1 $2");
  if (/\b(no|nunca|jamas|ni|not|never|nao)\b/.test(s)) return null;
  s = vocabularioPoker(s);
  if (/\b(?:bet|call|raise|rfi|3bet|4bet|cbet) \d+ *bb (?:preflop|flop|turn|river)\b/.test(s)) return null;
  const f = {}, actions = {};
  let conflict = false;
  function set(obj,key,value) {
    if (Object.hasOwn(obj,key) && JSON.stringify(obj[key]) !== JSON.stringify(value)) conflict = true;
    obj[key] = value;
  }
  function read(pattern,add) {
    s = s.replace(pattern,(...args) => { add(...args); return " "; }).replace(/\s+/g," ").trim();
  }
  // Cada estadística usa el catálogo de la biblioteca. Para una línea que
  // cruza calles hay que exigir todos los eventos en la misma mano.
  const stats = [];
  function metric(stat, sample) {
    if (!stats.some(item=>item.stat===stat && item.sample===sample))
      stats.push(sample ? {stat,sample} : {stat});
  }
  function opportunity(id) { metric(id,"opportunities"); }
  read(/\b(usd|eur)\b/g,m=>set(f,"currency",m.toUpperCase()));
  read(/\b(\d{1,2})[ -]?max\b/g,(_,n)=>set(f,"tableSize",+n));
  read(/\b(?:pozos?|botes?|pots?|potes?) (?:minimo de |de al menos |de |desde |at least )?(\d+) *bb(?:\+| o mas)?(?= |$)/g,
    (_,n)=>set(f,"potMinBb",+n));
  read(/\b(?:stack (?:inicial )?(?:de )?)?(?:entre |from |between )?(\d+) *(?:bb)? *(?:-|a|y|and|to|e) *(\d+) *bb\b/g,
    (_,a,b)=>set(f,"stackBb",[+a,+b]));
  read(/^(?:stack (?:inicial )?(?:de )?)?hasta (\d+) *bb\b/g,(_,n)=>set(f,"stackBb",[0,+n]));
  // «Open a 2bb» es un tamaño de subida, no el stack inicial.
  s=s.replace(/\bstack (?:inicial )?de (?=\d+ *bb\b)/g,"stack ");
  if (/\b(?:a|por|to|de) \d+ *bb\b/.test(s)) return null;
  read(/\b(?:stack (?:inicial )?(?:de )?)?(\d+) *bb\b/g,(_,n)=>set(f,"stackBb",[+n,+n]));

  read(/\boportunidad (rfi|squeeze|3bet|robo|cbet (?:flop|turn|river)|probe turn|donk flop|limp)\b/g,
    (_,id)=>opportunity(id==="3bet"?"threeBet":id.replace(" ","_")));
  read(/\b(?:enfrente (?:una |la )?apuesta|faced a bet) (?:en )?(?:el )?(flop|turn|river)\b/g,
    (_,calle)=>opportunity("paga_"+calle));
  read(/\bvioflop\b/g,()=>metric("vio_flop"));
  // Primera decisión de SB cuando todos han foldeado. Un walk exige que
  // no se haya puesto dinero voluntariamente, incluso si luego hay un fold.
  read(/\b(?:sb (?:sin accion previa|primero en hablar|primera en hablar|da walks?|regala walks?)|(?:di|regale) (?:un )?walks? (?:desde |en )?(?:la )?sb|(?:complete|limpee|limp) (?:desde |en )?(?:la )?sb|sb (?:limp|completa))\b/g,m=>{
    opportunity("rfi_sb");
    if(m.includes("walk")) set(f,"exclude",[{stat:"vpip"}]);
    if(/limp|complet/.test(m)){
      set(f,"exclude",[{stat:"rfi"}]);
      set(f,"all",[{stat:"vpip"}]);
    }
  });
  read(/\bcall (?:un steal de btn desde bb|btn from bb)\b/g,()=>metric("bbCallBtnSteal"));
  read(/\b(?:(defendi|fold|call|3bet|paguei|called) )?(bb|sb) vs (?:un |el )?(btn|steal|robo)\b/g,
    (_,action,blind,opener)=>{
      const big=blind==="bb", button=opener==="btn";
      const folded=big?"fold_bb_vs_robo":"fold_sb_vs_robo";
      if((action==="call"||action==="called"||action==="paguei") && big && button){
        metric("bbCallBtnSteal");
        return;
      }
      if(big && button) opportunity("bbCallBtnSteal");
      else if(!action || action==="3bet" && !big || /^(call|called|paguei)$/.test(action)) opportunity(folded);
      if(action==="defendi"){
        if(big && button)metric("defensa_bb","cases");
        else metric(big?"bbDefend":"sbDefend");
      } else if(action==="fold")metric(folded);
      else if(action==="3bet")metric(big?"tresbet_bb_vs_robo":"threeBet");
      else if(action)metric("cold_call");
    });
  read(/\bdefendi bb\b/g,()=>metric("defensa_bb"));
  read(/\b(fold|call|raise) (?:(?:a |vs |to )?(?:la |el |un |una )?|al )(3bet|4bet|cbet (?:flop|turn))\b/g,
    (_,action,target)=>{
      const id = {
        "3bet":{fold:"fold_a_3bet",call:"call_a_3bet",raise:"cuatrobet"},
        "4bet":{fold:"fold_a_4bet"},
        "cbet flop":{fold:"fold_a_cbet_flop",call:"call_a_cbet_flop",raise:"raise_a_cbet_flop"},
        "cbet turn":{fold:"fold_a_cbet_turn"}
      }[target][action];
      if(id) metric(id);
      else conflict=true;
    });
  read(/\bvs (?:el |la |una? )?(3bet|4bet|cbet (?:flop|turn))\b/g,(_,target)=>{
    opportunity("fold_a_"+target.replace(" ","_"));
  });
  read(/\b(?:sin |excluye |without |sem )?(?:(?:los )?(?:pozos?|botes?|pots?|potes?) )?3-?bet(?:eados?| pots?)?\b/g,m=>{
    if(m==="3bet")metric("threeBet");
    else set(f,"threeBetPot",!/^(sin|excluye|without|sem) /.test(m));
  });
  read(/\b(?:4bet|rfi|squeezes?|sqz|cold[ -]?call|limp|limpee|rol|iso[ -]?raise|aisle|robo|steal|vpip|pfr|showdown|wtsd|wwsf|wsd)\b/g,m=>{
    const aliases={"4bet":"cuatrobet",sqz:"squeeze",squeezes:"squeeze","cold call":"cold_call",
      "cold-call":"cold_call",limpee:"limp",rol:"iso_raise","iso raise":"iso_raise",
      "iso-raise":"iso_raise",isoraise:"iso_raise",aisle:"iso_raise",steal:"robo"};
    metric(aliases[m]||m);
  });
  read(/\b(flop|turn|river) cbet\b/g,(_,street)=>metric("cbet_"+street));
  read(/\bcbet (flop|turn|river)\b/g,(_,street)=>metric("cbet_"+street));
  read(/\bprobe(?: bet)? turn\b/g,()=>metric("probe_turn"));
  read(/\bdonk(?: bet)? flop\b/g,()=>metric("donk_flop"));
  read(/\b(segundo|doble|double|2do|tercer|triple|3er) (?:barrels?|barril(?:es)?)\b/g,(_,n)=>{
    // El catálogo admite también una subida en flop. Barrel exige apostar.
    set(actions,"flop","b");
    metric(/^(tercer|triple|3er)$/.test(n)?"cbet_river":"cbet_turn");
  });
  if(stats.length===1) Object.assign(f,stats[0]);
  if(stats.length>1) f.all=[...(f.all||[]),...stats];
  read(/\bpko\b/g,()=>set(f,"namedPko",true));
  read(/\b(?:este mes|this month|mes pasado|last month|mes passado)\b/g,m=>{
    const month=fecha.getMonth()-Number(/pasado|passado|last/.test(m));
    const start=new Date(fecha.getFullYear(),month,1);
    set(f,"period",start.getFullYear()+"-"+String(start.getMonth()+1).padStart(2,"0"));
  });
  const meses = "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre".split(" ");
  read(new RegExp("\\b("+meses.join("|")+") (?:de )?((?:19|20)\\d{2})\\b","g"),(_,mes,year)=>{
    set(f,"period",year+"-"+String(meses.indexOf(mes)+1).padStart(2,"0"));
  });
  read(/\b(hoy|ayer|today|yesterday|hoje|ontem)\b/g,m=>{
    if(f.period) conflict=true;
    const dia = fecha.getDate()-Number(["ayer","yesterday","ontem"].includes(m));
    const inicio = n=>new Date(fecha.getFullYear(),fecha.getMonth(),dia+n).getTime()/1000;
    set(f,"from",inicio(0));
    set(f,"to",inicio(1));
  });
  read(/\b(check|bet) (?:las |the |as )?(?:tres|3|three) (?:calles|streets|ruas)\b/g,(_,a)=>{
    for (const street of ["flop","turn","river"]) set(actions,street,a==="bet"?"b":"x");
  });
  read(/\b(?:pague|pagando|called|call|paguei) (?:las |the |as )?(?:tres|3|three) (?:calles|streets|ruas)\b/g,()=>{
    for (const street of ["flop","turn","river"]) set(actions,street,"c");
  });
  const action = {calls:"c",call:"c",called:"c",pague:"c",paguei:"c",bet:"b",aposte:"b",raise:"r",subi:"r",check:"x",fold:"f","check-call":"xc","check-raise":"xr","bet-call":"bc","bet-fold":"bf"};
  // Consumir parejas en el orden escrito evita cruzar las calles de
  // «flop check turn bet river call» al leer primero «check turn».
  const verb = "("+Object.keys(action).sort((a,b)=>b.length-a.length).join("|")+")";
  const round = "(preflop|flop|turn|river)";
  const across = " (?:(?:de|en|el|the|na|on) )*";
  read(new RegExp("\\b(?:"+verb+across+round+"|"+round+" "+verb+")\\b","g"),
    (_,a,street,leading,b)=>set(actions,street||leading,action[a||b]));
  read(/\b(ggpoker|gg|pokerstars|ipoker|coinpoker|wpn|acr)\b/g,m=>set(f,"site",({ggpoker:"gg",acr:"wpn"})[m]||m));
  read(/\b(torneos?|torneios?|mtts?|tournaments?|cash)\b/g,m=>set(f,"format",m==="cash"?"cash":"tournament"));
  read(/\bplo8\b/g,()=>set(f,"game","PLO4 Hi/Lo"));
  read(/\b(nlhe|plo[456])\b/g,m=>set(f,"game",m.toUpperCase()));
  read(/\b(btn|sb|bb|co|mp1|mp2|ep)\b/g,m=>set(f,"position",m.toUpperCase()));
  // La clase de Hold’em exige el rango alto primero y el palo relativo.
  // Para AK sin sufijo se consultan las dos clases, AKs y AKo.
  const orden="23456789TJQKA";
  function manos(cartas) {
    if(f.startingHand || f.any) conflict=true;
    if(cartas.length===1) set(f,"startingHand",cartas[0]);
    else set(f,"any",cartas.map(startingHand=>({startingHand})));
  }
  function parejas(desde,hasta) {
    const lo=orden.indexOf(desde.toUpperCase()), hi=orden.indexOf(hasta.toUpperCase());
    if(lo>hi) conflict=true;
    else manos([...orden.slice(lo,hi+1)].map(r=>r+r));
  }
  read(/\b(?:pares de mano|parejas de mano|pocket pairs?)\b/g,()=>parejas("2","a"));
  read(/\b(?:parejas de )?([2-9tjqka])\1 *(?:-|a) *([2-9tjqka])\2\b/g,(_,lo,hi)=>parejas(lo,hi));
  read(/\b([2-9tjqka])\1\+(?= |$)/g,(_,lo)=>parejas(lo,"a"));
  read(/\b([2-9tjqka]{2})([so]?)\b/g,(_,cards,suit)=>{
    const [a,b]=cards.toUpperCase();
    if(a===b && suit) conflict=true;
    const hand=orden.indexOf(a)<orden.indexOf(b)?b+a:a+b;
    manos(a===b || suit ? [hand+suit] : [hand+"s",hand+"o"]);
  });
  read(/\beven\b/g,()=>set(f,"outcome","even"));
  read(/\b(perdi|perdidas|lost|gane|ganhei|ganadas|won)\b/g,m=>set(f,"outcome",/perdi|lost/.test(m)?"lost":"won"));
  s = s.replace(/\b(muestrame|busca|buscar|quiero|revisar|donde|que|manos|veces|ahora|mis|todas|las|los|el|me|desde|en|y|de|con|la|termine|solo|show|my|hands|where|i|and|in|on|from|with|the|minhas|maos|na|em|e|com)\b/g,
    "").trim();
  if(s) {
    aviso.resto=s.replace(/\s+/g," ");
    return null;
  }
  if(f.game?.startsWith("PLO") && (f.startingHand||f.any))return null;
  if(f.currency && (f.format==="tournament" || f.namedPko))return null;
  if(conflict || (f.namedPko && f.format==="cash")) return null;
  if(actions.river==="c" && f.outcome==="lost") {
    delete actions.river;
    delete f.outcome;
    f.riverCallLost=true;
  }
  if(Object.keys(actions).length) f.streetActions=actions;
  return Object.keys(f).length && filtersValid(f) ? f : null;
}

// Al acotar, la consulta entera queda a la vista y se puede repetir desde el campo de búsqueda.
function ampliarConsulta(texto, anterior) {
  const q=texto.trim();
  if(!/^(ahora |y ahora |now |agora )/i.test(q))return q.length<=180?q:"";
  const added=q.replace(/^(?:y )?(?:ahora|now|agora) (?:only |so )?/i,"");
  const full=anterior.replace(/[.!?]+$/,"")+" "+added;
  return anterior && added && full.length<=180 ? full : "";
}

// Solo para los filtros producidos por consultaLocal. La biblioteca sigue
// recibiendo la regla completa, y el editor muestra todas sus condiciones.
function resumenConsulta(filter) {
  const {stat, sample, all=[], exclude=[], ...rest} = filter;
  const rules = [...all];
  if (stat) rules.push({stat,sample});
  const labels = [];
  const excluded = [...exclude];
  function take(id, kind="cases") {
    const i = rules.findIndex(r=>r.stat===id && (r.sample||"cases")===kind);
    if (i<0) return false;
    rules.splice(i,1);
    return true;
  }
  if (take("rfi_sb","opportunities")) {
    if (excluded[0]?.stat==="vpip") { excluded.shift(); labels.push(tr("Di walk desde la SB")); }
    else if (excluded[0]?.stat==="rfi" && take("vpip")) { excluded.shift(); labels.push(tr("Completé la SB")); }
    else labels.push(tr("SB sin acción previa"));
  }
  if (take("bbCallBtnSteal","opportunities")) {
    labels.push(take("defensa_bb") ? tr("Defendí BB contra BTN") : tr("BB ante apertura del BTN"));
  }
  for (const r of rules) labels.push(filterLabel(r));
  if (excluded.length) rest.exclude=excluded;
  labels.push(filterLabel(rest));
  return labels.filter(Boolean).join(" · ");
}
