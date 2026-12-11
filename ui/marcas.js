(() => {
  "use strict";
  const queue = document.getElementById("review-queue");
  const edit = document.getElementById("review-edit");
  if (!queue || !edit) return;
  const translations = {
    es:["Decisiones marcadas","Etiqueta y nota","Etiqueta","Nota","Estado","Pendiente","Para después","Revisada","Guardar","Cerrar","Abrir decisión","Aún no hay decisiones marcadas.","Acción","Anterior","Siguiente","Abre una mano en el replayer.","No se pudo actualizar la decisión."],
    en:["Bookmarked decisions","Tag and note","Tag","Note","Status","Pending","For later","Reviewed","Save","Close","Open decision","No decisions marked yet.","Action","Previous","Next","Open a hand in the replayer.","Could not update the decision."],
    pt:["Decisões marcadas","Etiqueta e nota","Etiqueta","Nota","Estado","Pendente","Para depois","Revisada","Salvar","Fechar","Abrir decisão","Ainda não há decisões marcadas.","Ação","Anterior","Próxima","Abra uma mão no replayer.","Não foi possível atualizar a decisão."],
    de:["Markierte Entscheidungen","Label und Notiz","Label","Notiz","Status","Offen","Für später","Geprüft","Speichern","Schließen","Entscheidung öffnen","Noch keine Entscheidungen markiert.","Aktion","Zurück","Weiter","Öffne eine Hand im Replayer.","Die Entscheidung konnte nicht aktualisiert werden."],
    zh:["已标记的决策","标签和笔记","标签","笔记","状态","待复盘","稍后复盘","已复盘","保存","关闭","打开决策","还没有标记的决策。","行动","上一页","下一页","请先在回放中打开一手牌。","无法更新决策。"],
    ru:["Отмеченные решения","Метка и заметка","Метка","Заметка","Статус","В очереди","На потом","Разобрано","Сохранить","Закрыть","Открыть решение","Отмеченных решений пока нет.","Действие","Назад","Далее","Откройте раздачу в реплеере.","Не удалось обновить решение."]
  };
  const w = i => (translations[document.documentElement.lang] || translations.es)[i];
  const states = ["pending","later","reviewed"];
  const popup = document.createElement("dialog");
  popup.className = "dialog wide-dialog";
  popup.id = "marks-dialog";
  popup.setAttribute("aria-labelledby", "marks-title");
  document.body.append(popup);
  let offset = 0;
  let version = 0;
  function frame(title) {
    popup.replaceChildren();
    const header = element("header",null,"study-head");
    const h = element("h2",title);
    h.id = "marks-title";
    const close = control(w(9), () => popup.close());
    header.append(h,close);
    popup.append(header);
    const body = element("div");
    popup.append(body);
    if (!popup.open) popup.showModal();
    return body;
  }
  function message(body, text) {
    const p = element("p",text);
    p.setAttribute("role","status");
    body.append(p);
  }
  function field(body, label, input) {
    const wrap = element("label",label);
    wrap.append(input);
    body.append(wrap);
  }
  async function refreshBadge() {
    // El botón de la cabecera conserva su icono: el texto y el contador van en sus propios nodos.
    const label = queue.querySelector(".btn-label"), badge = queue.querySelector(".badge");
    label.textContent = w(0);
    queue.title = w(0);
    try {
      const result = await invoke("review_marks",{offset:0,limit:1});
      badge.textContent = result.pending ? formatCount(result.pending) : "";
      badge.hidden = !result.pending;
    } catch { badge.hidden = true; }
  }
  async function showEditor(id,step) {
    const request = ++version;
    const body = frame(w(1));
    try {
      if (!id) { message(body,w(15)); return; }
      const mark = await invoke("decision",{id,step});
      if (request !== version || !popup.open) return;
      const form = element("form",null,"review-form");
      const tag = element("input"), note = element("textarea"), status = element("select");
      tag.maxLength = 100; note.maxLength = 3000; note.rows = 4;
      tag.value = mark?.label || ""; note.value = mark?.note || "";
      for (const [index,value] of states.entries()) status.append(option(value,w(index+5)));
      status.value = mark?.status || "pending";
      field(form,w(2),tag); field(form,w(3),note); field(form,w(4),status);
      const save = element("button",w(8)); save.type="submit"; form.append(save);
      form.onsubmit = async event => {
        event.preventDefault();
        save.disabled=true;
        try {
          if (!mark) await invoke("save_mark",{id,step});
          await invoke("update_review",{id,step,label:tag.value,note:note.value,status:status.value});
          state.mark = await invoke("resume_mark"); updateControls();
          await refreshBadge();
          if (request === version && popup.open) await showQueue();
        } catch { message(body,w(16)); save.disabled=false; }
      };
      body.append(form); tag.focus();
    } catch { message(body,w(16)); }
  }
  async function showQueue() {
    const request = ++version;
    const body = frame(w(0));
    try {
      const page = await invoke("review_marks",{offset,limit:20});
      if (!popup.open || request !== version) return;
      if (!page.items.length) message(body,w(11));
      const list = element("ul",null,"item-list");
      for (const mark of page.items) {
        const row = element("li");
        row.append(element("strong",mark.label || mark.game),
                   element("span",mark.id+" · "+w(12)+" "+(mark.step+1)+" · "+w(5+states.indexOf(mark.status))));
        if (mark.note) row.append(element("p",mark.note));
        row.append(control(w(10),()=>{popup.close();void openHand(mark.id,mark.step,true);}),
          control(w(1),()=>showEditor(mark.id,mark.step)));
        list.append(row);
      }
      body.append(list);
      if(offset>0) body.append(control(w(13),()=>{offset-=20;void showQueue();}));
      if(offset+20<page.total) body.append(control(w(14),()=>{offset+=20;void showQueue();}));
    } catch { message(body,w(16)); }
  }
  queue.onclick=()=>{offset=0;void showQueue();};
  edit.onclick=()=>showEditor(state.hand?.id,state.step);
  window.addEventListener("marks-changed",refreshBadge);
  void refreshBadge();
})();
