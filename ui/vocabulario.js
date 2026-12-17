"use strict";

// Definición portable, sin id del perfil, resultados ni manos.
function textoAtajo({frase,filtro}) {
  return JSON.stringify({schema:"aiSuited.phrase/v1",frase,filtro});
}
function leerAtajo(texto) {
  const r=JSON.parse(texto);
  if(r?.schema!=="aiSuited.phrase/v1" || Object.keys(r).length!==3 ||
     typeof r.frase!=="string" || !r.frase.trim() || r.frase.length>180 ||
     !filtersValid(r.filtro) || !Object.keys(r.filtro).length)throw new Error(tr("Condiciones no admitidas."));
  return {frase:r.frase,filtro:r.filtro};
}
function vocabulario(operation,args={}) {
  return invoke("vocabulary",{operation,args});
}

function panelAtajos(titulo) {
  const body=showStudyDialog(titulo);
  const panel=element("div",null,"vertical phrase-panel");
  if(practiceMode)panel.append(element("p",tr("En práctica, los atajos se borran al salir."),"subtle"));
  body.append(panel);
  return panel;
}
function botonesAtajo(...items) {
  const row=element("div",null,"scope-controls");
  row.append(...items);
  return row;
}
function avisoAtajo(panel,error) {
  if(panel.isConnected)setStatus("study-dialog-status",String(error));
}
function editarAtajo({id,frase="",filtro={}}={}) {
  const panel=panelAtajos(id?"Editar atajo":"Enseñar una frase");
  const name=element("input");
  name.id="phrase-name";
  name.value=frase;
  name.maxLength=180;
  name.autocomplete="off";
  const form=ruleFilterForm(filtro,true);
  const preview=element("p",null,"scenario-info");
  function update(){
    const filter=form.read();
    preview.textContent=filterLabel(filter)||tr("Elige al menos una condición.");
  }
  const save=control("Guardar",async()=>{
    const filter=form.read();
    if(!name.value.trim()){name.focus();return;}
    if(!Object.keys(filter).length || !filtersValid(filter)){
      avisoAtajo(panel,"Revisa la frase y las condiciones.");return;
    }
    save.disabled=true;
    try {
      await vocabulario("guardar_frase",{id,frase:name.value.trim(),filtro:filter});
      if(panel.isConnected)await abrirAtajos();
    } catch(err){avisoAtajo(panel,err);}
    finally {save.disabled=false;}
  },"primario");
  save.id="phrase-save";
  panel.append(element("p",tr("Guarda una palabra o frase completa para este filtro. Solo se usará en este perfil."),"subtle"),
    formField("Palabra o frase",name),form.node,preview,botonesAtajo(save,control("Cancelar",abrirAtajos,"tonal")));
  form.node.addEventListener("change",update);
  form.node.addEventListener("input",update);
  update();
  name.focus();
  name.select();
}

function transferirAtajo(entry) {
  const panel=panelAtajos(entry?"Compartir atajo":"Importar atajo");
  const field=element("textarea");
  field.id="phrase-text";
  field.rows=5;
  field.maxLength=12000;
  if(entry){
    field.value=textoAtajo(entry);
    field.readOnly=true;
    panel.append(element("p",tr("Comparte solo la frase y sus condiciones. Revisa que no contengan datos personales."),"subtle"));
  }
  const action=entry?control("Copiar texto",async()=>{
    field.focus();field.select();
    let ok=false;
    try {ok=document.execCommand("copy");} catch { /* Selección manual. */ }
    if(!ok && navigator.clipboard?.writeText){
      try {await navigator.clipboard.writeText(field.value);ok=true;} catch { /* Selección manual. */ }
    }
    avisoAtajo(panel,ok?"Texto copiado.":"Selecciona y copia el texto.");
  },"primario"):control("Revisar atajo",()=>{
    try {editarAtajo(leerAtajo(field.value));}
    catch {avisoAtajo(panel,"Condiciones no admitidas.");}
  },"primario");
  panel.append(formField(entry?"Compartir atajo":"Pega el texto del atajo",field),
    botonesAtajo(action,control("Volver",abrirAtajos,"tonal")));
  field.focus();
}

async function abrirAtajos(){
  const panel=panelAtajos("Mis frases");
  panel.append(botonesAtajo(control("Enseñar una frase",()=>editarAtajo(),"primario"),
    control("Importar atajo",()=>transferirAtajo(),"tonal")));
  try {
    const {propias}=await vocabulario("personales");
    if(!panel.isConnected)return;
    if(!propias.length)panel.append(element("p",tr("Todavía no has guardado frases en este perfil."),"subtle"));
    for(const item of propias) {
      const row=element("div",null,"rule-row");
      const label=element("div",null,"item-name");
      label.append(element("strong",item.frase),element("p",filterLabel(item.filtro),"subtle"));
      if(item.conflicto)label.append(element("p",tr("La app ya reconoce esta expresión. Elige otra."),"aviso"));
      else row.append(control("Buscar",()=>{
        byId("study-dialog").close();
        byId("ask-input").value=item.frase;
        byId("ask-form").requestSubmit();
      },"tonal"));
      row.prepend(label);
      row.append(control("Editar atajo",()=>editarAtajo(item),"text-action"),
        control("Compartir",()=>transferirAtajo(item),"text-action"),
        control("Quitar",()=>{
          row.replaceChildren(label,control("Confirmar eliminación",async()=>{
            try {
              await vocabulario("quitar_frase",{id:item.id});
              if(panel.isConnected)await abrirAtajos();
            } catch(err){avisoAtajo(panel,err);}
          },"primario"),control("Cancelar",abrirAtajos,"tonal"));
        },"text-action"));
      panel.append(row);
    }
  } catch(err){avisoAtajo(panel,err);}
}
