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
      // «as a bluff»: una «a» suelta después de otra carta es un artículo, nunca un as.
      if((a==="a" && (!rangos[b] || /^\d/.test(b))) || b==="a" || /^\d/.test(a))return m;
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
    .replace(/\bvs (?:el |un )?(?:robo|steal) (?:de |del )?(?=btn\b)/g,"vs ")
    // «vs the cutoff steal»: el robo de esa posición es su apertura.
    .replace(/\bvs ((?:rfi |open )?(?:co|hj|lj|utg|mp|mp1|mp2|ep|sb)) (?:steal|robo|roubo)\b/g,"vs $1")
    // «vs a button steal»: el robo del botón ya es «vs btn».
    .replace(/\bvs (?:a |an |un |el |the )?(btn|button|boton|botao) (?:steal|robo|roubo)\b/g,"vs btn")
    .replace(/\bvs (?:el )?btn\b/g,"vs btn")
    .replace(/\b(?:defensa de|defensa|defender|defending|defend|defended)\b/g,"defendi")
    .replace(/\bbb (?:defendi|defense)\b/g,"defendi bb")
    .replace(/\b(defendi|fold|call|3bet) (?:desde |en |de |the |o |a )?(?:la )?(bb|sb)\b/g,"$1 $2")
    .replace(/\b(fold|call|raise) (bb|sb|btn|co|mp1|mp2|ep) vs (?=(?:cbet|[34]bet)\b)/g,"$2 $1 vs ")
    .replace(/^or (?=(?:bb|sb|btn|co|mp1|mp2|ep)\b)/,"rfi ")
    .replace(/\b(?:abre|abri|abrir|aperturas?|opens?(?:[ -]raise)?|raise first in)\b/g,"rfi")
    .replace(/\b(?:encontrar|filtrame|ensename|mostrame|dame|ver|traeme|buscame|selecciona|spots?|situaciones|jugadas|jugue|hubo)\b/g," ")
    .replace(/\s+/g," ").trim();
}

// Vocabulario cerrado. Se traduce una expresión completa antes de interpretar
// las condiciones. Los textos del jugador nunca se usan como patrones.
function claveFrase(texto) {
  return texto.toLowerCase().normalize("NFD").replace(/\p{M}/gu,"")
    .replace(/[¿?¡!,，。！？]/g," ").trim().replace(/\.+$/,"").replace(/[–—]/g,"-").trim().replace(/\s+/g," ");
}
const equivalenciasPoker = {
  call: "pago|pagaba|he pagado|pagamos|pagaste|pagando|calleando|calleaba|calie|calee|callei|hize call|hice col|hago call|igualo|igualar|iguale|igualaba|called|paguei|flat called|flatted|flat call|calling|callled|dei call|dou call|pagou|igualei|gecallt|mitgegangen|колл|заколлировал|коллировал|уравнял|коллировать",
  fold: "tirarse|tirarme|me tiro|me tiraba|me tire|tire mis cartas|tiré la mano|me retire|foldeo|foldeaba|foldie|foldeamos|me fui al mazo|folde|fodlee|foldei|he foldeado|hago fold|foldear|foldeé|folded|folding|mucked|laid it down|deitei|larguei|desisti|dei fold|gefoldet|gepasst|сбросил|сбросил карты|фолд|выкинул|сфолдил",
  raise:"subir|resubir|subo|resubo|subia|resubia|he subido|resubi|aumente|raiseo|raisear|reisee|raiseé|raised|raising|reraised|re-raised|reraise|re-raise|aumentei|dei raise|erhoht|geraist|поднял|повысил|реиз|сделал реиз",
  check:"paso|pasaba|pasar|chequeo|chequie|checkie|chequear|hago check|checked|checking|cheked|passei|chequei|dei check|gecheckt|чекнул|сыграл чек|чек",
  bet:"apuesto|apostaba|apostamos|he apostado|meti ficha|beteo|betie|betee|bets|betting|betted|apostei|betei|dei bet|gesetzt|gebettet|поставил|ставка|сделал ставку|бет",
  "check-raise":"checkraisee|checkraise|check raisee|check-raised|check raised|checkraised|x-raise|passei e aumentei|dei check raise|dei check-raise|gecheckt und erhoht|чек-реиз|чек реиз|чекнул и повысил",
  "check-call":"check called|check-called|checkcalled|passei e paguei|dei check call|gecheckt und gecallt|чек-колл|чек колл|чекнул и уравнял",
  "bet-fold":"aposté y me tire|aposte y foldee|bet and folded|bet-folded|bet folded|betfolded|apostei e larguei|apostei e foldei|dei bet fold|gesetzt und gefoldet|бет-фолд|бет фолд|поставил и сбросил",
  "bet-call":"bet-called|bet called|apostei e paguei|aposte y pague",
  "3bet":"meti tercera|la tercera|hice tercera|tribetear|tribeteo|tresbetee|3betear|3beteaba|threebetting|3-betting|tribetei|dei 3bet|dreibet|трибет|3-бет",
  "4bet":"meti cuarta|cuatribeteé|cuatribeteo|4betear|fourbetting|4-betting|4betei|четыре бет|4-бет",
  limp:"entre limpeando|limpeo|limpeaba|open limped|limped in|limped|limping|entrei de limp|limpei|gelimpt|лимп",
  squeeze:"aprete preflop|squezee|squeezee|squeze|squeezed|squeezing|squeezei|squezeei|squeezear|сквиз",
  "iso raise":"iso raise|iso|isolee|isolei o limper|isolated a limper|isolation raise|изолеит",
  cbet:"c-betted|c-bet the|cbet the|cbetting|cbetie|c-betee|continuation bet|aposta de continuacao|контбет",
  donk:"donkee|donkei|donked|donkbet|sali apostando de cara|донк",
  "doble barril":"segundo barrel|dos barriles|dispare dos barriles|meti dos barriles|doble barrel|double barreled|double barrelled|disparei dois barris|два барреля",
  "triple barril":"tres barriles|dispare tres barriles|meti tres barriles|triple barreled|triple barrelled|triplo barril|три барреля",
  showdown:"en showdown|at showdown|llegue a mostrar|fui a mostrar|fui al showdown|llegue al showdown|fui ao showdown|cheguei no showdown|im showdown|на вскрытии|шоудаун",
  won:"ganaba|he ganado|me lleve el bote|me lleve el pozo|sali ganando|acabe ganando|winning hands|took it down|maos ganhas|ganhei|gewonnen|gewonnene hande|выиграл|выигранные руки",
  lost:"perdia|he perdido|acabe perdiendo|sali perdiendo|perdi el bote|losing hands|maos perdidas|verloren|verlorene hande|проиграл|проигранные руки",
  allin:"me fui all in|me fui all-in|me fui allin|acabe all-in|me reste|quede restado|fiz all-in|fiz all in|hice all in|hice all-in|hice allin|metí all-in|fui all in|fui all-in|went all in|went all-in|was all-in|all in|all-in|fiquei all-in|ich war all-in|пошел олл-ин|олл-ин|олл ин",
  shove:"shovee|shovie|shovear|shovei|shoved|shoving|pushee|pusheo|pushed|push|puse la caja|mandé la caja|me jugué todo|jammed|jam|jamming|empuje|empurrei|metí la caja|meti todo|gepusht|пуш|запушил",
  overbet:"sobreapuesta|overbetee|overbetei|overbetting|aposte mas del bote|aposte mas del pozo|apostei mais que o pote|овербет",
  "50%":"medio bote|medio pozo|meio pote|half pot|half the pot|1/2 pot",
  "bet 50%":"halber pot|полбанка",
  "preflop":"antes del flop|antes do flop|before the flop|pre|pre-flop|префлоп|префлопе",
  flop:"флоп|флопе",turn:"терн|терне",river:"ривер|ривере",
  btn:"botao|botton|btn seat|на баттоне|баттон",bb:"на большом блаинде|большои блаинд|бб",sb:"en la pequena|на малом блаинде|малыи блаинд",
  "vs":"para uma|against", "to":"до", "from":"от", "between":"zwischen",
  "and":"und|и", "on":"am|im|на", "i":"я|eu", "hands":"hande|руки",
  "show":"show me|find my|find|mostre|mostra|zeige mir|покажи", "where":"em que|onde|wo|где",
};
const palabrasPoker = new Map(Object.entries(equivalenciasPoker).flatMap(([destino,lista])=>
  lista.split("|").map(p=>[claveFrase(p),destino])));
const patronPoker = new RegExp("(^| )("+[...palabrasPoker.keys()].sort((a,b)=>b.length-a.length).join("|")+")(?= |$)","gu");
const terminosChinos = {
  "翻前":"preflop","翻牌前":"preflop","翻牌":"flop","转牌":"turn","河牌":"river",
  "跟注全下":"call allin","过牌加注":"check-raise","过牌后加注":"check-raise","过牌跟注":"check-call","过牌后跟注":"check-call",
  "下注弃牌":"bet-fold","下注后弃牌":"bet-fold","下注再弃牌":"bet-fold",
  "面对3bet弃牌":"fold vs 3bet","半池":"50%","超池下注":"overbet","全下了":"allin","全下":"allin","推了":"shove","推注":"shove",
  "持续下注":"cbet","领先下注":"donk","隔离加注":"iso raise","三下注":"3bet","四下注":"4bet","挤压":"squeeze","溜入":"limp",
  "双枪":"double barrel","三枪":"triple barrel","摊牌":"showdown","弃牌":"fold","弃了":"fold","加了注":"raise","加注":"raise",
  "跟注":"call","跟了":"call","过牌":"check","过了":"check","下注":"bet","下了注":"bet","赢了":"won","输了":"lost",
  "按钮位":"btn","小盲位":"sb","大盲位":"bb","小盲":"sb","大盲":"bb","个大盲":"bb","到":"to",
  "我在":"i","我":"i","在":"on","后":"and","找出":"show","我的手牌":"hands",
};
const patronChino=new RegExp(Object.keys(terminosChinos).sort((a,b)=>b.length-a.length).join("|"),"gu");
function expresionesPoker(s) {
  // «no» portugués se admite solo entre una acción y una calle o ante una posición.
  s=s.replace(/\b(?:aposte|apostei|apuesta de|betee|betei) (?=medio |meio |half )/g,"bet ")
    .replace(/\b(?:gane en|ganhei no|won at|gane al) (?:el )?showdown\b|\bshowdown (?:ganado|ganho)\b/g,"wsd")
    .replace(/\b(?:perdi no|lost at) showdown\b|\bshowdown (?:perdido|lost)\b/g,"lost showdown")
    .replace(/\b(?:fui|fiz|dei) (?:um )?all[ -]?in\b/g,"allin")
    .replace(/\b(shove|all[ -]?in|push) no (flop|turn|river|preflop)\b/g,"$1 $2")
    .replace(/\bfolded to a (?=[34]-?bet)/g,"fold to ")
    .replace(patronChino,m=>" "+terminosChinos[m]+" ").trim().replace(/\s+/g," ")
    .replace(/\b(?:no|do|na posicao de) (botao|big blind|small blind)\b/g,"$1")
    .replace(/\bna posicao de (bb|sb)\b/g,"$1")
    .replace(/\bno (bb|btn|sb|co) (?=dei |fiz )/g,"$1 ")
    .replace(/\b(?:dei|fiz) (?:um |uma )?(?=(?:[34][ -]?bet|c[ -]?bet|iso|limp|squeeze|donk|bet|check|call|raise|fold)\b)/g,"")
    .replace(/\b(calls?|paguei|foldei|larguei|desisti|aumentei|subi|passei|chequei|apostei|betei|donkei|bet|raise|fold|check|c-bet|donk|overbet|pote|blinds|continuacao|showdown|[0-9]+bb) no (?=flop|turn|river|preflop|all-in|shove)/g,"$1 ")
    .replace(/\b(\d+) *(?:big blinds|blinds|бб)\b/g,"$1bb")
    .replace(patronPoker,(_,sep,key)=>sep+palabrasPoker.get(key))
    .replace(/\b(?:en el |del |en |on the |on |the |am )(?=flop\b|turn\b|river\b|preflop\b)/g,"")
    .replace(/\b(?:preflop )?([34][ -]?bet|limp|three-bet|four bet) preflop\b/g,"$1")
    .replace(/\b(?:(?:hice |meti )(?:un |una )?)(?=iso raise\b|shove\b|overbet\b)/g,"")
    .replace(/\b(fold|call) on (?=3bet|4bet)/g,"$1 vs ")
    .replace(/\b((?:check|bet|call|fold|raise)) and (call|raise|fold)\b/g,"$1-$2")
    .replace(/\b(?:on )?(?:flop donk)\b/g,"donk flop")
    .replace(/\b(\d+bb) (flop|turn|river) bet\b/g,"bet $1 $2");
  return s.replace(/\s+/g," ").trim();
}

// Las flexiones se aplican a verbos de poker completos, nunca por parecido
// a un prefijo. Un término desconocido debe llegar intacto al aviso.
function flexionesPoker(s) {
  return s
    .replace(/\b(?:fui de|fui de cara) all[ -]?in\b/g,"shove")
    .replace(/\b(?:me fui|fui|me tire) (?:de )?(?:shove|push|jam)\b/g,"shove")
    .replace(/\b(?:pagu(?:e|ei|emos)|pag(?:os?|amos|aste|asteis|aron|aba|ou|ava|ar|ando)|calle(?:e|o|aste|amos|ando|ar|ei)|igual(?:e|o|aste|amos|ei|ou)|calls?|called|calling)\b/g,
      (m,i,t)=>/^(?:en frio|en frío)\b/.test(t.slice(i+m.length+1))||t.slice(Math.max(0,i-5),i)==="cold "?m:"call")
    .replace(/\b(?:folde(?:o|e|aste|amos|aron|ar|ando|i|ei|ou)|fold(?:ed|ing|s)?|me (?:retire|tiro|tire)|tire (?:la mano|mis cartas)|descartei|desisti)\b/g,"fold")
    .replace(/\b(?:limpe(?:e|o|aste|amos|ar|ando|i|ou)|limp(?:s|ed|ing)?)\b/g,"limp")
    .replace(/\b(?:sub(?:i|iste|io|imos|ir)|raise(?:e|o|aste|amos|ar|ei|d|s)|aument(?:e|ei|ou|aste|amos))\b/g,"raise")
    .replace(/\b(?:apost(?:e|aste|o|amos|aron|aba|ei|ou|ar|ando)|bete(?:e|o|aste|amos|i|ar|ando)|betting|bets)\b/g,"bet")
    .replace(/\b(?:checke|cheque)(?:e|o|aste|amos|i|ar|ando)\b/g,"check")
    .replace(/\b(?:pushe|shove|jame)(?:i|e|o|aste|amos|ar|ando)\b/g,"shove")
    .replace(/\b([345])[ -]?bet(?:ee|easte|eo|eamos|ei|ou|ted|ting|s)?\b/g,"$1bet")
    .replace(/\b(?:perdid[oa]s?|perdiste|perdimos|perdio|perdeu|perdemos|loss(?:es)?|losing|me ganaron)\b/g,"lost")
    .replace(/\b(?:ganad[oa]s?|ganaste|gano|ganamos|ganh(?:ou|amos|as?|os?)|venci|vencidas?|wins?|winning)\b/g,"won");
}

