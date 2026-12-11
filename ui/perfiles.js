(() => {
  "use strict";
  const host = document.getElementById("player-profiles");
  if (!host) return;
  const text = {
    es:["Perfil de jugador","Cambiar de perfil","Nuevo perfil","Crear","Elige otro nombre o revisa la biblioteca."],
    en:["Player profile","Switch profile","New profile","Create","Choose another name or check the library."],
    pt:["Perfil do jogador","Trocar de perfil","Novo perfil","Criar","Escolha outro nome ou confira a biblioteca."],
    de:["Spielerprofil","Profil wechseln","Neues Profil","Erstellen","Anderen Namen wählen oder Bibliothek prüfen."],
    zh:["玩家档案","切换档案","新档案","创建","请选择其他名称或检查牌库。"],
    ru:["Профиль игрока","Сменить профиль","Новый профиль","Создать","Выберите другое имя или проверьте библиотеку."]
  };
  const profileReasons=[
    "El nombre de perfil debe tener entre 1 y 70 caracteres.",
    "Ya existe un perfil con ese nombre.",
    "Vuelve a tu biblioteca para realizar esta operación.",
    "Cierra el cliente de poker para estudiar tus manos terminadas.",
  ];
  async function draw() {
    const labels = text[document.documentElement.lang] || text.es;
    const title=element("h3",labels[0]);
    const group=element("div",null,"actions");
    host.replaceChildren(title,group);
    try {
      const profiles=await invoke("player_profiles");
      if(!group.isConnected) return;
      const select=element("select");
      select.setAttribute("aria-label",labels[0]);
      // El perfil 0 nace como «Principal»: mientras conserve ese nombre, se muestra en el idioma elegido.
      for(const p of profiles){const item=option(String(p.id),p.id===0&&p.name==="Principal"?tr("Principal"):p.name);item.selected=p.selected;select.append(item);}
      const name=element("input");name.maxLength=70;name.placeholder=labels[2];name.setAttribute("aria-label",labels[2]);
      async function change(id,newName) {
        const controls=group.querySelectorAll("button,input,select");
        controls.forEach(el=>{el.disabled=true;});
        try {
          // Un guardado de preferencias fallido ya avisó; no debe impedir cambiar de perfil.
          await pendingWrite.catch(()=>{});
          const chosen=await invoke("select_player_profile",{id,name:newName});
          sessionStorage.setItem("aiSuited.profileId",String(chosen));
          location.reload();
        } catch (error) {
          // Los motivos que explica la biblioteca (nombre repetido, cliente de poker
          // abierto…) se muestran; un error técnico conserva el aviso general.
          setStatus("tools-status",profileReasons.includes(error)?tr(error):labels[4]); controls.forEach(el=>{el.disabled=false;});
        }
      }
      group.append(select,control(labels[1],()=>change(Number(select.value),null)),name,
        control(labels[3],()=>{if(name.value.trim())void change(null,name.value.trim());}));
    } catch { setStatus("tools-status",labels[4]); }
  }
  document.getElementById("btn-library-tools")?.addEventListener("click",draw);
})();
