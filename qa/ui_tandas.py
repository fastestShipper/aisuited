"""Recorridos ampliados sobre la UI de la candidata instalada, en el perfil aislado de qa/e2e."""
import json
import time

from control import wait_for


def verify_workspace(suite):
    """Se ejecuta después del recorrido de importación de las cuatro manos de qa/generar.py."""
    ui = suite.ui

    def click_text(label, parent="#study-dialog"):
        clicked = ui.read(
            """const scope=document.querySelector(arguments[0]);
               const button=[...scope.querySelectorAll('button')].find(b=>
                 b.textContent.trim()===arguments[1] && b.getClientRects().length && !b.disabled);
               if (!button) return false;
               button.click(); return true;""",
            parent, label,
        )
        assert clicked, f"Control ausente o deshabilitado: {label}"

    def fill(selector, value):
        ui.read(
            """const field=document.querySelector(arguments[0]);field.value=arguments[1];
               field.dispatchEvent(new Event('input',{bubbles:true}));""",
            selector, value,
        )

    def language(code):
        # The Tauri WebView may briefly detach on reload.
        ui.click("#btn-help")
        ui.read("""const field=document.querySelector('#locale'); field.value=arguments[0];
                   field.dispatchEvent(new Event('change',{bubbles:true}));""", code)
        end=time.monotonic()+20
        while time.monotonic()<end:
            try:
                if ui.read(
                    """return document.documentElement.lang===arguments[0]
                      && !document.querySelector('#help-dialog').open
                      && document.querySelectorAll('#stat-grid article').length>0;""",
                    code,
                ):
                    return
            except (RuntimeError, OSError):
                pass
            time.sleep(.15)
        raise AssertionError(f"Idioma no persistido al recargar: {code}")

    # A portable filter contains only typed, local study predicates.
    if ui.visible("#clear-study"):
        ui.click("#clear-study")
    if ui.read("return document.querySelector('#filter-river-lost').checked;"):
        ui.click("#filter-river-lost")
    ui.click("#btn-spots")
    click_text("Importar regla")
    invalid=json.dumps({"schema":"aiSuited.study-rule/v1","kind":"filter",
                        "name":"Inválida","filter":{"opponent":"jugador"}})
    fill("#study-dialog textarea",invalid)
    click_text("Instalar regla")
    wait_for("rechazo de una regla fuera del esquema",lambda:ui.text("#study-dialog-status"))
    rule={"schema":"aiSuited.study-rule/v1","kind":"filter","name":"Prueba · NLHE ganado",
          "filter":{"all":[{"game":"NLHE"},{"outcome":"won"}]}}
    fill("#study-dialog textarea",json.dumps(rule))
    click_text("Instalar regla")
    wait_for("regla guardada",lambda:rule["name"] in ui.text("#study-dialog-body"))
    applied=ui.read(
        """const row=[...document.querySelectorAll('#study-dialog .rule-row')].find(r=>
               r.querySelector('.item-name')?.textContent===arguments[0]);
           const btn=[...row.querySelectorAll('button')].find(b=>b.textContent==='Aplicar');
           btn.click();return true;""",rule["name"])
    assert applied
    wait_for("una mano NLHE con resultado positivo",
             lambda:len(suite.rows())==1 and suite.rows()[0]["label"].startswith("NLHE")
             and float(suite.rows()[0]["result"].replace("+","").replace(",","."))>0)
    # Locale switches reload the application; the player's active filter survives.
    localized_import={"en":"Import hands","pt":"Importar mãos","de":"Hände importieren",
                      "zh":"导入手牌","ru":"Импорт раздач","es":"Importar manos"}
    for lang,button_text in localized_import.items():
        language(lang)
        ui.navigate("manos")
        assert ui.text("#btn-import")==button_text, f"Etiqueta de importación en {lang}"
        wait_for(f"selección persistente en {lang}", lambda:len(suite.rows())==1)
    # A practice library must not inherit the real filter or hero mark.
    ui.click("#btn-help")
    ui.click("#practice-start")
    wait_for("inicio de práctica",lambda:ui.visible("#practice-bar"))
    ui.navigate("manos")
    wait_for("biblioteca de práctica aislada",lambda:ui.visible("#practice-bar") and len(suite.rows())==4)
    assert not ui.visible("#btn-import") and not ui.visible("#btn-csv")
    assert not ui.visible("#clear-study"), "La práctica heredó el filtro privado."
    ui.click("#practice-end")
    wait_for("fin de práctica",lambda:not ui.visible("#practice-bar"))
    ui.navigate("manos")
    wait_for("restauración de vista privada",lambda:not ui.visible("#practice-bar") and len(suite.rows())==1)
    assert rule["name"] in ui.text("#selection-label")
    ui.click("#clear-study")
    appearance_profiles=verify_appearance_profiles(suite,click_text,fill)
    return {"aparienciaPerfiles":appearance_profiles,"idiomas":["en","pt","de","zh","ru","es"],"regla":rule,
            "manosFiltradas":1,"manosPractica":4,"reglaIncompatibleRechazada":True}