// Corregir el orden de los elementos sin borrar quién hizo la jugada.
// «vs» solo desaparece como parte de una relación reconocida.
function enlacesPoker(s) {
  return s
    .replace(/\b(?:tournament|tournaments|mtts?|torneios?|torneos?)\b/g,"torneo")
    .replace(/\b(?:cash game[s]?|jogos? a dinheiro|mesas? de cash)\b/g,"cash")
    .replace(/\b(?:spin[s]?(?: (?:and|&|e|y) go)?|spin[ -]?n[ -]?go)\b/g,"spin")
    .replace(/\b(?:pocket (?:aces|kings|queens|jacks|tens))\b/g,m=>m.slice(7))
    .replace(/\b(?:under the gun|utg)\b/g,"utg")
    .replace(/\b(?:blindes?|big blinds?|ciegas? grandes?|ciegas|bbs)\b/g,(m,i,t)=>/\d *$/.test(t.slice(0,i))?"bb":m)
    .replace(/\b(?:a partir de|pelo menos|al menos|at least) (\d+) *bb\b/g,"$1bb+")
    .replace(/\b(?:between|entre) (\d+) *(?:bb)? (?:a|and|y|e|to) (\d+)(?![\d.])(?! *bb\b)(?= |$)/g,"$1-$2bb")
    .replace(/\b(?:small|low|little|pequen[oa]s?|baj[oa]s?|baix[oa]s?) (?:pocket pairs?|pairs?|parejas?|pares?)\b/g,"smallpairs")
    .replace(/\b(?:pocket pairs?|pairs?|pares?|parejas?) (?:baj[oa]s?|baix[oa]s?|pequen[oa]s?|small|low)\b/g,"smallpairs")
    .replace(/\b(?:pocket pair|pareja de mano|pares? de mao)\b/g,"pocket pairs")
    .replace(/\b(?:muestrame|buscame|quiero ver|me mostre|mostrar|ver|show me|find me|give me|selecciona|filtrar|filtra|traz|mostra|liste|me ensinas) (?:todas? |all )?(?:mis |as |las |my |minhas |meus )?(?=maos?\b|hands?\b|manos?\b)/g,"")
    .replace(/\b(?:em que|en que|nas quais|in which|where|when|onde|cuando|quando)\b/g,"donde")
    .replace(/\b(?:yo|eu|i|my|minhas?|meus?|mis|mi|manos?|hands?|maos?)\b/g," ")
    .replace(/\s+/g," ").trim()
    .replace(/\b(?:paguei|call|pague|fold|raise|aposte|bet|check|limp|3bet|4bet|shove|defendi|cold call|check-raise|donk|cbet|overbet|check-call|probe|double barrel|triple barrel|doble barril|triple barril) (?:o|a|na|no|do|da) (?=(?:flop|turn|river|preflop|btn|bb|sb|co|hj|lj|utg|botao|cutoff|big blind|small blind)\b)/g,m=>m.slice(0,m.lastIndexOf(" ",m.length-2)+1))
    .replace(/\b(?:no|na|do|da) (?=spin\b)/g,(m,i)=>i?"":m)
    .replace(/\b(?:fiz|dei|hice|hago|meti|fazer|fazer um|made) (?:um |uma |un |una |a )?(?=(?:[345]bet|cbet|shove|limp|donk|iso|squeeze|call|fold|raise|bet|check|overbet|cold call|probe|allin|double barrel|triple barrel|doble barril|triple barril)\b)/g,"")
    .replace(/\b(?:fold|call|raise|cold call) (?:al |ao |a |de |to |pro |pra |para |contra |vs |versus |na |no |num |numa |ante )?(?:o |a |um |uma |un |una |the )?(?=[34]bet\b|cbet\b|shove\b|allin\b)/g,m=>m.startsWith("cold call")?"cold call ":m.split(" ")[0]+" ")
    .replace(/\b(?:me hicieron|me metieron|me dieron|me deram|recibi|enfrente|faced|got|levei|recebi) (?:a |un |una |um |uma )?([34]bet|check-raise|cbet(?: flop| turn)?) (?:y|and|e) (fold|call|raise)\b/g,"$2 vs $1")
    .replace(/\b(?:contra|against|versus|frente a|ante|vs\.?) (?:a |el |la |un |una |um |uma |the |o |os |as |los |las )?/g,"vs ")
    .replace(/\b(?:apertura|abertura|abrir|open)(?: raise|raise)?\b/g,"open")
    .replace(/\b(?:robo de (?:las )?ciegas|intento de robo|blind steal|steal(?:ing)? the blinds|roubo de (?:blinds|cegas)|roubei (?:os )?blinds)\b/g,"robo")
    .replace(/\b(?:iso raise|iso|aisle|aislar|isolei)(?: (?:a |al |do |de |over )?(?:un |um |a |the )?limpers?| do limp)\b/g,"iso raise")
    .replace(/\b(?:defensa (?:de )?|defense of |defesa (?:d[ao] )?|defended (?:the )?|defendi (?:la |a |o )?)(?=bb\b|sb\b)/g,"defendi ")
    .replace(/\b(?:desde|from|in|del|de|do|da|en|em|no|na) (?:la |el |o |a |the )?(?=(?:bb|sb|co|btn|mp1|mp2|ep|utg)\b)/g,(m,i,t)=>i===0 && m==="no "?m:"")
    .replace(/\b(?:in position|en posicion|em posicao|na posicao)\b/g,"ip")
    .replace(/\b(?:out of position|fuera de posicion|fora de posicao)\b/g,"oop")
    .replace(/\b(?:preflop )?([34]bet|limp|squeeze|rfi|open|iso raise|cold call) preflop\b/g,"$1")
    .replace(/\b(?:en |em |on |na |al )(?:el |the )?(?=flop\b|turn\b|river\b|preflop\b)/g,"")
    .replace(/\b(?:do |del |of the )?(?:pot|pote|bote|pozo)\b/g,(m,i,t)=>/(?:%|1\/3|2\/3) $/.test(t.slice(0,i))?"":m)
    .replace(/\s+/g," ").trim();
}


// Formas en tercera persona que ya tienen un significado propio para el jugador:
// «me pagaron» es que el rival pagó su apuesta, nunca un call suyo.
function terceraConocida(raw) {
  // Sin \b: «pagó» termina en una letra con tilde, que \b no reconoce.
  const r=texto=>new RegExp("(?<![\\p{L}\\d])"+texto+"(?![\\p{L}\\d])","gu");
  // Tiempos compuestos: «me han hecho 3bet», «me ha pagado», «me habían ganado» son la jugada del rival.
  const haber="me (?:ha|han|habia|había|habian|habían|haya|hayan|habra|habrá|habran|habrán|hubiera|hubieran|tinha|tinham|tem|têm|teem) ";
  raw=raw
    .replace(r(haber+"(?:pagado|igualado|calleado|pago)"),"me pagaron")
    .replace(r(haber+"(?:ganado|ganho)"),"me ganaron")
    .replace(r(haber+"(?:hecho|metido|dado|feito|dado)(?= (?:un |una |um |uma )?(?:3[ -]?bet|4[ -]?bet|5[ -]?bet|squeeze|check[ -]?raise|c[ -]?bet)(?![\\p{L}\\d]))"),"me hicieron")
    .replace(r(haber+"(?:resubido|subido|aumentado|raiseado)"),"me resubieron")
    .replace(r(haber+"(?:3[ -]?beteado|tribeteado)"),"me hicieron 3bet")
    .replace(r(haber+"(?:4[ -]?beteado)"),"me hicieron 4bet")
    .replace(r(haber+"(?:shoveado|pusheado|metido all[ -]?in)"),"vs shove");
  return raw
    .replace(r("me (?:fizeram|fizeram um|fizeram uma)(?= (?:3[ -]?bet|4[ -]?bet|squeeze|check[ -]?raise|c[ -]?bet)(?![\\p{L}\\d]))"),"me hicieron")
    .replace(r("me (?:pag[oó]|pagaron|pagaba|pagaban|igual[oó]|igualaron|callearon|calle[oó]|pagou|pagaram|deu call|deram call)"),"me pagaron")
    .replace(r("me (?:gan[oó]|ganaron|ganhou|ganharam)"),"me ganaron")
    .replace(r("me (?:hizo|dio|meti[oó]|deu|fez)(?= (?:un |una |um |uma )?(?:3[ -]?bet|4[ -]?bet|check[ -]?raise|c[ -]?bet)(?![\\p{L}\\d]))"),"me hicieron")
    .replace(r("me (?:3[ -]?bete[oó]|3[ -]?betearon|tribete[oó]|tribetearon|3[ -]?betaram|3[ -]?betou)"),"me hicieron 3bet")
    .replace(r("me (?:4[ -]?bete[oó]|4[ -]?betearon|4[ -]?betaram|4[ -]?betou)"),"me hicieron 4bet")
    .replace(r("me (?:check[ -]?raise[oó]|check[ -]?raisearon)"),"me hicieron check-raise")
    .replace(r("me (?:shove[oó]|shovearon|pushe[oó]|pushearon|meti[oó] all[ -]?in|metieron all[ -]?in|shovou|shovaram|deu shove|deram shove)"),"vs shove")
    .replace(r("me (?:resubi[oó]|subi[oó]|raise[oó]|aumentou|aumentaram)"),"me resubieron");
}

// Lo que cambiaría quién hizo la jugada o si la hizo bloquea la búsqueda,
// aunque el resto de la frase se entienda. Devuelve el motivo y la palabra.
const excepcionesTercera=/(?<![\p{L}\d])(?:que (?:no|n[aã]o) (?:lleg[oó]|lig[oó]|entr[oó]|complet[oó]|bateu|entrou|fechou)|me (?:pagaron|ganaron|hicieron|resubieron|metieron|dieron|deram|subieron)|(?:me )?(?:lleg[oó]|vino|chegou|veio) limpi?[ao]|que (?:acabaron|terminaron|acabaram|terminaram|fueron|foram))(?![\p{L}\d])/gu;
const posicionSujeto="(?:bb|sb|btn|bu|button|boton|botón|botao|botão|co|cutoff|cut-off|cut off|hj|hijack|lj|lojack|utg|mp|ep|dealer|big blind|small blind|ciega grande|ciega chica|ciega pequeña|ciega pequena)";
// Palabras tras las que una posición con artículo es la del jugador («foldeé la BB», «completé la ciega chica»)
// o la resuelve otra regla («vs el botón»).
const antesPosicionPropia=new Set(`desde from en in on at as em no na do da de del of como out estando sentado playing played play
  jugando jugue jugar jogando joguei jogar defendi defend defended defending defendiendo defendendo defender defensa defesa
  was were am im i'm soy sou era fui estaba estava estuve estive being ser vs contra against versus ante frente
  fold folded folde foldee foldei foldeo complete completed completo complete completei check checked chequee chequei pase passei`.split(/\s+/));
// Palabras tras las que la posición abre una frase propia: es el sujeto.
const antesSujeto=new Set(`where when which that and y e que donde cuando onde quando hands manos maos mãos pots botes potes spots
  times veces vezes then luego depois after despues but pero mas while mientras enquanto if si se`.split(/\s+/));
function posicionArticulo(k) {
  const pos="(?:bb|sb|btn|bu|co|hj|lj|utg|mp|ep|boton|botao|button|dealer|cutoff|cut-off|hijack|lojack|ciega grande|ciega chica|ciega pequena|big blind|small blind)";
  const pt=idiomaFrase(k.split(" "))==="pt";
  const re=new RegExp("(?:^|\\s)(the|el|la|"+(pt?"o|a":"")+")\\s("+pos+")(?![\\p{L}\\d])","gu");
  for(const m of k.matchAll(re)) {
    const antes=k.slice(0,m.index+(m[0].startsWith(" ")?1:0)).trim().split(" ").filter(Boolean);
    const previa=antes.at(-1)||"";
    if(antesPosicionPropia.has(previa) || (previa==="out" ) || /^(?:estando|sentado)$/.test(antes.at(-2)||"")&&/^(?:en|no|na)$/.test(previa))continue;
    const despues=k.slice(m.index+m[0].length).trim().split(" ")[0]||"";
    // «the button open», «el botón y la BB»: un nombre, no un jugador que actúa.
    if(!previa || antesSujeto.has(previa)) {
      if(!despues || /^(?:and|y|e|or|o|ou|vs|contra|against|open|opens|rfi|steal|robo|defense|defensa|defesa|vs\.)$/.test(despues))continue;
      return {tipo:"tercera",palabra:m[1]+" "+m[2]+" "+despues};
    }
    return {tipo:"posicionRival",palabra:m[1]+" "+m[2]};
  }
  return null;
}

