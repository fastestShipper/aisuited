"use strict";

addTranslations(`
Reproducir sesión|Replay session|Reproduzir sessão|Session abspielen|回放本次牌局|Воспроизвести сессию
Reproducir torneo|Replay tournament|Reproduzir torneio|Turnier abspielen|回放整个锦标赛|Воспроизвести турнир
Volver a la selección|Back to my selection|Voltar à seleção|Zurück zur Auswahl|返回原先选择|Вернуться к выборке
Sesiones anteriores|Older sessions|Sessões anteriores|Ältere Sessions|较早的牌局|Более ранние сессии
Sesiones siguientes|Newer sessions|Sessões mais recentes|Neuere Sessions|较新的牌局|Более поздние сессии
Las sesiones de cash se separan después de 30 minutos sin manos.|Cash sessions split after more than 30 minutes without hands.|As sessões de cash são separadas após mais de 30 minutos sem mãos.|Cashgame-Sessions werden nach mehr als 30 Minuten ohne Hände getrennt.|现金桌超过 30 分钟没有手牌即划分为另一场。|Кеш-сессии разделяет пауза более 30 минут.
No se pudo cargar la lista de sesiones.|Could not load sessions.|Não foi possível carregar as sessões.|Sessions konnten nicht geladen werden.|无法加载牌局列表。|Не удалось загрузить сессии.
Elegir mano {0}|Select hand {0}|Selecionar mão {0}|Hand {0} auswählen|选择手牌 {0}|Выбрать раздачу {0}
Elegir esta página|Select this page|Selecionar esta página|Diese Seite auswählen|选择此页|Выбрать эту страницу
Quitar esta página|Deselect this page|Desmarcar esta página|Diese Seite abwählen|取消选择此页|Снять выбор со страницы
Vaciar selección|Clear selection|Limpar seleção|Auswahl leeren|清空选择|Снять выбор
Reproducir {0} manos elegidas|Replay {0} selected hands|Reproduzir {0} mãos selecionadas|{0} ausgewählte Hände abspielen|回放所选的 {0} 手牌|Воспроизвести выбранные раздачи ({0})
{0} manos elegidas|{0} selected hands|{0} mãos selecionadas|{0} ausgewählte Hände|已选择 {0} 手牌|Выбрано раздач: {0}
{0} manos|{0} hands|{0} mãos|{0} Hände|{0} 手牌|Раздач: {0}
Puedes elegir hasta 2.000 manos. Para revisar toda una sesión usa «Reproducir sesión».|Select up to 2,000 hands. To review a whole session choose Replay session.|Selecione até 2.000 mãos. Para rever uma sessão inteira, use Reproduzir sessão.|Bis zu 2.000 Hände sind auswählbar. Für die ganze Session wähle Session abspielen.|最多可选 2,000 手牌。要查看整场，请选择回放本次牌局。|Можно выбрать до 2 000 раздач. Для просмотра всей сессии нажмите «Воспроизвести сессию».
`);

// La biblioteca devuelve el filtro de una sesión con todos sus campos, también los vacíos.
function tidyFilter(value) {
  return Object.fromEntries(Object.entries(value ?? {}).filter(([key, item]) => item != null && item !== "" && (item !== false || key==="threeBetPot")
    && !(Array.isArray(item) && !item.length)
    && !(typeof item === "object" && !Array.isArray(item) && !Object.keys(item).length)));
}

function sessionTitle(row) {
  const tournament = row.format === "tournament";
  return [displayValue("site",row.site),tournament ? tr("Torneo")+" "+row.tournament : row.game].join(" · ");
}

