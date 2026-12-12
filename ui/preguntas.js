"use strict";

(() => {
  const panel=byId("ask"), input=byId("ask-input"), out=byId("ask-result");
  const menu=byId("ask-options"), modal=byId("study-dialog");
  const key="aiSuited.ask.v1", recentKey=key+".recent";
  let version=0, lastQuery="";
  const presets=[
    ["Calls de river",{streetActions:{river:"c"}}],
    ["Pagué river y perdí",{riverCallLost:true}],
    ["Botes de 30 bb o más",{potMinBb:30}],
    ["BB · 20–40 bb",{position:"BB",stackBb:[20,40]}],
    ["Check-raise flop",{streetActions:{flop:"xr"}}],
    ["Bote 3bet",{threeBetPot:true}],
    ["Pagué un steal de BTN desde BB",{stat:"bbCallBtnSteal",sample:"cases"}],
    ["Showdown",{stat:"showdown"}],
  ];
  // Al principio se ven tres situaciones. Se pueden activar las demás en «Hazlo tuyo».
  function visible(nombre) {
    const setting=stored(key+"."+nombre);
    return setting===null ? presets.slice(0,3).some(([n])=>n===nombre) : setting==="on";
  }
  function recent() {
    try {
      return JSON.parse(stored(recentKey)||"[]").filter(x=>typeof x==="string"&&x.length<=180).slice(0,6);
    } catch { return []; }
  }
  function remember(name) {
    store(recentKey,JSON.stringify([name,...recent().filter(x=>x!==name)].slice(0,6)));
  }
  function clear() { version++;out.replaceChildren(); }
  function open(f,name,view="manos") {
    if(modal.open)modal.close();
    setBase(f,name);
    showView(view,true);
  }
  function examples() {
    const body=showStudyDialog("Buscar situaciones");
    body.append(element("p",tr("Combina posición, cartas, sala y acciones. El stack es el tuyo al empezar la mano.")));
    for(const q of ["BB 20-40bb","call river BTN","call river PKO","BB 20-40bb sin botes 3bet","check-call flop check-raise turn","AKs cash","NLHE GG","call BB vs BTN","river calls MTT","CO 3bet pot"]) {
      body.append(control(q,()=>{modal.close();input.value=q;submit();},"tonal",false));
    }
    body.append(control("Crear filtro",()=>openBuilder()));
  }
  function tools() {
    const body=showStudyDialog("Hazlo tuyo");
    const actions=element("div",null,"actions");
    actions.append(control("Apariencia",openPaletteList),control("Personalizar",openPrefs),
      control("Crear estadística",()=>openBuilder({kind:"stat"})),control("Importar regla",()=>ruleTransfer()),
      control("Mis filtros",openSpots));
    body.append(actions,element("h3",tr("Accesos rápidos")));
    for(const [name] of presets) {
      const label=element("label",null,"check"), check=element("input");
      check.type="checkbox"; check.checked=visible(name);
      check.onchange=()=>{store(key+"."+name,check.checked?"on":"off");render();};
      label.append(check,document.createTextNode(tr(name)));body.append(label);
    }
    const remind=element("label",null,"check"), tick=element("input");
    tick.type="checkbox";tick.checked=!!stored(key+".next");
    tick.onchange=()=>{store(key+".next",tick.checked?String(Date.now()+7*86400000):null);render();};
    remind.append(tick,document.createTextNode(tr("Recordarme las decisiones marcadas en una semana al abrir el tracker")));
    body.append(remind);
    if(recent().length)body.append(control("Borrar búsquedas",()=>{store(recentKey,null);lastQuery="";input.value="";clear();tools();render();}));
  }
  async function compare(tres=false) {
    const body=showStudyDialog("Comparar meses");
    const labels=["Mes anterior completo y mes actual hasta hoy. Toda la biblioteca.","Últimos tres meses completos"];
    body.append(element("p",tr(labels[Number(tres)])),control(labels[Number(!tres)],()=>compare(!tres),"tonal"));
    const grid=element("div",null,"ask-months");body.append(grid);
    for(const range of compararMeses(new Date(),tres)) {
      if(!grid.isConnected || !modal.open)return;
      const col=element("div",null,"vertical");
      col.append(element("strong",new Date(range.from*1000).toLocaleDateString(activeLang,{month:"long",year:"numeric"})));
      grid.append(col);
      try {
        const r=await invoke("study_report",{filter:{...range,groupBy:"game"}});
        col.append(element("p",tr("{0} manos en la selección",formatCount(r.hands))));
        for(const stat of r.stats.filter(s=>study.metricIds.includes(s.id))) {
          const value=stat.opportunities?formatDecimal(100*stat.cases/stat.opportunities)+"%":"—";
          const b=control(metricTitle(stat)+" · "+value+" ("+formatCount(stat.cases)+"/"+formatCount(stat.opportunities)+")",
            ()=>open({...range,stat:stat.id,sample:"opportunities"},metricTitle(stat)),"text-action",false);
          b.disabled=!stat.opportunities;b.title=metricDescription(stat);col.append(b);
        }
        if(r.hands)col.append(control("Ver manos",()=>open(range,"")));
      } catch { col.append(element("p",tr("No se pudo cargar el reporte."))); }
    }
  }
  function render() {
    menu.replaceChildren();
    const due=Number(stored(key+".next"));
    if(due && due<=Date.now())menu.append(control("Decisiones marcadas",()=>{
      store(key+".next",null);render();byId("review-queue").click();
    },"primario"));
    menu.append(control("Sesión más reciente",latest,"tonal"));
    for(const [name,f] of presets)if(visible(name)) {
      menu.append(control(name,()=>{input.value="";open(f,tr(name));},"tonal"));
    }
    menu.append(control("Comparar meses",()=>compare(),"text-action"),control("Ejemplos",examples,"text-action"),
      control("Hazlo tuyo",tools,"text-action"));
    const options=recent(), rules=study.rules.filter(r=>r.kind==="filter");
    if(options.length || rules.length) {
      const picker=element("select");picker.setAttribute("aria-label",tr("Mis filtros"));
      picker.append(option("",tr("Mis filtros")));
      for(const [i,name] of options.entries())picker.append(option("q"+i,name));
      for(const [i,r] of rules.entries())picker.append(option("r"+i,r.name));
      picker.onchange=()=>{
        const id=picker.value;if(!id)return;picker.value="";
        const i=Number(id.slice(1));
        if(id[0]==="q"){input.value=options[i];submit();}
        else open(rules[i].filter,rules[i].name);
      };
      menu.append(picker);
    }
  }
  async function latest() {
    clear();const seq=version;
    try {
      const [s]=await invoke("study_sessions",{offset:0,limit:1});
      if(seq!==version || currentView!=="resumen")return;
      if(s)open(tidyFilter(s.filter),sessionTitle(s));
      else out.textContent=tr("Sin manos para esta selección.");
    } catch { if(seq===version)out.textContent=tr("No se pudo cargar el reporte."); }
  }
  async function submit() {
    clear();
    const seq=version;
    const name=ampliarConsulta(input.value,lastQuery);
    if(name)input.value=name;
    const f=presets.find(([t])=>tr(t).toLowerCase()===name.toLowerCase())?.[1] || consultaLocal(name);
    if(!f) {
      out.append(element("span",tr("No entendí toda la consulta. Prueba con un ejemplo o crea un filtro.")),
        control("Ejemplos",examples,"text-action"),control("Crear filtro",()=>openBuilder(),"text-action"));
      return;
    }
    const label=filterLabel(f);
    out.textContent=tr("Calculando muestra…");
    try {
      const n=await countHands(f);
      if(seq!==version)return;
      lastQuery=name;remember(name);render();
      out.replaceChildren(element("strong",tr("{0} manos en la selección",formatCount(n))),element("span",label));
      if(n)out.append(control("Ver manos",()=>open(f,name.slice(0,90)),"primario"),
        control("Ver estadísticas",()=>open(f,name.slice(0,90)),"tonal"),
        control("Practicar sin resultados",()=>practice(f),"tonal"));
      out.append(control("Acotar búsqueda",e=>{
        const options=element("div",null,"ask-options");
        for(const [title,term] of [["Sin botes 3bet","sin botes 3bet"],["PKO","PKO"],["20–40 bb","20-40bb"],["MTT","MTT"]]) {
          const q=name+" "+term;
          const next=q.length<=input.maxLength && consultaLocal(q);
          if(next && !sameCondition(f,next))options.append(control(title,()=>{input.value=q;submit();},"tonal"));
        }
        options.append(control("Crear filtro",()=>openBuilder({filter:f,name:name.slice(0,90)}),"text-action"));
        e.currentTarget.replaceWith(options);
      },"text-action"),control("Guardar",()=>openBuilder({filter:f,name:name.slice(0,90)}),"text-action"),
        control("Compartir",()=>ruleTransfer({schema:"aiSuited.study-rule/v1",kind:"filter",name:label.slice(0,90),filter:f}),"text-action"));
    } catch { if(seq===version)out.textContent=tr("No se pudo cargar el reporte."); }
  }
  // El ejercicio usa solo lo conocido antes de la decisión. El resultado queda en el replayer.
  async function practice(f) {
    const body=showStudyDialog("Practicar sin resultados");
    const stage=element("div",tr("Calculando muestra…"),"vertical ask-practice");body.append(stage);
    const live=()=>modal.open && body.contains(stage);
    let todo=[], index=0;
    try {
      const n=await countHands(f);
      if(!live())return;
      const limit=Math.min(n,30);
      if(limit)todo=await invoke("study_hands",{filter:f,offset:Math.floor(Math.random()*(n-limit+1)),limit});
      for(let i=todo.length-1;i>0;i--){
        const j=Math.floor(Math.random()*(i+1));[todo[i],todo[j]]=[todo[j],todo[i]];
      }
    } catch {stage.textContent=tr("No se pudo cargar el reporte.");return;}
    async function next() {
      stage.textContent=tr("Calculando muestra…");
      while(index<todo.length && live()) {
        let hand;
        try {hand=await invoke("get_hand",{id:todo[index++].id});}
        catch {stage.textContent=tr("No se pudo abrir esta mano.");return;}
        if(!live())return;
        const at=pasoParaPracticar(hand);
        if(at<1)continue;
        const before=hand.steps[at-1], cards=element("div",null,"ask-cards"), board=element("div",null,"ask-cards");
        renderCards(cards,hand.heroCards);renderCards(board,before.board);
        stage.replaceChildren(element("strong",hand.game+" · "+streets[before.street].label+" · "+index+"/"+todo.length),cards,board);
        stage.append(element("p",tr("Bote:")+" "+amountWithUnit(before.pot,hand)));
        const stacks=hand.table?.[at-1]?.stacks;
        if(stacks)stage.append(element("p",hand.seats.map((s,i)=>s.name+" "+amountWithUnit(stacks[i],hand)).join(" · "),"subtle"));
        const history=element("ol",null,"ask-history");
        for(const [i,s] of hand.steps.slice(0,at).entries()) {
          const seat=hand.seats.findIndex(p=>p.name===s.actor);
          const total=s.action.startsWith("Sube") ? hand.table?.[i]?.bets[seat] : null;
          const amount=s.amount?amountWithUnit(total??s.amount,hand):"";
          history.append(element("li",[streets[s.street].label,s.actor,tr(s.action.replace(" (all-in)","")),
            amount,s.action.endsWith(" (all-in)")?"All-in":""].filter(Boolean).join(" ")));
        }
        stage.append(history,element("strong",tr("¿Qué harías y por qué?")));
        history.scrollTop=history.scrollHeight;
        const buttons=element("div",null,"actions");
        buttons.append(control("Ver mi decisión",()=>{modal.close();void openHand(hand.id,at,true);},"primario"),
          control("Marcar acción",async e=>{
            const button=e.currentTarget, mark={id:hand.id,step:at};
            button.disabled=true;
            try {
              if(!await invoke("decision",mark))await invoke("save_mark",mark);
              await refreshMark();
              window.dispatchEvent(new Event("marks-changed"));
              if(buttons.isConnected)buttons.append(element("span","✓"));
            } catch {button.disabled=false;if(button.isConnected)setStatus("study-dialog-status",tr("No se pudo guardar la marca."));}
          }),control("Siguiente",next));
        stage.append(buttons);return;
      }
      stage.replaceChildren(element("p",tr("No hay más decisiones en esta tanda.")),
        control("Decisiones marcadas",()=>{modal.close();byId("review-queue").click();}));
    }
    await next();
  }
  panel.open=stored(key+".fold")!=="1";
  panel.addEventListener("toggle",()=>store(key+".fold",panel.open?null:"1"));
  input.addEventListener("input",clear);
  byId("ask-form").onsubmit=e=>{e.preventDefault();submit();};
  byId("ask-try").onclick=()=>{byId("tour-dialog").close();byId("practice-start").click();};
  byId("ask-train").onclick=()=>practice(handFilter(filter.checked));
  window.addEventListener("study-report",render);
  window.addEventListener("library-changed",()=>{lastQuery="";clear();});
  modal.addEventListener("close",render);
  render();
})();