def verify_lite_appearance(ui):
    # aiSuited Lite has a single interface: Apariencia explains it and offers no palettes.
    ui.click("#btn-help")
    ui.click("#btn-appearance")
    wait_for("Apariencia de aiSuited Lite",lambda:ui.read(
        """const d=document.querySelector('#study-dialog[open]');
           return !!d && [...d.querySelectorAll('h3')].some(h=>h.textContent.trim()==='aiSuited Lite')
             && ![...d.querySelectorAll('button')].some(b=>/paleta|tema/i.test(b.textContent));"""))
    ui.click("#study-dialog form[method=dialog] button")
    wait_for("Apariencia cerrada",lambda:not ui.visible("#study-dialog[open]"))
    wait_for("Lite sigue en Ultra Light",lambda:ui.read(
        """const r=document.documentElement;
           return r.dataset.edicion==='lite' && r.dataset.theme==='inkpaper' && r.dataset.vidrio==='solido'
             && r.dataset.movimiento==='quieto' && getComputedStyle(document.querySelector('#theme-switch')).display==='none';"""))


def verify_appearance_profiles(suite,click_text,fill):
    ui=suite.ui
    if getattr(suite,"lite",False):
        verify_lite_appearance(ui)
        return verify_profiles(suite,click_text,fill)
    # The actual applied app chrome is checked after importing an Omarchy palette.
    ui.click("#btn-help")
    ui.click("#btn-appearance")
    click_text("Importar paleta")
    fill("#study-dialog textarea",'background="#182536"\nforeground="#ebf2fc"\naccent="#e97191"')
    click_text("Vista previa")
    fill("#study-dialog .builder-form input[type=text]","Perfil de prueba")
    click_text("Guardar y aplicar")
    wait_for("paleta aplicada al escritorio",lambda:ui.read(
        """return document.documentElement.dataset.palette==='custom'
            && getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()==='#182536';"""))
    # The color changes immediately. The save finishes by reopening the list.
    wait_for("paleta guardada en la lista de Apariencia",lambda:ui.read(
        """return document.querySelector('#study-dialog[open] .rule-row[aria-current=true] .item-name')
            ?.textContent.trim()==='Perfil de prueba';"""))
    ui.click("#study-dialog form[method=dialog] button")
    wait_for("Apariencia cerrada",lambda:not ui.visible("#study-dialog[open]"))
    ui.click("label:has(#theme-inkpaper)")
    wait_for("Inkpaper aplicado",lambda:ui.read(
        """return document.documentElement.dataset.theme==='inkpaper'
            && ['#fff','#ffffff'].includes(getComputedStyle(document.documentElement).getPropertyValue('--bg').trim());"""))
    ui.click("label:has(#theme-grafito)")
    wait_for("paleta recuperada",lambda:ui.read(
        "return getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()==='#182536';"))
    return verify_profiles(suite,click_text,fill)


def verify_profiles(suite,click_text,fill):
    ui=suite.ui
    ui.click("#btn-library-tools")
    wait_for("selector de perfiles",lambda:ui.visible("#player-profiles input"))
    original_id=ui.read("return document.querySelector('#player-profiles select').value;")
    fill("#player-profiles input","Segundo estudiante")
    # Cambiar de perfil recarga la página: se marca la página vieja antes del clic y se espera
    # al documento nuevo, ya cargado (a medio cargar aún no existe #tools-dialog).
    ui.read("window.__qaAntesDelPerfil = true;")
    click_text("Crear","#player-profiles")
    wait_for("cambio a biblioteca nueva",lambda:ui.reloaded(
        "return sessionStorage.getItem('aiSuited.profileId')!==arguments[0] && !document.querySelector('#tools-dialog').open;",
        "__qaAntesDelPerfil",original_id))
    wait_for("tour inicial del nuevo perfil",lambda:ui.visible("#tour-dialog[open]"))
    ui.click("#btn-tour-skip")
    wait_for("tour cerrado",lambda:not ui.visible("#tour-dialog[open]"))
    wait_for("perfil sin manos",lambda:ui.visible(".primer-inicio") and len(suite.rows())==0)
    assert ui.read("return document.documentElement.dataset.palette!=='custom';")
    ui.click("#btn-library-tools")
    wait_for("dos perfiles",lambda:ui.read("return document.querySelectorAll('#player-profiles select option').length===2;"))
    ui.read("document.querySelector('#player-profiles select').value=arguments[0]; window.__qaAntesDelPerfil = true;",original_id)
    ui.click("#player-profiles .actions button")
    wait_for("regreso al perfil original",lambda:ui.reloaded(
        "return sessionStorage.getItem('aiSuited.profileId')===arguments[0] && !document.querySelector('#tools-dialog').open;",
        "__qaAntesDelPerfil",original_id))
    ui.navigate("manos")
    if getattr(suite,"lite",False):
        wait_for("perfil original de Lite con sus cuatro manos",lambda:len(suite.rows())==4 and ui.read(
            "return document.documentElement.dataset.edicion==='lite' && document.documentElement.dataset.theme==='inkpaper';"))
        return {"edicion":"lite","manosPerfilNuevo":0,"manosPerfilOriginal":4}
    wait_for("perfil original con su paleta y sus cuatro manos",lambda:len(suite.rows())==4 and ui.read(
        """return document.documentElement.dataset.palette==='custom'
           && getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()==='#182536';"""))
    return {"paleta":"Perfil de prueba","fondo":"#182536","manosPerfilNuevo":0,"manosPerfilOriginal":4}