(() => {
  const pageSize = 6;
  const picked = new Set();
  const sessions = byId("session-list");
  const foot = element("footer",null,"pie-panel");
  const caption = element("p",tr("Las sesiones de cash se separan después de 30 minutos sin manos."),"meta");
  const buttons = element("div",null,"sesion-botones");
  const newer = control("Sesiones siguientes", () => loadSessions(currentOffset - pageSize));
  const older = control("Sesiones anteriores", () => loadSessions(currentOffset + pageSize));
  buttons.append(newer,older);
  foot.append(caption,buttons);
  sessions.after(foot);
  older.hidden = newer.hidden = foot.hidden = true;
  const pickControls = element("div",null,"sesion-botones");
  byId("hands-wrap").before(pickControls);
  const status = element("output", "");
  status.setAttribute("aria-live","polite");
  const pageButton = control("Elegir esta página", togglePage);
  const clear = control("Vaciar selección", () => { picked.clear(); updateChecks(); });
  const start = control("", () => play({handIds:[...picked]},tr("{0} manos elegidas",formatCount(picked.size))));
  pickControls.append(pageButton,start,clear,status);
  pickControls.hidden = true;
  const back = control("Volver a la selección", restore);
  byId("replayer-title").after(back);
  back.hidden = true;
  let savedView = null;
  let currentOffset = 0;
  let lastVersion = -1;
  let sequence = 0;

  // Las cantidades llevan la moneda de la sesión; los torneos conservan sus fichas. En bb, cada
  // mano cuenta con la ciega grande de su nivel, como el bb/100 (montos.js).
  function paintSessionResult(node,row) {
    const inBb = amountUnit==="bb" && row.resultBb!=null;
    const value = inBb ? row.resultBb : row.result;
    node.classList.remove("is-win","is-loss");
    node.title = "";
    delete node.dataset.nota;
    if(inBb) {
      node.replaceChildren(formatBb(row.resultBb,true).slice(0,-3),element("span","bb","monto-unidad"));
      if(row.handsWithoutBb) {
        node.dataset.nota="missing";
        node.title=tr("{0} manos sin ciega grande no cuentan en bb.",formatCount(row.handsWithoutBb));
      }
    } else if(row.result==null) node.textContent="—";
    else {
      const units={format:row.format,currency:row.currency};
      node.textContent=(isCash(units)?formatMoney(row.result,true):formatChips(row.result,true))+" "+displayValue("currency",row.currency);
      node.title=exactAmount(row.result,units);
    }
    if(value) node.classList.add(value>0?"is-win":"is-loss");
  }

  function localDate(seconds) {
    return new Intl.DateTimeFormat(activeLang,{dateStyle:"short",timeStyle:"short"}).format(seconds*1000);
  }

  async function loadSessions(offset) {
    const request = ++sequence;
    try {
      const items = await invoke("study_sessions",{offset,limit:pageSize+1});
      if(request!==sequence)return;
      currentOffset = offset;
      const visible = items.slice(0,pageSize);
      const rows = document.createDocumentFragment();
      for(const row of visible) {
        const li = document.createElement("li");
        const tournament = row.format === "tournament";
        const title = sessionTitle(row);
        const main = element("div",null,"sesion-main");
        main.append(element("strong", title),element("span",localDate(row.from)+" – "+localDate(row.to-1),"meta"));
        const result = element("span",null,"sesion-resultado");
        paintSessionResult(result,row);
        li.append(main,element("span",tr("{0} manos",formatCount(row.hands)),"sesion-manos"),result,
          control(tournament?"Reproducir torneo":"Reproducir sesión",()=>play(row.filter,title)));
        rows.append(li);
      }
      sessions.replaceChildren(rows);
      newer.hidden = !offset;
      older.hidden = items.length<=pageSize;
      buttons.hidden = newer.hidden && older.hidden;
      foot.hidden = !items.length;
      byId("sessions-none").hidden = items.length>0 || offset>0;
      // Inicio reutiliza esta misma lectura para «Últimas manos».
      if(!offset) window.dispatchEvent(new CustomEvent("sessions-loaded",{detail:visible}));
    } catch {
      if(request!==sequence)return;
      sessions.replaceChildren(element("li",tr("No se pudo cargar la lista de sesiones.")));
      sessions.append(control("Reintentar",()=>loadSessions(offset)));
      byId("sessions-none").hidden = true;
    }
  }

  async function play(value,title) {
    if (!savedView) {
      savedView={base:study.base,drill:study.drill,title:study.title,groupPage:study.groupPage,
        offset:state.page.offset,hand:state.hand?.id,step:state.step,selected:state.selectedId,
        river:filter.checked,scrollY:window.scrollY,focus:document.activeElement,view:currentView};
    }
    back.hidden=false;
    showView("replayer");
    await setBase(tidyFilter(value),title,"first");
    if(currentView==="replayer") replayer.focus();
  }

  async function restore() {
    const previous=savedView;
    if(!previous)return;
    savedView=null;
    back.hidden=true;
    study.base=previous.base; study.drill=previous.drill; study.title=previous.title;
    study.groupPage=previous.groupPage;
    filter.checked=previous.river;
    datesFromFilter();
    void saveStudyPreferences();
    void refreshStudy();
    await showPage(previous.offset);
    if(previous.hand) await openHand(previous.hand,previous.step);
    else {
      state.handRequest++;
      state.hand=null; state.handLoading=false; state.step=0;
      byId("replayer-empty").hidden=false;
      byId("hand-meta").textContent="";
      delete byId("hand-meta").dataset.handId;
      byId("seats").replaceChildren();
      for(const slot of boardSlots) slot.replaceChildren();
      byId("pot").textContent="—";
      setStatus("action-status","");
      setStatus("replay-status","");
    }
    state.selectedId=previous.selected;
    updateControls();
    showView(previous.view);
    previous.focus?.focus?.({preventScroll:true});
    window.scrollTo({top:previous.scrollY,behavior:"instant"});
  }

  function updateChecks() {
    const choices = [...sessions.ownerDocument.querySelectorAll("#hands-body input.sesion-elegir")];
    let all = choices.length>0;
    for (const input of choices) {
      input.checked=picked.has(input.value);
      all &&= input.checked;
    }
    pageButton.textContent=tr(all?"Quitar esta página":"Elegir esta página");
    start.textContent=tr("Reproducir {0} manos elegidas",formatCount(picked.size));
    clear.hidden = start.hidden = picked.size===0;
    pageButton.hidden = !choices.length;
    pickControls.hidden = !choices.length && picked.size===0;
    status.textContent="";
  }

  function togglePage() {
    const ids=state.page.hands.map(h=>h.id);
    const remove=ids.every(id=>picked.has(id));
    if(!remove && picked.size+ids.filter(id=>!picked.has(id)).length>2000) {
      status.textContent=tr("Puedes elegir hasta 2.000 manos. Para revisar toda una sesión usa «Reproducir sesión».");
      return;
    }
    for(const id of ids) remove ? picked.delete(id) : picked.add(id);
    updateChecks();
  }

  window.actualizarSesiones = version => {
    for (const row of byId("hands-body").rows) {
      if (row.querySelector(".sesion-elegir")) continue;
      const input=document.createElement("input");
      input.className="sesion-elegir";
      input.type="checkbox"; input.value=row.dataset.handId;
      input.setAttribute("aria-label",tr("Elegir mano {0}",input.value));
      input.onchange=()=>{
        if(input.checked && picked.size>=2000) {
          input.checked=false;
          status.textContent=tr("Puedes elegir hasta 2.000 manos. Para revisar toda una sesión usa «Reproducir sesión».");
          return;
        }
        if(input.checked) picked.add(input.value);
        else picked.delete(input.value);
        updateChecks();
      };
      row.cells[0].prepend(input);
    }
    updateChecks();
    if(lastVersion!==version){
      lastVersion=version;
      void loadSessions(0);
    }
  };
  if(state.libraryReady) window.actualizarSesiones(state.libraryVersion);
  window.addEventListener("amount-unit",()=>{ if(lastVersion>=0) void loadSessions(currentOffset); });
})();