function bloqueoFrase(raw) {
  // Las excepciones se sustituyen por un separador para que no junten las palabras de alrededor.
  const t=raw.replace(/’/g,"'").replace(excepcionesTercera," ~ ");
  let m;
  // Verbos en tercera persona: pagó, apostó, subió, pagaron; pagou, apostou, perdeu, deram.
  if((m=t.match(/(?:^|[\s,.;¿¡(])([a-záéíóúñ0-9-]{2,}ó)(?=$|[\s,.;?!)])/u)))return {tipo:"tercera",palabra:m[1]};
  if((m=t.match(/\b([a-z0-9-]+(?:aron|ieron|aram|eram|iram))\b/)) && !/^(?:ieron)$/.test(m[1]))return {tipo:"tercera",palabra:m[1]};
  if((m=claveFrase(t).match(/\b(?!(?:ou|sou|estou|vou|dou|tou|you|thou|eu|meu|seu|teu|ceu|europeu|lieu)\b)([a-z0-9-]{3,}(?:ou|eu|iu))\b/)))return {tipo:"tercera",palabra:m[1]};
  if((m=claveFrase(t).match(/\b(subio|resubio|perdio|abrio|defendio|metio|recibio|salio|cubrio|hizo|fue|foi|fez|dio)\b/)))return {tipo:"tercera",palabra:m[1]};
  const k=claveFrase(t);
  // Una posición que actúa en tercera persona es el rival: «el BTN abre», «BB calls», «the CO raised».
  if((m=k.match(new RegExp("\\b"+posicionSujeto+" (calls|bets|raises|folds|checks|shoves|jams|opens|limps|[345]bets|cbets|squeezes|donks|leads|reraises|isos|paga|apuesta|sube|resube|abre|limpea|foldea|checkea|shovea|empuja|aposta|aumenta|folda|limpa|faz|hace)\\b"))))return {tipo:"tercera",palabra:m[0]};
  const pasado="(called|raised|reraised|re-raised|opened|limped|folded|checked|shoved|jammed|pushed|bet|3bet|4bet|squeezed|isolated|donked|led|check-raised|checkraised|c-?bet|completed|min-?raised|stole)";
  if((m=k.match(new RegExp("\\b(?:the|el|la|o|a) "+posicionSujeto+" "+pasado+"\\b"))))return {tipo:"tercera",palabra:m[0]};
  if((m=k.match(new RegExp("\\b"+posicionSujeto+" "+pasado+" .*\\b(?:i|me)\\b"))))return {tipo:"tercera",palabra:m[0].split(" ").slice(0,2).join(" ")};
  // El jugador como objeto: «3bet me», «shoved into me».
  if((m=k.match(/\b(?:[345]-?bet|raised|reraised|re-raised|shoved|jammed|pushed|called|check-raised|checkraised|squeezed|isolated|donked|led|bet|bets|c-?bet|fired|barreled|barrelled|fires|limped|limps) (?:into |on |at |to )?me\b|\b(?:into|on|at) me\b/)))return {tipo:"rival",palabra:m[0]};
  // «le hice 3bet al botón», «lost to the button», «3bet por el CO»: esa posición es la del rival.
  // Solo «me llegó limpia al botón» usa «al» para la posición del jugador.
  const kr=claveFrase(raw.replace(/(?:me )?(?:lleg[oó]|llega|vino|chegou) limpi?[ao] (?:al|a la|ao|no|na|en el|en la)/gu," ~ "));
  if((m=kr.match(/\b(al|a la|ao|to the|to|por el|por la|por|by the|by|para el|para la|para o|para a|pra|pro|contra el|contra la|contra o|against the|against|vs el|vs la|vs the|vs o) (bb|sb|btn|co|hj|lj|utg|mp|ep|boton|botao|button|dealer|cutoff|hijack|lojack|ciegas|blinds|ciega grande|ciega chica|ciega pequena|ciega pequena|big blind|small blind)\b/)) &&
     !/^(?:contra|against|vs)/.test(m[1]))
    return {tipo:"posicionRival",palabra:m[1]+" "+m[2]};
  // Una posición con artículo que no sigue a «desde», «from», «en», «in», «do»… no es la del jugador:
  // como sujeto («the button won», «el botón me pagó», «o cutoff ganhou») la jugada es del rival y no se busca;
  // como objeto («I called the button», «paguei o botão», «bet into the BB») se deja fuera.
  const sujetoRival=posicionArticulo(kr);
  if(sujetoRival)return sujetoRival;
  // «3bet vs BTN», «shove vs CO»: la otra posición es la del rival y no se sabe qué hizo; se deja fuera.
  if((m=k.match(/\b(?:[345]-?bet|squeeze|call|cold call|fold|shove|jam|push|iso|raise|limp|pague|paguei|foldee|foldei|resubi|called|folded|shoved|jammed) ((?:vs|contra|against|versus|ante) (?:el |la |the |o )?(?:bb|sb|btn|co|hj|lj|utg|mp|ep|boton|botao|button|cutoff|hijack|lojack))(?=$| (?!open|opens|rfi|apertura|aperturas|raise|subida|steal|robo|limp|limps|[345]-?bet|shove|all|jam|bet|cbet|c-bet|apuesta|aposta|vs|contra|y|and|e|o|or|ou)\S)/)))
    return {tipo:"posicionRival",palabra:m[1]};
  // «cold call open btn», «fold open co»: sin preposición no se sabe si abrió esa posición o si era la del jugador:
  // se deja fuera «open btn» y queda la jugada propia.
  // Con preposición sí: «del/do/de» es quien abrió y «desde/en/no/on/from» es la posición propia. La BB nunca abre.
  if((m=k.match(/\b(?:cold call|cold called|call|calls|called|calle|pague|paguei|iguale|flat|fold|folded|foldee|foldei|3bet|3bets|resubi|squeeze|jam|shove|shoved|jammed)(?: (?:de|a|an|un|una|um|uma|el|the|o|to|al|ao|the))? ((?:open|opens|rfi|apertura|abertura|raise|subida) (?:btn|bu|button|boton|botao|dealer|co|cutoff|cut-off|hj|hijack|lj|lojack|utg|mp|ep|sb|small blind|ciega chica|ciega pequena))\b(?! (?:open|opens|rfi|raise))/)))
    return {tipo:"posicionRival",palabra:m[1]};
  // «contra el robo del cutoff»: la posición del que roba es la del rival (el del botón ya tiene su lectura).
  if((m=k.match(/\b(?:vs|contra|against|versus|ante|frente a|facing) (?:un |una |el |la |a |an |the |o |um )?(?:robo|steal|roubo|intento de robo|steal attempt|tentativa de roubo) ((?:de la|del|de|do|da|from the|from|by the|by|desde la|desde el|desde) (?:sb|co|hj|lj|utg|mp|ep|cutoff|hijack|lojack|small blind|ciega chica|ciega pequena))\b/)))
    return {tipo:"posicionRival",palabra:m[1]};
  // «sem 3bet do botão», «without a 3bet from the button»: no se sabe de quién sería esa jugada.
  if((m=k.match(/\b(?:sin|sem|without|no) (?:un |una |um |uma |a |an )?(?:[345]-?bet|squeeze|shove|jam|push|all[ -]?in|raise|subida|open|apertura|c-?bet|donk|overbet|limp) (de la|del|de|do|da|from the|from|by the|by) (bb|sb|btn|co|hj|lj|utg|mp|ep|boton|botao|button|cutoff|hijack|lojack|ciega grande|ciega chica|ciega pequena|big blind|small blind)\b/)))
    return {tipo:"posicionRival",palabra:m[1]+" "+m[2]};
  // «3bet the button», «raised the cutoff»: la posición es el objeto de la jugada.
  if((m=kr.match(/\b(?:[345]-?bet(?:ted)?|raised|reraised|re-raised|squeezed|isolated|iso'd|attacked|bluffed|shoved on|jammed on|c-?bet) (the) (button|cutoff|hijack|lojack|big blind|small blind|bb|sb|btn|co|hj|lj|utg|dealer)\b/)))
    return {tipo:"posicionRival",palabra:m[1]+" "+m[2]};
  // La acción del rival desde su posición: «pagué un 3bet del CO», «fold vs shove de la SB».
  // Si el jugador respondió a esa acción, la posición es la del rival, no la suya.
  if((m=k.match(/\b(?:[345]-?bet|squeeze|shove|jam|push|all[ -]?in|resubida|c-?bet|donk|overbet) (de la|del|de|do|da|from the|from|by the|by|por el|por la|por) (bb|sb|btn|co|hj|lj|utg|mp|ep|boton|botao|button|cutoff|ciega grande|ciega chica|ciega pequena|big blind|small blind)\b/)) &&
     /\b(?:pague|paguei|called|call|iguale|fold|foldee|foldei|folded|me tire|desisti|larguei|vs|contra|ante|frente a|enfrente|faced|facing|recibi|recebi|levei|me hicieron|me metieron|me dieron|me deram)\b/.test(k))
    return {tipo:"posicionRival",palabra:m[1]+" "+m[2]};
  // «me hicieron 3bet desde la ciega grande», «got 3bet from the BB»: quien recibe la jugada es el jugador,
  // así que la posición nombrada es la del rival.
  if((m=claveFrase(raw).match(/\b(?:me hicieron|me metieron|me dieron|me deram|me resubieron|me subieron|got|get|levei|tomei|recebi|recibi|faced|facing|enfrente|vs) (?:un |una |a |an |um |uma )?(?:[345]-?bet|squeeze|shove|jam|push|all[ -]?in|raise|resubida|check-?raise|c-?bet|donk|overbet)(?:ed|d)? (desde la|desde el|desde|from the|from|do|da|del|de la|de) (bb|sb|btn|co|hj|lj|utg|mp|ep|boton|botao|button|cutoff|ciega grande|ciega chica|ciega pequena|ciega pequena|big blind|small blind)\b/)))
    return {tipo:"posicionRival",palabra:m[1]+" "+m[2]};
  return null;
}

// Vocabulario que generaliza: números escritos, stacks en palabras y grupos de manos.
// Criterio de stacks (GLOSARIO.md): poca ficha = 20 bb o menos, muy corto = 10 bb o
// menos, deep o profundo = 100 bb o más, siempre con el stack inicial de la mano.
const numerosFrase={cinco:5,seis:6,siete:7,ocho:8,nueve:9,diez:10,once:11,doce:12,trece:13,catorce:14,quince:15,veinte:20,veinticinco:25,treinta:30,cuarenta:40,cincuenta:50,sesenta:60,setenta:70,ochenta:80,noventa:90,cien:100,
  five:5,six:6,seven:7,eight:8,nine:9,ten:10,eleven:11,twelve:12,fifteen:15,twenty:20,thirty:30,forty:40,fifty:50,sixty:60,hundred:100,
  dez:10,onze:11,doze:12,quinze:15,vinte:20,trinta:30,quarenta:40,cinquenta:50,cem:100};
function vocabularioAmplio(s) {
  return s
    .replace(/\b(?:pre[ -]flop|pre-?flop)\b/g,"preflop")
    .replace(/\b(?:(?:in|on|en|em|across) )?(?:all |todas )?(?:the |las |as |nas )?(tres|three|3) (calles|streets|ruas)\b/g,"tres calles")
    .replace(/'s\b/g,"")
    .replace(/\bpaid(?: off)?\b/g,"called")
    // «no» portugués ante un nombre de poker es «en el», nunca una negación.
    .replace(/\bno (?=(?:flop|turn|river|preflop|botao|button|btn|bb|sb|big blind|small blind|co|cutoff|hj|hijack|lj|lojack|utg|spins?|torneios?|cash|ggpoker|gg|pokerstars|pote|meu|minha|heads[ -]?up)\b)/g,"")
    // En una frase portuguesa, «no all-in», «no 3bet», «no showdown» también son «en el».
    .replace(/\bno (?=(?:all[ -]?in|allin|shove|[345][ -]?bet|squeeze|open|raise|limp|showdown|call|check|bote|potes?|spot|torneio)\b)/g,(m,i,t)=>/\b(?:maos|mao|ganhei|paguei|dei|fiz|apostei|foldei|larguei|desisti|aumentei|joguei|tinha|tive|em|com|voce|meus|minhas|perdi no|subi no|fui no|entrei no)\b/.test(t)?"":m)
    // Botes grandes: «botes de +100bb», «pots over 150bb», «pote grande 100bb+». Bote mínimo, nunca stack.
    .replace(/\b(?:(?:big|large|huge|grandes?) )?(?:pots?|botes?|potes?|pozos?)(?: (?:grandes?|big|large|enormes?))? (?:de |of )?\+ ?(\d+) ?bb\b/g,"bote minimo de $1bb")
    .replace(/\b(?:(?:big|large|huge|grandes?) )?(?:pots?|botes?|potes?|pozos?)(?: (?:grandes?|big|large|enormes?))? (?:de |of )?(\d+) ?bb ?(?:\+|or more|o mas|ou mais|or bigger|y mas|e mais|or larger)/g,"bote minimo de $1bb")
    // «apuesta de 30bb en el river»: importe exacto de la apuesta.
    .replace(/\b(?:una |un |a |uma |um )?(?:apuesta|aposta|bet) (?:de |of )(\d+) ?bb (?=(?:en|on|no|na) (?:el |the |o )?(?:flop|turn|river)\b)/g,"aposte $1bb ")
    // «100bb de stack», «stack of 40bb»: stack inicial.
    .replace(/\b(\d+) ?bb (?:de stack|of stack|stack|efectivos?|efetivos?|effective)\b/g,"stack de $1bb")
    .replace(/\b(?:con |with |com )?(?:\d+ ?bb de )?(?:stack|pila) (?:de |of )(\d+) ?bb\b/g,"stack de $1bb")
    .replace(/\b(?:got|get|was|were|levei|tomei|recebi|recibi|me (?:deram|dieron)) (?:a |an |um |uma |un |una )?(3|4)[ -]?bet(?:ted)?\b/g,"vs $1bet")
    .replace(/\b(?:got|was|were|levei|tomei) (?:shoved on|jammed on|um shove|shove)\b/g,"vs shove")
    .replace(/\b(lost|perdi|losing) (?:to|against|contra|para|vs) (?:a |an |un |um |uma |una |the |el |o )?((?:flop |turn |river )?(?:shove|jam|all[ -]?in|push|overbet|check[ -]?raise|[34][ -]?bet)(?: (?:on |en |no |the |el |o )*(?:flop|turn|river))?)\b/g,"$1 vs $2")
    .replace(/\b(?:3|tres)[ -]?betad[oa]s\b/g,"3beteados")
    .replace(/\bas (?:the |a |el |la |o )?(?=(?:bb|sb|btn|button|big blind|small blind|co|cutoff|hj|hijack|lj|utg|dealer)\b)/g,"")
    .replace(/\b(sin oposicion|uncontested|sem oposicao|sem resistencia)\b/g,"sinoposicion")
    .replace(new RegExp("\\b("+Object.keys(numerosFrase).join("|")+") (?=(?:ciegas|blinds|big blinds|bbs?|grandes ciegas|ciegas grandes)\\b)","g"),(_,n)=>numerosFrase[n]+" ")
    .replace(/\b(?:(?:con |with |com )?(?:muy (?:corto|poca ficha|pocas fichas|poco stack)|very short(?:[ -]?stack(?:ed)?)?|super short|muito curto|pouquissimas fichas)|push[ \/-]?(?:or[ \/-]?)?fold|push[ \/-]?(?:ou[ \/-]?|o[ \/-]?)?fold)\b/g,"con 10bb o menos")
    .replace(/\b(?:con |with |com )?(?:poca ficha|pocas fichas|poco stack|stack corto|corto de fichas|short[ -]?stack(?:ed)?|short stacked|low stack|stack bajo|stack baixo|pouca ficha|poucas fichas|stack curto|curto de fichas)\b/g,"con 20bb o menos")
    .replace(/\b(?:con |with |com )?(?:deep[ -]?stack(?:ed|s)?|deep(?! run)|stacks? profundos?|stack fundo|stacks? fundos?|mucho stack|muito stack|muchas fichas|muitas fichas)\b/g,"con 100bb o mas")
    .replace(/\b(?:suited (?:aces|ases|ace|as)|any suited ace|aces suited|ases suited|ases del mismo palo|ases con palo|ax suited|a ?x ?s|ases do mesmo naipe|as suited|ases suiteds?)\b/g,"suitedaces")
    // «A suited» es un as suited; «a suited connector» lleva artículo y no es un as.
    .replace(/(^|\b(?:con|with|com) )a suited(?= (?:hands|manos|maos|from|in|on|desde|en|no|na|do|da|ip|oop|y|and|e|que|that|where|donde|onde)\b|$)/g,"$1suitedaces")
    .replace(/\b(?:suited broadways?|broadways? suited|broadways? del mismo palo|broadways? do mesmo naipe)\b/g,"suitedbroadways")
    .replace(/\b(?:broadways?|manos broadway|maos broadway|broadway hands|cartas broadway)\b/g,"broadways")
    .replace(/\b(?:suited connectors?|connectors? suited|conectores? (?:suited|del mismo palo|do mesmo naipe)|conectadas? (?:suited|del mismo palo|do mesmo naipe))\b/g,"suitedconnectors")
    .replace(/\b(?:connectors?|conectores|conectadas)\b/g,"connectors")
    // «22-66 pocket pairs»: el rango ya dice las parejas.
    .replace(/\b(\d\d) ?- ?(\d\d) (?:pocket pairs|parejas|pares(?: de mano)?|pairs)\b/g,"$1-$2")
    .replace(/\b(?:pocket pairs|parejas|pares(?: de mano)?|pairs) (?:de |from )?(\d\d) ?(?:-|a|to|ate) ?(\d\d)\b/g,"$1-$2")
    // «defensa bb vs co», «bb defend vs btn»: la BB es la del jugador y la otra posición abrió.
    // (Contra el BTN ya hay una lectura propia: «defensa de BB contra BTN».)
    .replace(/\b(?:(?:defensa (?:de )?(?:la )?|defendi (?:la |a |o )?|defended (?:the )?|defend(?:ing)? (?:the )?)(?:bb|big blind|ciega grande)|bb (?:defen[sc]e|defend|defensa)) (?:vs|contra|against|versus) (?:el |la |the |o )?(?=(?:sb|co|hj|lj|utg|mp|ep|cutoff|hijack)\b)/g,"defensa de bb vs open de ")
    // «doble barril turn river»: apuestas en turn y river.
    .replace(/\b(?:doble barril|double[ -]barrel(?:ed|led)?|double barril) (?:en |on |no )?(?:el |the |o )?turn (?:y |and |e )?(?:en |on |no )?(?:el |the |o )?river\b/g,"bet turn bet river")
    .replace(/\b(?:small|low|baby|little) (?:pocket )?pairs?\b|\b(?:pocket )?pairs? (?:small|low)\b|\b(?:parejas?|pares|par|parejitas?) (?:chicas?|chicos?|bajas?|bajos?|pequen[oa]s?|baix[oa]s?)\b|\b(?:pequen[oa]s|baix[oa]s|chic[oa]s) (?:parejas|pares)\b/g,"smallpairs")
    .replace(/\b(?:medium|middle|mid) (?:pocket )?pairs?\b|\b(?:parejas?|pares|par) (?:medias?|medios?|medianas?|medianos?|intermedi[oa]s?)\b/g,"midpairs")
    .replace(/\b(?:big|high|large) (?:pocket )?pairs\b|\b(?:parejas|pares) (?:altas|altos|grandes)\b|\bpareja alta\b|\b(?:grandes|altas|altos) (?:parejas|pares)\b/g,"bigpairs")
    .replace(/\b(?:shipped|shipping|ship(?:ped)? it|jammed it|got it (?:all )?in|get it (?:all )?in)\b/g,"allin")
    .replace(/\b(?:(?:3|tres|three)[ -]?bets|3-?betting|3betted|3-betted|3bete(?:aba|ando|ados?|adas?)|3betie|tribetie)\b/g,"3bet")
    .replace(/\b(?:c-?bets|c-?betting|c-?betted|cbetie|cbeteando)\b/g,"cbet")
    .replace(/\b(?:fired|dispare|disparei|barreled|barrelled) (?:(?:on |en |no |the |el |o )*)(?=flop\b|turn\b|river\b)/g,"bet ")
    .replace(/\b(?:peeled|peel)(?: (?:the |el |o )?(?=flop\b|turn\b|river\b))?/g,"call ")
    .replace(/\b(?:flopee|flopie|flopped|flopei|floppei)(?: (?:un |una |a |um |uma |el |the |o ))?(?: )?(set|color|flush|top pair|overpair|segundo par|second pair)\b/g,"$1 flop")
    .replace(/\b(?:players|jogadores)\b/g,(m,i,t)=>/\d *$/.test(t.slice(0,i))?"jugadores":m)
    .replace(/\b(?:subi|raised|aumentei|raise)\b(?=.*\b(?:vs 3bet|me hicieron 3bet)\b)/g,"abri")
    .replace(/\b(?:set[ -]?mining|minar (?:un )?sets?|minando sets?|jugar (?:a|por) (?:un )?set|pagar por (?:un )?set|jogar (?:pelo|por|para) set|ir atras de set)\b/g,"§setmining");
}

// Gramática local y acotada. Si sobran palabras, no aplicar una búsqueda parcial.
// Formas que cambian quién actúa, el sentido o la cantidad. Se resuelven antes de todo lo demás.
function direccionFrase(raw) {
  const pos="(?:bb|sb|btn|co|hj|lj|utg|mp|ep|boton|botón|botao|botão|button|dealer|cutoff|cut-off|hijack|lojack|ciega grande|ciega chica|ciega pequeña|ciega pequena|big blind|small blind)";
  return raw
    // «the pot was 3bet», «el bote fue 3beteado»: un bote 3beteado, no un 3bet al jugador.
    .replace(/(?<![\p{L}\d])(?:(?:the|el|o|um|un|a) )?(?:pots?|botes?|potes?|pozos?) (?:(?:that|which|where|que|donde|onde|em que) )?(?:was|were|got|is|are|fue|fueron|era|eran|foi|foram|fica|ha sido|han sido|has been|have been) ([345])[ -]?bet(?:eados?|ados?|ted|ed)?(?![\p{L}\d])/gu,"$1bet pot")
    // «contra un steal desde el botón», «vs a steal from the button»: el botón es el que roba, no la posición propia.
    // (Las otras posiciones quedan fuera con su aviso en bloqueoFrase.)
    .replace(new RegExp("(?<![\\p{L}\\d])((?:vs|contra|against|versus|frente a|facing|ante|al|a)(?: (?:a|an|un|una|el|the|o|um|uma))? (?:robo|steal|roubo|intento de robo|steal attempt|tentativa de roubo)) (?:desde|from|by) (?:the |el |o )?(btn|bu|button|boton|botón|botao|botão|dealer)(?![\\p{L}\\d])","gu"),"$1 del $2")
    // «defended the BB from a button steal», «vs the cutoff's steal»: la posición de delante del robo es la del que roba.
    .replace(new RegExp("(?<![\\p{L}\\d])(?:from|against|vs|versus|contra|facing|ante)(?: (?:the|a|an|el|un|o|um))? ("+pos+")(?:'s)? (steal|robo|roubo)(?![\\p{L}\\d])","gu"),"vs $1 $2")
    // «defendí la BB del robo del botón»: defenderse del robo.
    .replace(/(?<![\p{L}\d])(bb|big blind|ciega grande|ciega grand) (?:del|de un|de|from the|from a|from|do|da|de um) (steal|robo|roubo)(?![\p{L}\d])/gu,"$1 vs $2")
    // «3bet al robo del botón», «pagué el robo», «fold to a steal»: el robo es del rival; nunca un robo propio.
    .replace(/(?<![\p{L}\d])(3-?bet(?:ted)?|call(?:ed)?|fold(?:ed)?|defend(?:ed|i|í)?|pagu[eé]|paguei|igual[eé]|resub[ií]|squeez(?:e|ed)|jam(?:med)?|shove[d]?|foldee|foldeé|foldei)(?: (?:to the|to a|to an|to|al|ao|à|a la|a un|a una|a|the|an|el|un|una|o|um|uma))? (steal attempt|steal|robo|roubo|intento de robo|tentativa de roubo)(?![\p{L}\d])/gu,"$1 vs $2")
    // «3bet the button steal», «pagué el robo del cutoff»: el robo es del rival; nunca un robo propio.
    .replace(new RegExp("(?<![\\p{L}\\d])(3-?bet(?:ted)?|call(?:ed)?|fold(?:ed)?|defend(?:ed|i|í)?|pagu[eé]|paguei|igual[eé]|resub[ií]|squeez(?:e|ed)|jam(?:med)?|shove[d]?|foldee|foldeé|foldei)(?: (?:to the|to|al|ao|the|a|an|el|un|o|um))? ("+pos+")(?:'s)? (steal|robo|roubo)(?![\\p{L}\\d])","gu"),"$1 vs $2 $3")
    // «jammed at the river», «fired at me»: «at» es una preposición, no la mano AT.
    .replace(/(?<![\p{L}\d])at (?=(?:the|a|an|my|his|her|their|it|him|them|us|that|this|any|some|once|first|last|all|position|flop|turn|river|preflop|bb|sb|btn|co|utg|hj|lj|mp|ep|button|cutoff|hijack|lojack|dealer|small|big|stakes?|nl\d*|\d)(?![\p{L}\d]))/gu,"")
    .replace(/(?<![\p{L}\d])w\/o(?![\p{L}\d])/gu,"without")
    .replace(/(?<![\p{L}\d])w\/(?=\s|$)/gu,"with")
    // «abrí a 2.5bb», «subi pra 2,5bb», «opened to 2.5bb»: tamaño de la subida, nunca stack.
    .replace(/(?<![\p{L}\d])(abr[ií]|abro|opened|open|abri)(?: (?:un |una |um |uma )?(?:raise|open))? (?:a|to|para|pra) (\d+)[.,](\d{1,2}) ?(?:bb|x|ciegas|blinds)(?![\p{L}\d])/gu,"open $2.$3x")
    .replace(/(?<![\p{L}\d])(sub[ií]|raised|raise|aumentei|aument[eé]) (?:a|to|para|pra) (\d+)[.,](\d{1,2}) ?(?:bb|x)(?![\p{L}\d])/gu,"raise $2.$3x")
    // Todo el stack dicho con palabras.
    .replace(/(?<![\p{L}\d])(?:emp[uú]j[eé] todo|empurrei tudo|pushed it all)(?![\p{L}\d])/gu,"shove")
    .replace(/(?<![\p{L}\d])(?:apost[eé] todo|apostei tudo|puse todo|met[ií] todo|meti tudo|me la jugu[eé]|me la juego|lo arriesgu[eé] todo|fui con todo|joguei tudo|bet it all|put it all in|put it all|went with everything|risked it all)(?![\p{L}\d])/gu,"allin")
    // «everyone folded to me»: los demás se retiraron y el jugador habla primero.
    .replace(/(?<![\p{L}\d])(?:(?:everyone|everybody|it|all) )?(?:folded|was folded|folds) to me(?: (?:in|on) (?:the )?)?/gu,"me llegó limpia ")
    // «foram pagos», «got called»: el rival pagó la apuesta del jugador.
    .replace(/(?<![\p{L}\d])(?:que )?(?:foram|foi|fueron|fue) (?:pag[oa]s?|pagad[oa]s?|callad[oa]s?|chamad[oa]s?)(?![\p{L}\d])/gu," que me pagaron")
    .replace(/(?<![\p{L}\d])(?:that |which )?(?:got|were|was|get) called(?![\p{L}\d])/gu," que me pagaron")
    // «jam over a 3bet», «shove sobre un 3bet», «shove em cima do 3bet»: responde al 3bet con un 4bet all-in.
    .replace(/(?<![\p{L}\d])(?:jam(?:med|mei|e[eé])?|shov(?:e|ed|ee|eé|ei)|push(?:ed)?|all[ -]?in|(?:hice|dei|fiz|meti) (?:un |um )?(?:shove|jam|push|all[ -]?in)) (?:over|sobre|encima de|por encima de|em cima d[eoa]|por cima d[eoa]|on top of|over the top of|ov[eé]r) (?:a |an |un |una |um |uma |the |el |o |his |su |seu )?3[ -]?bet(?![\p{L}\d])/gu,"shove vs 3bet")
    .replace(/(?<![\p{L}\d])(?:4[ -]?bet(?:ted|e[eé]|ei)?|raised|resub[ií]|sub[ií]|re-?raised) (?:over|sobre|encima de|em cima d[eoa]|on top of) (?:a |an |un |una |um |uma |the |el |o |his |su |seu )?3[ -]?bet(?![\p{L}\d])/gu,"4bet")
    // «flat», «flatted», «dei flat»: pagar.
    .replace(/(?<![\p{L}\d])(?:dei |di |hice |fiz )?(?:un |um )?flat(?:ted|ed|ting|s|ee|eé|ei|eei)?(?: call(?:ed|s)?)?(?: (?:no|na|num|numa|en|al|ao|a|to|vs|contra))?(?![\p{L}\d])/gu,"call")
    // Una apertura pagada «desde la BB» o «from the button»: esa posición es la del jugador.
    .replace(new RegExp("(?<![\\p{L}\\d])(pagu[eé]|paguei|call(?:ed)?|iguale|igualé|cold call(?:ed)?|3[ -]?bet(?:ted)?|resub[ií]|fold(?:ed)?|folde[eé]|foldei)( (?:un |una |a |an |um |uma |el |the |o |la )?(?:open|apertura|raise|subida|rfi)) (?:desde|from|en|in|em|na|no|on) (?:la |el |o |a |the )?("+pos+")(?![\\p{L}\\d])","gu"),(_,v,_o,p)=>(/^(?:3|resub)/.test(v)?"3bet":/^fold/.test(v)?"fold preflop":"cold call")+" desde "+p);
}

// «river bets of 50bb or more», «botes de 100bb»: un tamaño de apuesta o de bote sin filtro exacto.
// Se deja fuera con su aviso; nunca se lee como stack.
function tamanoFrase(k) {
  // Lo que sí se filtra exacto: «apuesta de 30bb en el river» y los botes de «+100bb» o «100bb o más».
  const resto=k
    .replace(/\b(?:apuesta|aposta|bet) (?:de|of) \d+ ?bb (?=(?:en|on|no|na) (?:el |the |o )?(?:flop|turn|river)\b)/g," ")
    .replace(/\b(?:pots?|botes?|potes?|pozos?)(?: (?:grandes?|big|large|enormes?))? (?:de |of )?\+ ?\d+ ?bb\b/g," ")
    .replace(/\b(?:pots?|botes?|potes?|pozos?)(?: (?:grandes?|big|large|enormes?))? (?:de |of )?\d+ ?bb ?(?:\+|or more|o mas|ou mais|or bigger|y mas|e mais|or larger)/g," ")
    // «bote mínimo de 40bb», «pots of at least 25 blinds», «botes de 30 ciegas o más»; «botes de 50bb» a secas no es un mínimo.
    .replace(/\b(?:pots?|botes?|potes?|pozos?) (?:minimo de|minimum of|de al menos|of at least|with at least|at least|de pelo menos|com pelo menos|con al menos|desde) \d+ ?(?:bbs?|ciegas(?: grandes)?|grandes ciegas|big blinds|blinds|cegas)(?: ?\+| or more| o mas| ou mais)?(?![\p{L}\d])/gu," ")
    .replace(/\b(?:pots?|botes?|potes?|pozos?) (?:de |of )?\d+ ?(?:bbs?|ciegas(?: grandes)?|grandes ciegas|big blinds|blinds|cegas)(?: ?\+| or more| o mas| ou mais)(?![\p{L}\d])/gu," ");
  // Con «pote», «pot» o «bote» en la frase, un número sin «stack» es del bote: o es el mínimo de arriba o queda fuera.
  if(/\b(?:pots?|botes?|potes?|pozos?)\b/.test(resto) && !/\b(?:stacks?|efectiv[ao]s?|efetiv[ao]s?|effective|deep|profund[oa]s?|fundos?)\b/.test(k)){
    // Un rango («20-40bb») es la forma del stack, salvo pegado al bote («botes de 20-40bb»).
    const sinRango=resto.replace(/(?<!\b(?:pots?|botes?|potes?|pozos?) (?:(?:de|of|entre|between|from) )?)\b(?:(?:entre|between|from|de) )?\d+ ?(?:bb)? ?(?:-|a|to|y|and|e|ate) ?\d+ ?bb\b/g," ");
    const n=sinRango.match(/((?:(?:con|with|com) )?(?:(?:mas de|mais de|more than|menos de|less than|over|above|under|acima de|abaixo de|hasta|up to|ate|de|of|sobre|por|for|entre|between|from) )?\+? ?(?:\d+ ?(?:bb )?(?:-|a|to|y|and|e|ate) ?)?\d+(?:[.,]\d+)? ?(?:bbs?|ciegas(?: grandes)?|grandes ciegas|blinds|big blinds|cegas)(?: ?\+| or more| o mas| ou mais| or less| o menos| ou menos)?)(?![\p{L}\d])/u);
    if(n)return {tipo:"tamano",palabra:n[1].replace(/\+/g," ").replace(/ +/g," ").trim()};
  }
  // «jam for 30bb»: lo que se empujó; solo antes del flop coincide con el stack.
  let j=resto.match(/\b(?:jam(?:med)?|shove[ds]?|push(?:ed)?|all[ -]?in|went all[ -]?in|called off|call off) (for \d+(?:[.,]\d+)? ?(?:bb|big blinds|blinds))\b/);
  if(j)return {tipo:"tamano",palabra:j[1]};
  // «3bet de 9bb», «3bet to 10bb»: puede ser el tamaño o el stack; no se lee como ninguno de los dos.
  let m=resto.match(/\b(?:[345] ?-?bets?|squeezes?|resubi|resubida|4bets?) ((?:de|a|to|of|para|pra|por|for) \d+(?:[.,]\d+)? ?bb)\b/);
  if(m)return {tipo:"tamano",palabra:m[1]};
  // «botes de más de 100bb», «river bets of 50bb or more»: el filtro de bote es «desde» y no hay filtro de rango de apuesta.
  m=resto.match(/\b(?:bets?|apuestas?|apostas?|raises?|subidas?|aumentos?|opens?|aperturas?|pots?|botes?|potes?|pozos?|calls?|shoves?|jams?|overbets?)(?: (?:grandes?|big|large|del river|del turn|del flop|on the river|on the turn|on the flop))? ((?:de|of|over|above|acima de|mas de|mais de|more than|sobre|de mas de|de mais de|bigger than|larger than|mayores? (?:a|de)|maiores? (?:que|de)) \+?\d+ ?bb(?: ?\+| or more| o mas| ou mais| or bigger| y mas| e mais| or larger)?)/);
  // Con un bote se deja fuera también la palabra «botes»: sin su tamaño no dice nada.
  if(m)return {tipo:"tamano",palabra:(/^(?:pots?|botes?|potes?|pozos?)\b/.test(m[0])?m[0]:m[1]).replace(/\+/g," ").replace(/ +/g," ").trim()};
  // «heads up en el flop», «HU al turn», «pote heads-up»: un bote entre dos jugadores, no una mesa de 2.
  // No hay filtro para eso; solo «spin HU», «mesas heads-up» o «HU SNG» son la mesa.
  const hu="(?:heads?[ -]?ups?|hu)";
  const bote="(?:pots?|botes?|potes?|pozos?)";
  const calle="(?:(?:en el |en la |en |al |a la |on the |on |in the |in |at the |at |to the |to |no |na |ao |a |el |the |o )?(?:flop|turn|river|postflop|post-flop|pos-flop|pós-flop|showdown))";
  // Se deja fuera solo «heads up»: el bote («3bet pot») y la calle siguen con lo suyo, y un bote que sobra queda en «No entendí».
  m=resto.match(new RegExp("(?<=\\b"+bote+" (?:(?:de|en|em|in|of) )?)("+hu+")\\b|\\b("+hu+")(?= (?:(?:[345] ?-?bet|limped|raised|srp|single raised|multiway) )?(?:"+bote+"|"+calle+")\\b)|(?<=\\b(?:flop|turn|river) )("+hu+")\\b"));
  if(m)return {tipo:"tamano",palabra:m[1]||m[2]||m[3]};
  // «cbet heads up», «HU en 3bet pots»: con una jugada después del preflop o un bote, sin nombrar el juego, es el bote.
  const juego=/\b(?:spins?|sngs?|sit (?:and|n|&) go|mesas?|tables?|torneos?|torneios?|tournaments?|mtts?|cash|games?|juegos?|jogos?|partidas?|matches|match|\d+ ?max)\b/;
  const jugada=/\b(?:pots?|botes?|potes?|pozos?|c-?bets?|cbete\w*|donk\w*|probe\w*|check[ -]?rai\w*|xr|barrel\w*|barril\w*|bets?|betei|apuest\w*|apost\w*|aposte|all[ -]?in|shove\w*|jam\w*|push\w*|flop|turn|river|postflop|post-flop|showdown|aggressor|agresor|agressor)\b/;
  if(!juego.test(resto) && jugada.test(resto) && (m=resto.match(new RegExp("\\b("+hu+")\\b"))))return {tipo:"tamano",palabra:m[1]};
  // «defensa de BB vs minraise»: el tamaño de la apertura del rival no se filtra; la defensa sí.
  const d=k.match(/\b(?:(?:defend(?:i|ed|ing|er)?|defensa|defesa|defense) (?:de |of |da |do )?(?:la |the |a |o )?(?:bb|big blind|ciega grande)|(?:bb|big blind) (?:defend|defense|defensa|defesa)) ((?:vs|contra|against|frente a) (?:a |an |un |una |um |uma |el |the |o )?(?:min-?raises?|min raises?|minimos?|small opens?|2x opens?))\b/);
  return d ? {tipo:"tamano",palabra:d[1]} : null;
}

function normalizarConsulta(texto, aviso) {
  if (texto.length > 180) return null;
  const raw=terceraConocida(direccionFrase(texto.toLowerCase().replace(/(\d+)[.,](\d{1,2})x\b/g,"$1.$2x")));
  if (/\d[.,]\d/.test(raw.replace(/\b\d+\.\d{1,2}x\b/g,"")))return null;
  const bloqueo=bloqueoFrase(raw)||tamanoFrase(claveFrase(raw));
  if(bloqueo){aviso.bloqueo=bloqueo;return null;}
  let s=vocabularioAmplio(claveFrase(raw));
  // En portugués la negación es «não»: «no» siempre es «en el» («perdi no river», «no all-in»).
  if(aviso.pt||idiomaFrase(s.split(" "))==="pt")s=s.replace(/\bno\b/g," ").replace(/ +/g," ").trim();
  s=s
    .replace(/\b(?:hice|meti|hicimos|fiz) (?:un )?3[ -]?bet (pot|bote)\b/g,"3bet 3bet pot")
    .replace(/\b(?:enfrente|recibi) (?:una |la )?apuesta\b/g,"faced a bet")
    .replace(/\b(?:hicimos|hiciste|hizo|hice|fizemos|fez|fiz|dei|made) (?:un |una |a |um |uma )?(?=(?:flop |turn |river )?(?:[345][ -]?bet|c[ -]?bet|donk|probe|bet|fold|raise|call|limp|check|squeeze|iso|overbet|shove)\b)/g,(m,i,t)=>/^no (?:btn|sb|bb|co) $/.test(t.slice(0,i))?m:"")
    .replace(/\b(?:joguei|jugamos|jugaste|jugadas?|played|jogadas?) (?=desde |from |do |da |na |no |em |com |con |en |with )/g,"")
    .replace(/\b(?:apuestas?|apostas?) (?:del |do |de )?(?=en |em |no |na |flop|turn|river|un tercio|um terco|dos tercios|dois tercos)/g,"bet ")
    .replace(/\b(?:un tercio|um terco|a third|one third)(?: de| do| del| of the)? (?:bote|pozo|pote|pot)\b/g,"1/3")
    .replace(/\b(?:dos tercios|dois tercos|two thirds)(?: de| do| del| of the)? (?:bote|pozo|pote|pot)\b/g,"2/3")
    .replace(/\b(?:tres cuartos|tres quartos|three quarters)(?: de| do| del| of the)? (?:bote|pozo|pote|pot)\b/g,"75%")
    .replace(/\b(?:un cuarto|um quarto|a quarter)(?: de| do| del| of the)? (?:bote|pozo|pote|pot)\b/g,"25%")
    .replace(/\b(?:apuestas?|apostas?|bets?) (?:de |del |do )?(?=(?:\d+%|[12]\/3) )/g,"bet ")
    .replace(/\b(?:suited connectors|conectores del mismo palo|conectores suited|conectores do mesmo naipe)\b/g,"suitedconnectors")
    .replace(/\b(?:big|high|large|alt[oa]s?|grand(?:e|es)) (?:pocket pairs?|parejas?|pares?)\b|\b(?:pocket pairs?|parejas?|pares?) (?:alt[oa]s?|grandes?)\b/g,"bigpairs")
    .replace(/\b(?:middle|medium|medi[oa]s?) (?:pocket pairs?|parejas?|pares?)\b|\b(?:pocket pairs?|parejas?|pares?) medi[oa]s?\b/g,"midpairs")
    .replace(/\b(?:deu|dei|fiz) (?:um |uma )?(?:all-in|all in)\b/g,"allin")
    .replace(/\b(?:de|da|do) (?:early position|posicao inicial|posicion temprana)\b/g,"ep")
    .replace(/\b(?:my|mis|meus) (?:winning|ganadoras|ganadas|ganhos) (?:pots|botes|potes|pozos)\b/g,"won")
    .replace(/\b(?:pots?|botes?|pozos?|potes?) (won|lost|ganad[oa]s?|perdid[oa]s?|ganhos?)\b/g,"$1")
    .replace(/\b(?:blinds?|big blinds?|ciegas? grandes?|ciegas|bbs) (?:or less|o menos|ou menos)\b/g,"bb o menos")
    .replace(/\b(?:desde el|en el|from the|on the|no|do|de) (?:cut off|cut-off|cutoff)\b/g,(m,i)=>i===0&&m.startsWith("no ")?m:"co")
    .replace(/\b(?:muestra|mostrame|show|mostre|mostrar|busca|buscar|find|traeme|filtrar|ver|give me|quiero ver) (?:todas |all |todas as )?(?:mis |my |as |minhas |las )?(?:manos|maos|hands)\b/g,"")
    .replace(/\b(?:call|called|paguei|pague|igualei|foldei|foldee|fold|folded) (?:a |o |the |el )?(?:all in|all-in|allin|shove|jam|push)\b/g,m=>m.startsWith("fol")?"fold shove":"call shove")
    .replace(/\b(?:tribet|three bet|three-bet|tres bet|tres-bet) (?=from|no |de |desde|na |em |con |com |preflop)/g,"3bet ")
    .replace(/\b(?:shovei|shovee|shoved|jammed|pushei|pushee) (?:com|with|con) (?=\d)/g,"shove con ")
    .replace(/\b(?:pre flop|antes del flop|antes do flop|before the flop)\b/g,"preflop")
    .replace(/\b(?:a |un |um )?(?:third|tercio|terco)(?= (?:en |em |no |on |na )?(?:el |the )?(?:flop|turn|river)\b)/g,"1/3")
    .replace(/\b(?:c-bet|cbet|bet|apuesta|aposta) (?:del |do |de )(?=[12]\/3)/g,m=>m.split(" ")[0]+" ")
    .replace(/\b(?:no|na) (?:turno|quarta carta)\b/g,"turn")
    .replace(/^no (bb|btn|sb|co|hj|utg) (?=dei |fiz |paguei |foldei |limpei )/,"$1 ")
    .replace(/\b(?:allin|shove) no (?=flop|turn|river|preflop)/g,m=>m.split(" ")[0]+" ")
    .replace(/\b(?:fui|me fui|went) (?:de )?all[ -]?in no (?=flop|turn|river|preflop)/g,"allin ")
    .replace(/\bme ganaron\b/g,"lost showdown")
    .replace(/\b(?:no maximo|como mucho) (?=\d+ *bb)/g,"hasta ")
    .replace(/\b(?:re[ -]?subidas?|reraises?|re-raises?)\b/g,"3bet")
    .replace(/\b(?:preflop raise first in|raise first in|opened|opening|abri|abriu|abriamos|abrimos|abriendo|abri en first in)\b/g,"open")
    .replace(/\b(?:jogos?|partidas?) (?:a dinheiro|cash)\b/g,"cash")
    .replace(/\b(?:without (?:a |the )?showdown|sin (?:ir |llegar )?al showdown|sem (?:ir |chegar )?ao showdown|sem o showdown|without going to showdown|sin llegar a showdown)\b/g,"sin showdown")
    .replace(/\b(?:hice|meti|fiz|dei|made) (?:una |uma |a )?(?=apuesta|aposta|bet\b)/g,"")
    .replace(/\b(?:pague|iguale|paguei|called|call) (?:una |uma |a |the |la |aquela )?(?:apuesta|aposta|bet) (?=(?:(?:on |en |no |na |the |el )*(?:flop|turn|river))\b)/g,"call ")
    .replace(/\b(?:checkeaste|chequeaste|chequeamos|checkeamos)\b/g,"check")
    .replace(/\b(?:all[ -]in|shove) (?:que pague|que paguei|i called)\b/g,"call shove")
    .replace(/\b(?:small|little|low) pockets\b/g,"smallpairs")
    .replace(/\b(?:missed|busted) (?:my |the |a )?flush draws?\b/g,"missed flush draw")
    .replace(/\b(?:heads up|heads-up|hu) (?=no spin|em spin|en spin|spin)/g,"2max ")
    .replace(/\b(?:fold(?:ed)?|foldee|foldei) (?:to|ante|contra|a|vs|al) (?:un |a |el |the )?(?=(?:(?:river|turn|flop|preflop) )?(?:c[ -]?bet|continuation bet)\b)/g,"fold ")
    .replace(/\b(?:apuesta|aposta|bet|cbet|c-bet) (?:del |do |de )(?=\d+%|[12]\/3)/g,m=>m.split(" ")[0]+" ")
    .replace(/\bme (?:tire|mande) all[ -]?in\b/g,"shove")
    .replace(/\bmeti all[ -]?in\b/g,"allin")
    .replace(/\b(?:me hicieron|me dieron|me deram|got|was) (?:un |um |a )?check[ -]?raise(?:d)?\b/g,"got check-raise")
    .replace(/\b(?:check[ -]?call|x\/c) (?:em |en |on )?(?:las |as |the )?(?:tres|three|3) (?:streets|calles|ruas)\b/g,"check-call tres calles")
    .replace(/\b(?:folded|foldee|foldei|me tire) (?:to|ante|contra|a|vs|al) (?:un |a |el |the )?(?=(?:(?:river|turn|flop|preflop) )?(?:shove|jam|all[ -]?in))/g,"fold ")
    .replace(/\b(?:showdown (?:wins?|ganado|ganho)|won at showdown|ganhei no showdown)\b/g,"wsd")
    .replace(/\b(?:meio pote|medio bote|half pot) no (?=flop|turn|river)/g,"50% ")
    .replace(/\b(?:apuesta|aposta) (?:de )?(?=\d+%|[12]\/3|pot|pote|bote)/g,"bet ")
    .replace(/\b(?:apuesta|aposta) (?=medio |meio )/g,"bet ");
  s=s.replace(/\b(?:me pagaron|got called|was called|me pagaram)\b/g,"paidback")
    .replace(/\b(?:subi sobre|raise over) limpers?\b/g,"iso raise")
    .replace(/\btuve que pagar\b/g,"enfrente apuesta")
    .replace(/\b(?:resubi|resubio|resubiste|resubimos|resubo|resubir|resubia|reraise[ds]?|re-raise[ds]?)\b/g,/\b(?:flop|turn|river)\b/.test(s)?"raise":"3bet")
    .replace(/\b(?:en posicion de|na posicao de) (?=boton|botao|button|bb|sb|btn|co|hj|lj|utg)/g,"")
    .replace(/\b(?:pairs?|pares|parejas) de (?:mano|mao)\b/g,"pocket pairs")
    .replace(/\b(?:parejas? de |pares? de )?([2-9tjqka])\1 a ([2-9tjqka])\2\b/g,"$1$1-$2$2")
    .replace(/\b(?:pots?|pozos?|botes?|potes?) (?:de al menos|of at least|with at least|de pelo menos|com pelo menos|con al menos) (?=\d)/g,"pot ")
    .replace(/\b(?:got|me hicieron|me deram) check-raise (?:and|y|e) (?:i |eu )?(?:folded|foldee|foldei|tire la mano)\b/g,"fold vs check-raise");
  s=expresionesPoker(s.replace(/\bdraw de flush que nao bateu\b/g,"missed flush draw"));
  s=enlacesPoker(flexionesPoker(contextoConsulta(s)));
  // Solo se aceptan exclusiones explícitas del catálogo. En portugués
  // «call no river» usa la preposición no, nunca se quita un «no» inicial.
  if (!s || /\b(y|and|e|con|entre|sin|de|en|desde|o|with|vs|contra|solo)$/.test(s)) return null;
  s = s.replace(/\bno[ -]limit (?:texas )?hold'?em\b/g,"nlhe");
  s = s.replace(/\b(calls?|paguei) no (flop|turn|river|preflop)\b/g,"$1 $2");
  s=s.replace(/\bproyecto de color que no llego\b/g,"missed flush draw");
  const negacion=s.match(/\b(no|nunca|jamas|ni|not|never|nao|non)\b|\b(\w+n't|dont|didnt|doesnt|wasnt|werent|cant|wont|isnt|arent)\b/);
  if (negacion){aviso.bloqueo={tipo:"negacion",palabra:negacion[1]||negacion[2]};return null;}
  if (/\b(?:sin|without|sem|excluye) (?:3betear|tribetear)\b/.test(claveFrase(texto))) return null;
  s = vocabularioPoker(s)
    .replace(/\b(?:desde|from|in|del|de|do|da|en|em|na) (?:la |el |o |a |the )?(?=(?:bb|sb|co|btn|mp1|mp2|ep|utg)\b)/g,"")
    .replace(/\b(?:me|i) (?:fold|call|raise) (?:against |vs )?(?:a |un |um )?(?=[34]bet)\b/g,m=>m.split(" ")[1]+" ")
    .replace(/\b(?:call|fold|raise) (?:to |vs |ante |para |pro |pra |al |ao )?(?:a |un |una |um |uma |the |o |el )?(?=cbet\b)/g,m=>m.split(" ")[0]+" ")
    .replace(/\b(?:check-raise|x\/r) (?:contra |vs |a )?(?:la |una |a |the )?(?=cbet\b)/g,"check-raise ")
    .replace(/\b(?:donk|cbet|probe) bet\b/g,m=>m.split(" ")[0])
    .replace(/\b(?:overbet|shove|allin) (?:en|on|na) (?=flop|turn|river)/g,m=>m.split(" ")[0]+" ")
    .replace(/\bvs (?:uma? |una? |a |the )?(?:subida|apertura|raise|open|rfi) (?:del? |do |from |de la )?(?=bb|btn|co|sb|mp1|mp2|utg)/g,"vs rfi ")
    // La apertura del rival puede ir antes o después de su posición.
    .replace(/\bvs (btn|co|sb|mp1|mp2|ep|utg) rfi\b/g,"vs rfi $1")
    .replace(/\bbb vs rfi btn\b/g,"bb vs btn")
    .replace(/\b(3bet|cold call|call|fold) (bb|sb|btn|co|mp1|mp2|ep) vs rfi (btn|co|sb|mp1|mp2|ep|utg)\b/g,"$2 $1 rfi $3")
    .replace(/\b(3bet|cold call) (bb|sb|btn|co|mp1|mp2|ep) vs (co|mp1|mp2|ep|utg)\b/g,"$2 $1 rfi $3")
    .replace(/\b(cold call|call|fold|3bet) vs rfi (co|mp1|mp2|ep|utg|sb|btn)\b/g,"$1 rfi $2")
    .replace(/\bvs (?:rfi )?btn(?: rfi)?\b/g,"vs btn")
    .replace(/\b(raise|rfi) ((?:to |a )?\d+(?:\.\d+)? *(?:x|bb)) preflop\b/g,"$1 $2")
    .replace(/\b(call|bet|fold|raise|check|check-raise|check-call|cbet|donk) ((?:con |with |com )?[2-9tjqka]{2}[so]?) (flop|turn|river|preflop)\b/g,"$1 $3 $2")
    .replace(/\bcall (?:un |una |a |an |um |uma )?rfi\b/g,"call rfi")
    .replace(/\bcheck-raise (?:desde |en |from )?(?:la |the )?(bb|sb|co|btn|mp1|mp2|ep) vs cbet\b/g,"$1 check-raise vs cbet")
    .replace(/\b(call|bet|fold|raise|check|check-raise|check-call) (?:con |with |com )?(top pair|second pair|segundo par|segunda pareja|overpair|flush|color|set) (flop|turn|river)\b/g,"$1 $3 $2")
    .replace(/\b(overpair|set|flush|color) (lost|won) vs /g,"$2 $1 vs ")
    .replace(/\bmissed flush draw then /g,"missed flush draw ")
    .replace(/\b(?:doble|double|segundo|2do) (?:barrel|barril)s? turn\b/g,"doble barril")
    .replace(/\b(?:triple|tercer|3er) (?:barrel|barril)s? river\b/g,"triple barril")
    .replace(/\b(shove|allin|overbet) ((?:con |com |with )?[2-9tjqka]{2}[so]?) (preflop|flop|turn|river)\b/g,"$1 $3 $2")
    .replace(/\b(?:el |o |the )?(?:preflop|flop|turn|river)\b/g,m=>m.split(" ").pop())
    .replace(/\b(cold call|call|fold|3bet) (?:a |an |un |um )?(btn|co|sb|mp1|mp2|ep|utg) (?:open|rfi|raise)\b/g,"$1 rfi $2")
    // «aposté flop, turn y river»: la misma acción en cada calle nombrada.
    .replace(/\b(call|bet|check|raise|fold|check-call|check-raise) ((?:flop|turn|river)(?: (?:y |and |e )?(?:flop|turn|river))+)\b/g,(_,v,calles)=>calles.split(" ").filter(c=>/^(?:flop|turn|river)$/.test(c)).map(c=>v+" "+c).join(" "));
  if(/\b(?:rfi|raise|3bet|4bet|call|bet) (?:hasta|up to|ate|under|less than|over|mas de|menos de) \d+ *bb\b/.test(s))return null;
  return s;
}

function consultaLocal(texto, fecha = new Date(), aviso = {}) {
  let s=normalizarConsulta(texto,aviso);
  if(!s)return null;
  // Las cantidades que califican el resultado no son la pila inicial.
  if(/\b(?:won|lost|gane|perdi|ganhei) (?:mas de |menos de |over |under |more than |less than |mais de )?\d+ *bb\b/.test(s)){
    aviso.resto=s;aviso.ambiguo=true;return null;
  }
  // El número junto a un shove puede ser el tamaño, no necesariamente el stack.
  if (/\b(?:shove|allin|overbet) (?:(?:preflop|flop|turn|river) )?\d+ *bb\b/.test(s))return null;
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
  const details=[];
  const postflopStreets=[...new Set(s.match(/\b(?:flop|turn|river)\b/g)||[])];
  function detail(key){if(!details.includes(key))details.push(key);}
  // Una condición negativa reconocida es una exclusión, no una palabra de relleno.
  read(/\b(?:pots?|pozos?|botes?|potes?) (?:de )?(\d+) *bb(?:\+| o mas| ou mais| or more)(?= |$)/g,(_,n)=>set(f,"potMinBb",+n));
  read(/\b(?:sin|sem|without) (?:ir a |llegar a |going to |a |the |el |ao )?showdown\b/g,()=>set(f,"exclude",[{stat:"showdown"}]));
  read(/\bspin\b/g,()=>{set(f,"format","tournament");detail("spin");});
  read(/\b(?:showdown won|won showdown)\b/g,()=>metric("wsd"));
  read(/\b(?:single raise[ds]? pots?|srp|botes? de una subida|potes? de um raise)\b/g,()=>detail("srp"));
  read(/\b(?:stole (?:the )?blinds|robe las ciegas sin oposicion|robe las ciegas sinoposicion)\b/g,()=>{metric("rfi");detail("uncontested");});
  read(/\bsinoposicion\b/g,()=>detail("uncontested"));
  // La última subida y el rol en la mano se verifican en la repetición.
  read(/\b(?:(cold )?call|fold|3bet) (?:vs )?(?:open|rfi) (bb|sb|co|btn|mp1|mp2|ep|utg)\b/g,(m,_,from)=>{
    // Nadie abre desde la BB: «pagué un open en la BB» dice dónde estaba el jugador.
    if(from==="bb")set(f,"position","BB");
    else detail("open:"+from);
    if(m.startsWith("fold"))set(actions,"preflop","f");
    else if(m.startsWith("3bet"))metric("threeBet");
    else metric("cold_call");
  });
  read(/\b(?:defendi )?(?:(bb|sb|btn|co|mp1|mp2|ep) )?vs (?:open|rfi) (bb|sb|co|btn|mp1|mp2|ep|utg)\b/g,(m,pos,from)=>{
    if(!pos||pos===from){conflict=true;return;}
    set(f,"position",pos.toUpperCase());detail("open:"+from);
    if(m.startsWith("defendi"))detail("defend");
  });
  read(/\b(bb|sb|btn|co|mp1|mp2|ep) vs (?:(sb|btn|co|mp1|mp2|ep|utg) limp|limp (sb|btn|co|mp1|mp2|ep|utg))\b/g,(_,pos,a,b)=>{
    if(pos===(a||b))conflict=true;
    set(f,"position",pos.toUpperCase());detail("limper:"+(a||b));
  });
  read(/\b(?:shove|allin) vs 3bet\b/g,()=>{metric("cuatrobet");detail("jam4");});
  read(/\b(?:cold call|coldcall) (?:vs )?3bet\b/g,()=>detail("cold3"));
  read(/\b5bet (shove|allin)\b/g,()=>{detail("fiveBet");set(f,"wager","shove:preflop");});
  read(/\b([34])bet (?:shove|allin)\b/g,(_,n)=>{metric(n==="3"?"threeBet":"cuatrobet");detail("jam"+n);});
  read(/\b(?:check-raise|x\/r) (?:vs |a )?cbet(?: (flop|turn|river))?\b/g,(_,street)=>detail("xrCbet:"+(street||"any")));
  read(/\b(?:fold|call|raise) vs check-raise(?: (flop|turn|river))?\b/g,(m,street)=>detail(m.split(" ")[0]+"XR:"+(street||"any")));
  read(/\b(?:limp|limpee) (?:e |y |and )?(?:me (?:resubieron|subieron|raisearon|aumentaram)|got raised)\b/g,()=>{metric("limp");detail("raisedAfterLimp");});
  read(/\b(?:paidback|me hicieron call)(?: (flop|turn|river))?\b/g,(_,explicit)=>{
    const street=/\b(?:doble|double) (?:barril|barrel)\b/.test(s)?"turn":/\btriple (?:barril|barrel)\b/.test(s)?"river":null;
    const rounds=s.match(/\b(?:flop|turn|river)\b/g)||[];
    if(explicit && street && explicit!==street)conflict=true;
    if(street||explicit)detail("called:"+(explicit||street));
    else if(rounds.length===1)detail("called:"+rounds[0]);
    else {aviso.resto=texto;aviso.ambiguo=true;conflict=true;}
  });
  read(/\b(?:donk(?: bet)? (turn|river)|(turn|river) donk(?: bet)?)\b/g,(_,a,b)=>detail("donk:"+(a||b)));
  read(/\b(?:fold|call|raise|vs) (?:to |vs )?(?:(flop|turn|river|preflop) )?(?:shove|allin)(?: (flop|turn|river|preflop))?\b/g,(m,a,b)=>{
    if(a&&b&&a!==b)conflict=true;
    const street=a||b||"any";
    const verb=m.split(" ")[0];
    if(verb==="call")set(f,"wager","callShove:"+street);
    else detail((verb==="vs"?"facing":verb)+"Shove:"+street);
  });
  // Cartas rivales solo si se mostraron en una mano propia terminada.
  read(/\b([2-9tjqka]{2}[so]?) vs ([2-9tjqka]{2}[so]?)\b/g,(_,own,other)=>{
    if(!/^(?:([2-9tjqka])\1)$/.test(own)||!/^([2-9tjqka])\1$/.test(other)||own===other)conflict=true;
    set(f,"startingHand",own.toUpperCase());detail("vsPair:"+other[0].toUpperCase());
  });
  s=s.replace(/\b(?:color|flush) (?:vs|over|sobre) (?:color|flush)\b/g,"flush vsflush")
    .replace(/\b(?:set|overpair) (?:vs|over|sobre) set\b/g,m=>m.split(" ")[0]+" vsset")
    .replace(/\b(?:ran )?overpair into (?:a )?set\b/g,"overpair vsset");
  read(/\b(?:vsflush|vsset)\b/g,m=>detail(m));
  read(/\b(?:missed (?:the |a )?flush draw)\b/g,()=>detail("missedFlush"));
  if(!/\b(?:flop|turn|river|preflop)\b/.test(s)){
    read(/\bcall (?:con |with |com )?(second pair|segundo par|segunda pareja|top pair)\b/g,(_,m)=>detail(m==="top pair"?"callTop":"callSecond"));
  }
  read(/\b(?:top pair|pareja maxima|par mayor|second pair|segundo par|segunda pareja|overpair|ace high|as alto|flush|color|set)(?: (flop|turn|river))?\b/g,(m,street)=>{
    const kind=/^(?:top|pareja|par )/.test(m)?"topPair":/^(?:second|segund)/.test(m)?"secondPair":/^(?:as |ace )/.test(m)?"aceHigh":/^(?:flush|color)/.test(m)?"flush":m.split(" ")[0];
    if(!street&&postflopStreets.length>1)conflict=true;
    detail(kind+":"+(street||postflopStreets[0]||"last"));
  });
  read(/\b(?:ip|oop)\b/g,m=>detail(m));
  read(/\butg\b/g,()=>detail("utg"));
  read(/\b(?:stack )?(?:less than|under|below|menos de|menor (?:a|que)|abaixo de|menos que|more than|over|above|mas de|mayor (?:a|que)|acima de|mais de) (\d+) *bb\b/g,(m,n)=>{
    if(/\b(?:botes?|pots?|potes?|pozos?)\b/.test(s))conflict=true;
    detail((/more than|over|above|mas de|mayor|acima|mais de/.test(m)?"gt:":"lt:")+n);
  });
  read(/\b(?:stack (?:inicial )?(?:de )?)?(?:up to|hasta|ate|como maximo|at most) (\d+) *bb\b|\b(\d+) *bb (?:o menos|ou menos|or less|or fewer)\b/g,(_,a,b)=>set(f,"stackBb",[0,+(a||b)]));
  read(/\b(\d+) *bb (?:o mas|ou mais|or more|and up)\b/g,(_,n)=>set(f,"stackBb",[+n,100000]));
  read(/(?:^| )\+(\d+) *bb\b|\b(\d+) *bb\+(?= |$)/g,(_,a,b)=>set(f,"stackBb",[+(a||b),100000]));
  // x significa tamaño total de subida en ciegas. Nunca asignar ese número al stack.
  read(/\b(?:(open|rfi|raise) (?:a |to )?(\d+(?:\.\d{1,2})?) *(x|bb)|(\d+(?:\.\d{1,2})?) *(x|bb) (open|rfi|raise))\b/g,(_,a,n,u,k,v,b)=>{
    const amount=Math.round(Number(n||k)*100);
    if((a||b)!=="raise")metric("rfi");
    detail("raiseTo:"+amount);
  });
  s=s.replace(/\b(?:pot[ -]?sized? bet|bet (?:de )?(?:el |o |the |a )?(?:pot|pote|bote|pozo))\b/g,"bet 100%")
    .replace(/\b(?:apuesta|aposta) (?:de )?(?=\d+%|[12]\/3|pot|pote|bote)/g,"bet ")
    .replace(/\bbet de (?=[12]\/3|\d+%)/g,"bet ")
    .replace(/\b(50%|[12]\/3|\d+%) (flop|turn|river) (bet|cbet)\b/g,"$3 $1 $2")
    .replace(/\b(50%|[12]\/3|\d+%) (bet|cbet)\b/g,"$2 $1")
    .replace(/^(50%|[12]\/3|\d+%) (flop|turn|river)$/,"bet $1 $2");
  read(/\b(?:(flop|turn|river) )?(cbet|bet) (?:(flop|turn|river) )?([12]\/3|\d+%)(?: (flop|turn|river))?(?= |$)/g,(_,a,play,b,size,c)=>{
    const streets=[a,b,c].filter(Boolean);
    if(streets.length>1)conflict=true;
    const street=streets[0]||"any";
    if(play==="bet"&&street!=="any"&&size.endsWith("%"))set(f,"wager","bet:"+street+":"+size);
    else detail(play+":"+street+":"+size);
  });
  if(details.length)set(f,"details",details);
  // Apuestas y calls medidos en la repetición. Nunca confundir
  // la cantidad que se paga con la pila de inicio ni el shove con su call.
  s=s.replace(/\bcall (?:el |un |o |a |the |an )?(?:allin|shove)\b|\b(?:allin|shove) call\b/g,"callshove");
  read(/\b(?:(preflop|flop|turn|river) )?(allin|shove|callshove|overbet)(?: (preflop|flop|turn|river))?\b/g,(_,a,play,b)=>{
    if(a && b && a!==b)conflict=true;
    set(f,"wager",(play==="callshove"?"callShove":play)+":"+(a||b||"any"));
  });
  read(/\b(?:(preflop|flop|turn|river) )?(bet|call) (?:(preflop|flop|turn|river) )?(\d+) *(%|bb)(?: (?:del bote|del pozo|do pote|pot|of the pot))?(?: (preflop|flop|turn|river))?(?= |$)/g,
    (_,a,play,b,n,unit,c)=>{
      const streets=[a,b,c].filter(Boolean);
      if(streets.length!==1 || (unit==="%" && play==="call"))conflict=true;
      set(f,"wager",play+":"+streets[0]+":"+n+unit);
    });
  if (/\b(?:raise|rfi|3bet|4bet|cbet) \d+ *bb (?:preflop|flop|turn|river)\b/.test(s)) return null;
  read(/\b(usd|eur)\b/g,m=>set(f,"currency",m.toUpperCase()));
  read(/\b(\d{1,2})[ -]?max\b/g,(_,n)=>set(f,"tableSize",+n));
  read(/\b(?:pozos?|botes?|pots?|potes?) (?:minimo de |de al menos |de |desde |at least )?(\d+) *bb(?:\+| o mas)?(?= |$)/g,
    (_,n)=>set(f,"potMinBb",+n));
  read(/\b(?:stack (?:inicial )?(?:de )?)?(?:entre |from |between )?(\d+) *(?:bb)? *(?:-|a|y|and|to|e) *(\d+) *bb\b/g,
    (_,a,b)=>set(f,"stackBb",[+a,+b]));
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
  // Lo que sigue a «vs» (contra, against, frente a) es la jugada del rival: nunca una estadística propia.
  s=s.replace(/\b(?:4bet|rfi|squeezes?|sqz|cold[ -]?call|limp|limpee|rol|iso[ -]?raise|aisle|robo|steal|vpip|pfr|showdown|wtsd|wwsf|wsd)\b/g,(m,i,todo)=>{
    // Hasta tres palabras después de «vs» siguen siendo del rival («vs open de co steal»), salvo que una conjunción abra otra parte.
    const antes=todo.slice(0,i).match(/\bvs ((?:[a-z0-9:]+ ){0,3})$/);
    if(!/^(?:showdown|wtsd|wwsf|wsd|vpip|pfr)$/.test(m) && antes && !/\b(?:y|and|e|o|or|ou|con|with|com|donde|where|que|when|cuando|onde)\b/.test(antes[1]))return m;
    const aliases={"4bet":"cuatrobet",sqz:"squeeze",squeezes:"squeeze","cold call":"cold_call",
      "cold-call":"cold_call",limpee:"limp",rol:"iso_raise","iso raise":"iso_raise",
      "iso-raise":"iso_raise",isoraise:"iso_raise",aisle:"iso_raise",steal:"robo"};
    metric(aliases[m]||m);
    return " ";
  }).replace(/\s+/g," ").trim();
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
  read(/\b(check-call|check-raise|check|bet) (?:las |the |as )?(?:tres|3|three) (?:calles|streets|ruas)\b/g,(_,a)=>{
    for (const street of ["flop","turn","river"]) set(actions,street,a==="bet"?"b":a==="check-call"?"xc":a==="check-raise"?"xr":"x");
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
  const altas="AKQJT";
  const broadway=palo=>[...altas].flatMap((a,i)=>[...altas.slice(i+1)].map(b=>a+b+palo));
  read(/\bsuitedaces\b/g,()=>manos([..."23456789TJQK"].map(r=>"A"+r+"s")));
  read(/\bsuitedbroadways\b/g,()=>manos(broadway("s")));
  read(/\bbroadways\b/g,()=>manos([...broadway("s"),...broadway("o")]));
  read(/\bconnectors\b/g,()=>manos([...orden.slice(1)].flatMap((hi,i)=>[hi+orden[i]+"s",hi+orden[i]+"o"])));
  read(/\bsmallpairs\b/g,()=>parejas("2","6"));
  read(/\bmidpairs\b/g,()=>parejas("7","t"));
  read(/\bbigpairs\b/g,()=>parejas("j","a"));
  read(/\bsuitedconnectors\b/g,()=>manos([...orden.slice(1)].map((hi,i)=>hi+orden[i]+"s")));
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
  // En la búsqueda tolerante, § marca palabras que ya se nombraron como no entendidas.
  // También sobra el relleno que quedó suelto («spots», «where», «estando»).
  if(aviso.barreras){
    s=s.replace(/§\S*/g," ").replace(/\s+/g," ").trim();
    aviso.restoCompleto=s;
    s=s.split(" ").filter(p=>p&&!rellenoFrase.has(p)).join(" ");
  }
  s = s.replace(/\b(muestrame|busca|buscar|quiero|revisar|donde|que|manos|veces|ahora|mis|todas|las|los|el|me|desde|en|y|de|con|la|termine|solo|show|my|hands|where|i|and|in|on|from|with|the|minhas|maos|na|em|e|com)\b/g,
    "").trim();
  // Solo una acción completa sin calle puede buscarse en varias.
  // Los vs, negaciones y verbos encadenados ambiguos quedan como resto.
  if((Object.hasOwn(action,s) || s==="cbet" || s==="donk") && !conflict && !Object.keys(actions).length && !f.stat && !f.all && !f.wager) {
    const streets=["flop","turn","river"];
    if(["c","f","x","r"].includes(action[s]))streets.unshift("preflop");
    let any;
    if(s==="cbet")any=streets.map(street=>({stat:"cbet_"+street}));
    else if(s==="donk")any=[{stat:"donk_flop"},{details:["donk:turn"]},{details:["donk:river"]}];
    else any=streets.map(k=>({streetActions:{[k]:action[s]}}));
    if(f.any)f.all=[{any}];else f.any=any;
    s="";
  }
  if(s) {
    aviso.resto=s.replace(/\s+/g," ");
    return null;
  }
  if(f.startingHand && f.startingHand[0]===f.startingHand[1] && details.some(k=>/^(?:topPair|secondPair):/.test(k)))conflict=true;
  if(details.includes("spin") && f.namedPko)conflict=true;
  if(f.stat==="robo"&&f.position==="CO")f.stat="rfi";
  if(details.some(k=>k.startsWith("open:") && k.slice(5).toUpperCase()===f.position))conflict=true;
  if((details.includes("utg") && f.position) || (details.includes("ip") && details.includes("oop")))conflict=true;
  const bounds=details.filter(k=>/^(?:lt|gt):/.test(k));
  if(bounds.length>1 || bounds.length && f.stackBb)conflict=true;
  if(details.filter(k=>k.startsWith("raiseTo:")).length>1)conflict=true;
  if((f.stat==="showdown" || f.stat==="wsd" || f.all?.some(a=>["showdown","wsd"].includes(a.stat))) && f.exclude?.some(a=>a.stat==="showdown"))conflict=true;
  if(f.game?.startsWith("PLO") && (f.startingHand||f.any?.some(a=>a.startingHand)||details.some(k=>/^(?:callTop|callSecond|vsPair|topPair|secondPair|overpair|flush|set|vsset|vsflush|aceHigh|missedFlush)/.test(k))))return null;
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

// ── Búsqueda tolerante ──────────────────────────────────────────────────
// consultaLocal exige entender la frase entera. analizarFrase busca con lo que
// entendió y nombra lo que no entendió. El relleno se ignora sin avisar. Nada que
// pueda dar la vuelta al sentido se ignora: negaciones, rivales, terceras personas,
// relaciones entre jugadas o lo que no llegó a pasar bloquean la búsqueda.
function conjuntoFrase(texto) { return new Set(texto.trim().split(/\s+/)); }
const rellenoFrase=conjuntoFrase(`
  el la los las lo un una unos unas al del de en a y e que donde cuando como con por para mi mis yo
  este esta estos estas ese esa esos esas aquel aquella todo toda todos todas cada vez veces
  mano manos jugada jugadas spot spots situacion situaciones caso casos ocasion ocasiones partida partidas sesion sesiones
  muestrame muestra mostrar mostrame mostrarme ensename dame dime busca buscar buscame buscarme encuentra encuentrame encontrar
  filtra filtrar filtrame quiero quisiera ver revisar revisa repasar estudiar analizar lista listar listame traeme trae
  saca sacame porfa favor please pls hola aqui ahi ya solo solamente justo tambien ademas luego despues entonces cuales cual
  podrias puedes gustaria hay hubo tuve tengo tenia estando estaba estuve jugando necesito le les lhe lhes
  playing played need jogando joguei preciso estava estive vezes quais qual
  the an my me i im i'm in on at of to for from with and then also when where which that all every each any some
  time times hand hands spot spots situation situations case cases session sessions show find search list give pull filter
  want wanna like see look review study analyze just only ever really did do does have had has can you there
  os as um uma uns umas ao aos do da dos das em na nas nos num numa onde quando com pra pro pros pras eu meu minha meus minhas
  mao maos jogada jogadas situacao situacoes sessao sessoes mostra mostre mostrar procure procurar busque encontre filtre
  quero queria rever estudar traga traz tive tenho tinha depois entao tambem so somente apenas ja ainda ai la
`);
// Si una de estas palabras queda sin entender, cambia quién actúa o contra quién: no se busca sin ella.
const direccionesFrase=conjuntoFrase(`over sobre encima cima flat flatted flatting foram foi fueron fue got were was
  by behind against versus vs contra ante frente enfrente facing faced vs. after antes despues depois before
  him her them his their dele dela su sus seu sua he she they ele ela eles elas el ella ellos ellas
  ha han habia habian haya hayan hemos have has ve been tinha tinham tem teem theyve ive youve
  everyone everybody someone somebody nobody anyone anybody nadie alguien alguem ninguem`);
const bloqueosFrase={
  negacion:conjuntoFrase(`no nunca jamas ni not never nao nem sin sem without except excepto exceto salvo excluding excluyendo
    excluindo excluir excluye menos fuera tampoco nor neither none ningun ninguna ninguno nenhum nenhuma nothing nada non
    dont didnt doesnt wasnt werent havent hadnt cant couldnt wont wouldnt shouldnt isnt arent aint`),
  rival:conjuntoFrase(`rival rivales villano villanos villain villains villian vilao viloes vila oponente oponentes opponent
    opponents adversario adversarios adversary contrincante contrario otro otra otros otras other others outro outra outros
    outras he she they them him his her hers their theirs ele ela eles elas dele dela deles delas alguien someone somebody
    anyone anybody alguem nadie nobody ninguem jugador jugadores player players jogador jogadores fish reg regs recreativo
    recreational nit maniac guy su sus seu sua seus suas tu tus teu tua tuas`),
  relacion:conjuntoFrase(`vs versus contra against facing faced face faces enfrente enfrentando enfrentar enfrentaba enfrentei
    enfrentado frente ante diante recibi recibiendo recibido recebi recebendo levei tomei sofri by tras after before following
    until hasta ate got get gets getting been being fui foi fue`),
  modo:conjuntoFrase(`casi almost quase nearly deberia debi debia debio deveria devia devo should shouldve would wouldve could
    couldve might maybe quizas quiza talvez si if unless caso hubiera hubiese habria teria tivesse intente intento intentaba
    tried try trying tentei tente tentando quise quiso wanted`),
  disyuncion:conjuntoFrase(`or ou`),
};
const callesFrase=new Set(["preflop","flop","turn","river"]);
const conocidasFrase=conjuntoFrase(`preflop flop turn river call fold raise bet check limp shove allin cbet donk probe 3bet 4bet 5bet
  squeeze iso rfi open won lost even showdown wsd wwsf bb sb btn co mp1 mp2 ep utg ip oop pot pote bote pozo potes botes pozos
  torneo cash spin vs donde x stack check-raise check-call bet-fold bet-call overbet barril barrel`);
// Términos de poker que la app no puede filtrar. Se nombran como no entendidos
// y nunca se leen por partes (el «set» de «set mining» no es una mano hecha).
const noFiltrables=/\b(?:set[ -]?mining|minar (?:un )?sets?|jugar (?:a|por) (?:un )?set|pagar por (?:un )?set|jogar (?:pelo|por|para) set|bad[ -]?beats?|coolers?|bubble|burbuja|bolha|mesa final|final table|itm|in the money|(?:en |nos? |na )?(?:la |los )?(?:zona de )?premios|bount(?:y|ies)|recompensas?|icm|slow[ -]?play(?:ed|ee)?|bluff[ -]?catch(?:er|ed)?)\b/g;
function idiomaFrase(claves) {
  const pt=/^(?:eu|ganhei|paguei|foldei|apostei|aumentei|chequei|limpei|dei|fiz|maos?|torneios?|potes?|botao|nao|com|em|na|nas|nos|dos|das|um|uma|pra|pro|meus?|minhas?|quais|onde|depois|tambem|ao|aos|voce|joguei|ate|ou|perdidas)$/;
  const es=/^(?:yo|gane|pague|foldee|aposte|subi|hice|meti|manos?|torneos?|botes?|pozos?|boton|con|en|el|los|las|del|al|un|una|mis|mi|cuando|donde|despues|luego|tambien|hasta|y|ciegas)$/;
  let a=0,b=0;
  for(const k of claves){if(pt.test(k))a++;if(es.test(k))b++;}
  return a>b?"pt":"es";
}
function tokensFrase(texto) {
  return texto.replace(/[¿?¡!,，。！？;:()"“”«»]/g," ").replace(/’/g,"'").split(/\s+/).filter(Boolean)
    .map(palabra=>({palabra,clave:claveFrase(palabra).replace(/'/g,"")})).filter(t=>t.clave);
}
function canonicoFrase(clave) {
  try {return normalizarConsulta(clave,{})||clave;} catch {return clave;}
}
function tipoBloqueoFrase(clave,siguiente,pt) {
  for(const [tipo,lista] of Object.entries(bloqueosFrase)) if(lista.has(clave)) {
    // «could you», «would like», «quiero ver»: piden la búsqueda, no la condicionan.
    if(tipo==="modo" && /^(?:could|would|can)$/.test(clave) && /^(?:you|like)$/.test(siguiente||""))return null;
    if(tipo==="relacion" && /^(?:was|were)$/.test(clave))return null;
    // «no» portugués es «en el»; la negación portuguesa es «não».
    if(clave==="no" && pt)return null;
    return tipo;
  }
  if(/n't$|^(?:dont|didnt)$/.test(clave))return "negacion";
  if(/^(?:despues|antes|depois|luego)$/.test(clave) && /^(?:de|del|do|da|dos|das|of)$/.test(siguiente||""))return "relacion";
  if(clave==="o" && !pt)return "disyuncion";
  if(/^(?:was|were)$/.test(clave) && siguiente && !/^(?:in|on|at|the|a|an|bb|sb|btn|co|utg|hj|lj|mp|button|cutoff)$/.test(siguiente))return "relacion";
  return null;
}

function ordenarFrase(v) {
  if(Array.isArray(v))return v.map(ordenarFrase);
  if(v&&typeof v==="object")return Object.fromEntries(Object.keys(v).sort().map(k=>[k,ordenarFrase(v[k])]));
  return v;
}

function analizarFrase(texto, fecha = new Date()) {
  const base={filtro:null,completo:false,entendido:[],noEntendido:[],bloqueo:null};
  const aviso={};
  const directo=consultaLocal(texto,fecha,aviso);
  const toks=tokensFrase(texto);
  if(directo)return {...base,filtro:directo,completo:true,entendido:toks.map(t=>t.palabra)};
  // La posición de la jugada del rival se nombra como no entendida y no se aplica.
  // También un tamaño sin filtro exacto: se deja fuera y no se lee como stack.
  let rival=/^(?:posicionRival|tamano)$/.test(aviso.bloqueo?.tipo||"")?aviso.bloqueo.palabra.split(" "):null;
  if(aviso.bloqueo && !rival)return {...base,bloqueo:aviso.bloqueo.tipo,noEntendido:[aviso.bloqueo.palabra]};
  if(rival)aviso.resto="§";
  if(!aviso.resto || aviso.ambiguo || texto.length>180 || !toks.length)
    return {...base,bloqueo:aviso.resto?"condiciones":"frase",noEntendido:aviso.resto?[aviso.resto]:[]};
  const claves=toks.map(t=>t.clave), pt=idiomaFrase(claves)==="pt";
  const canon=claves.map(canonicoFrase);
  const quitar=new Set(), barrera=new Set();
  // Términos que la app no filtra: se marcan desde el principio.
  const unidas=claves.join(" ");
  for(const m of unidas.matchAll(noFiltrables)) {
    const inicio=unidas.slice(0,m.index).split(" ").length-1, n=m[0].split(" ").length;
    for(let i=Math.max(0,inicio);i<inicio+n && i<toks.length;i++)barrera.add(i);
  }
  if(rival)for(let i=0;i+rival.length<=claves.length;i++)
    if(rival.every((w,j)=>claves[i+j]===w)){rival.forEach((_,j)=>barrera.add(i+j));break;}
  const activo=i=>!quitar.has(i)&&!barrera.has(i);
  const vecino=(i,paso)=>{for(let j=i+paso;j>=0&&j<toks.length;j+=paso)if(!quitar.has(j))return j;return -1;};
  const junto=i=>[vecino(i,-1),vecino(i,1)].some(j=>j>=0&&barrera.has(j));
  let rivalSuelto=null, direccion=null;
  function marcar(i) {
    if(direccionesFrase.has(claves[i]))direccion=toks[i].palabra;
    if(/^(?:pots?|botes?|potes?|pozos?)$/.test(claves[i]) && /^(?:limped|raised|opened|called|squeezed|isolated|3bet|4bet|5bet|3bet|limpeados?|subidos?|abiertos?|pagados?|limpados?|aumentados?)$/.test(claves[i-1]||""))
      direccion=toks[i-1].palabra+" "+toks[i].palabra;
    // «me resubieron»: si se deja de lado lo que hizo el rival, lo que sigue («desde la SB») parecería del jugador.
    if(claves[i-1]==="me" && /(?:aron|ieron|aram|eram|iram)$/.test(claves[i]))rivalSuelto=toks[i-1].palabra+" "+toks[i].palabra;
    // «me 4betó», «me han …», «tomei …»: un verbo no entendido que recae sobre el jugador es del rival.
    // Solo «me rendí», «me quedé» (primera persona, con tilde) son del jugador.
    if(/^(?:me|tomei|levei|recebi|recibi|tome|lleve)$/.test(claves[i-1]||"") && !/[éí]$/.test(toks[i].palabra))rivalSuelto=toks[i-1].palabra+" "+toks[i].palabra;
    barrera.add(i);
    // Un verbo desconocido se lleva su calle: «floté el flop» no deja un «flop» suelto.
    for(let j=i+1;j<toks.length;j++){
      if(callesFrase.has(canon[j])){for(let k=i+1;k<=j;k++)barrera.add(k);break;}
      if(!/^(?:en|el|la|the|on|at|in|no|na|o|a|do|da|al)$/.test(claves[j]))break;
    }
  }
  // Primero solo el relleno suelto al final; si basta, la frase se entendió entera.
  const callesSueltas=new Set();
  const avisoRelleno={barreras:true,pt};
  const sinRelleno=consultaLocal(texto,fecha,avisoRelleno);
  if(sinRelleno && !barrera.size) {
    // El relleno que sobró puede estar entre dos partes de una jugada («cold call num 3bet»).
    // Si al quitarlo la frase dice otra cosa, no se elige una de las dos lecturas.
    const sobra=new Set((avisoRelleno.restoCompleto||"").split(" ").filter(p=>rellenoFrase.has(p)));
    if(sobra.size) {
      const junta=toks.filter(t=>!sobra.has(t.clave)).map(t=>t.palabra).join(" ");
      const otra=consultaLocal(junta,fecha,{barreras:true,pt});
      if(otra && JSON.stringify(ordenarFrase(otra))!==JSON.stringify(ordenarFrase(sinRelleno)))
        return {...base,bloqueo:"ambigua",noEntendido:[...sobra]};
    }
    return {...base,filtro:sinRelleno,completo:true,entendido:toks.map(t=>t.palabra)};
  }
  let resto=avisoRelleno.restoCompleto||avisoRelleno.resto||aviso.resto;
  for(let vuelta=0;vuelta<8;vuelta++) {
    const palabras=resto.split(" ").filter(p=>p && !p.startsWith("§"));
    const pendientes=[];
    for(const p of palabras) {
      const idx=toks.map((t,i)=>activo(i)&&(claves[i]===p||canon[i]===p)?i:-1).filter(i=>i>=0);
      if(!idx.length && toks.some((t,i)=>barrera.has(i)&&(claves[i]===p||canon[i]===p)))continue;
      // Relleno que la normalización ya produjo («em que» → «donde»).
      if(!idx.length && rellenoFrase.has(p))continue;
      if(!idx.length)return {...base,bloqueo:"condiciones",noEntendido:[p]};
      for(const i of idx) {
        const tipo=tipoBloqueoFrase(claves[i],claves[i+1],pt);
        if(tipo)return {...base,bloqueo:tipo,noEntendido:[toks[i].palabra]};
      }
      pendientes.push([p,idx]);
    }
    let cambio=false;
    // Primero lo desconocido, después el relleno del medio y al final lo conocido que quedó suelto.
    const esRelleno=p=>rellenoFrase.has(p)||(p==="o"&&pt)||(p==="no"&&pt);
    // Un «bote» que sobra nunca es relleno: queda a la vista en «No entendí», igual en los tres idiomas.
    const bote=p=>/^(?:pots?|botes?|potes?|pozos?)$/.test(p);
    for(const [p,idx] of pendientes) if(bote(p)||!esRelleno(p)&&!conocidasFrase.has(p)&&!conocidasFrase.has(canonicoFrase(p))&&!/\d/.test(p)&&!Object.hasOwn(numerosFrase,p)) {idx.forEach(marcar);cambio=true;}
    // «the pot was 4bet»: sin el bote, «was 4bet» parecería un 4bet al jugador.
    const copula=/^(?:was|were|got|is|are|fue|fueron|era|eran|foi|foram|fica|ficou)$/;
    for(const [p,idx] of pendientes) if(bote(p)) for(const i of idx){
      const j=/^(?:that|which|que|where|donde|onde)$/.test(claves[i+1]||"")?i+2:i+1;
      if(copula.test(claves[j]||""))direccion=toks.slice(i,j+1).map(t=>t.palabra).join(" ");
    }
    if(rivalSuelto)return {...base,bloqueo:"rival",noEntendido:[rivalSuelto]};
    if(direccion)return {...base,bloqueo:"direccion",noEntendido:[direccion]};
    // El relleno del medio se quita solo si ninguna de sus apariciones se usó y no acompaña a un número.
    const enResto=p=>palabras.filter(q=>q===p).length;
    const numero=i=>i>=0&&i<claves.length&&(/\d/.test(claves[i])||Object.hasOwn(numerosFrase,claves[i]));
    if(!cambio) for(const [p,idx] of pendientes) if(esRelleno(p) && enResto(p)>=claves.filter(c=>c===p).length && !idx.some(i=>numero(i-1)||numero(i+1))) {idx.forEach(i=>quitar.add(i));cambio=true;}
    if(!cambio) for(const [p,idx] of pendientes) {
      if(esRelleno(p))continue;
      const sueltas=idx.filter(junto);
      // Una calle suelta se puede dejar de lado solo si no queda ninguna jugada a la que pudo pertenecer.
      if(!sueltas.length && callesFrase.has(canon[idx[0]])){
        // La calle se va con su preposición: «no pré-flop», «en el river».
        idx.forEach(i=>{barrera.add(i);callesSueltas.add(i);
          for(let j=i-1;j>=0&&/^(?:en|el|la|the|on|at|in|no|na|o|a|do|da|al)$/.test(claves[j]);j--)barrera.add(j);});
        cambio=true;continue;
      }
      if(!sueltas.length)return {...base,bloqueo:"condiciones",noEntendido:[toks[idx[0]].palabra]};
      sueltas.forEach(i=>barrera.add(i));cambio=true;
    }
    if(!cambio && !(vuelta===0 && barrera.size))break;
    const reducido=toks.map((t,i)=>quitar.has(i)?"":barrera.has(i)?"§":t.palabra).filter(Boolean).join(" ");
    const aviso2={barreras:true,pt};
    const filtro=reducido.replace(/§/g,"").trim()?consultaLocal(reducido,fecha,aviso2):null;
    // Una calle suelta solo se deja de lado si el filtro no tiene ninguna jugada: «raise to 10bb on the flop» no es una subida preflop.
    if(filtro && callesSueltas.size && /"(?:streetActions|wager|stat|threeBetPot)"|raiseTo|jam[34]|fiveBet|cold3|defend|open:|limper:|Shove|XR|bet:|flop|turn|river|preflop|cbet|donk|probe|:last\b/.test(JSON.stringify(filtro)))
      return {...base,bloqueo:"condiciones",noEntendido:[...callesSueltas].map(i=>toks[i].palabra)};
    // Una cantidad pegada a una palabra no entendida («paid 30bb») puede ser lo que se pagó o apostó, no el stack.
    if(filtro){
      const cantidad=toks.findIndex((t,i)=>!barrera.has(i) && /^\d+(?:[.,]\d+)?(?:bb|ciegas|blinds|bbs)?$/.test(t.clave) &&
        (/bb|ciegas|blinds/.test(t.clave) || /^(?:bb|bbs|ciegas|blinds|big)$/.test(claves[i+1]||"")) && barrera.has(vecino(i,-1)));
      if(cantidad>=0 && /"(?:stackBb|details)"/.test(JSON.stringify(filtro)) && /stackBb|"(?:lt|gt):/.test(JSON.stringify(filtro)))
        return {...base,bloqueo:"condiciones",noEntendido:[toks[vecino(cantidad,-1)].palabra+" "+toks[cantidad].palabra]};
    }
    if(filtro){
      const noEntendido=[];
      let trozo=[];
      for(let i=0;i<toks.length;i++){
        if(barrera.has(i))trozo.push(toks[i].palabra);
        else if(quitar.has(i)&&trozo.length&&barrera.has(vecino(i,1)))trozo.push(toks[i].palabra);
        else if(trozo.length){noEntendido.push(trozo.join(" "));trozo=[];}
      }
      if(trozo.length)noEntendido.push(trozo.join(" "));
      return {...base,filtro,completo:!noEntendido.length,noEntendido,
        entendido:toks.filter((_,i)=>!quitar.has(i)&&!barrera.has(i)).map(t=>t.palabra)};
    }
    if(aviso2.bloqueo)return {...base,bloqueo:aviso2.bloqueo.tipo,noEntendido:[aviso2.bloqueo.palabra]};
    if(!aviso2.resto||aviso2.ambiguo)break;
    resto=aviso2.restoCompleto||aviso2.resto;
  }
  const noEntendido=toks.filter((_,i)=>barrera.has(i)).map(t=>t.palabra);
  return {...base,bloqueo:"nada",noEntendido:noEntendido.length?[noEntendido.join(" ")]:[aviso.resto]};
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
