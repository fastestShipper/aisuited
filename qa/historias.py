"""En Xvfb, sobre la biblioteca sintética. El destino de compartir se simula sin salir de la app."""
import base64
import json
import sys
import tempfile
import time
from pathlib import Path
import gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk, Gdk, Gio, GLib
from control import WebKit, wait_for, xdotool
from e2e import UI, Session, Report

def run(binary, results):
    results.mkdir()
    with tempfile.TemporaryDirectory(dir=results) as temp:
        driver=WebKit(binary,Path(temp),results)
        ui=UI(driver)
        session=Session(ui,Report(results,binary),None)
        def ready():
            return ui.read("return !document.querySelector('#spot-save')?.disabled && !!document.querySelector('.spot-preview canvas:not([hidden])')")
        def change(selector,i):
            ui.read("""const node=document.querySelector(arguments[0]);node.selectedIndex=arguments[1];
                       node.dispatchEvent(new Event('change'));""",selector,i)
            wait_for("PNG listo",ready)
        def capture(name):
            (results/(name+".png")).write_bytes(driver.screenshot())
        try:
            session.open()
            session.skip_tour()
            ui.click("#ask-sample")
            wait_for("muestra",lambda:ui.visible("#practice-bar") and ui.text("#summary-meta").startswith("4 "))
            ui.read('void openHand("h1-a2fb405801",999,true)')
            wait_for("replayer",lambda:ui.visible("#btn-share-hand") and not ui.read("return state.handLoading"))
            ui.click("#btn-share-hand")
            wait_for("imagen",ready)
            assert ui.read("return document.querySelector('#spot-classic').getAttribute('aria-pressed')==='true'")
            change("#spot-decision",3)
            print(ui.text("#study-dialog-body"),flush=True)
            print(ui.read("return spotAt(state.hand,Number(document.querySelector('#spot-decision').value))"),flush=True)
            for i,dims in enumerate([(1080,1920),(1080,1080),(1600,900)]):
                change("#spot-format",i)
                assert ui.read("const c=document.querySelector('.spot-preview canvas');return [c.width,c.height]")==list(dims)
                capture("panel-"+str(i))
                data=ui.read("return document.querySelector('.spot-preview canvas').toDataURL().split(',')[1]")
                (results/("spot-"+str(i)+".png")).write_bytes(base64.b64decode(data))
                ui.click("#spot-copy")
                wait_for("copia en GTK",lambda: "copiada" in ui.text("#study-dialog-status"),5)
                image=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_image()
                assert image and (image.get_width(),image.get_height())==dims
                print("portapapeles",dims,flush=True)
            ui.click("#spot-table")
            wait_for("diseño mesa",ready)
            for i,dims in enumerate([(1080,1920),(1080,1080),(1600,900)]):
                change("#spot-format",i)
                assert ui.read("const c=document.querySelector('.spot-preview canvas');return [c.width,c.height]")==list(dims)
                label=ui.read("return document.querySelector('.spot-preview canvas').getAttribute('aria-label')")
                assert "Mesa" in label and "En mesa" in label and not any(x in label for x in ["Hero","Sample","Resultado"]),label
                capture("panel-mesa-"+str(i))
                data=ui.read("return document.querySelector('.spot-preview canvas').toDataURL().split(',')[1]")
                png=base64.b64decode(data)
                assert png!=(results/("spot-"+str(i)+".png")).read_bytes()
                (results/("mesa-"+str(i)+".png")).write_bytes(png)
            change("#spot-format",0)
            ui.click("#spot-save")
            time.sleep(.8)
            windows=xdotool("search","--onlyvisible","--name",".").stdout.splitlines()
            titles=[(id,xdotool("getwindowname",id).stdout.strip()) for id in windows]
            print(titles,flush=True)
            # La ventana principal es «aiSuited» o «aiSuited Lite»; el diálogo de guardar, otra.
            dialog=next(id for id,title in titles if title and not title.startswith("aiSuited") and "WebKit" not in title)
            xdotool("windowfocus","--sync",dialog).check_returncode()
            dest=results/"guardada.png"
            xdotool("key","ctrl+a").check_returncode()
            xdotool("type","--delay","10",str(dest)).check_returncode()
            time.sleep(.45)
            xdotool("key","Return").check_returncode()
            wait_for("guardar",lambda:dest.exists(),5)
            wait_for("confirmación",lambda:"guardada" in ui.text("#study-dialog-status"))
            assert dest.read_bytes()[16:24]==(1080).to_bytes(4,"big")+(1920).to_bytes(4,"big")
            # El bus privado recibe la solicitud ShowItems, sin abrir el gestor en el escritorio.
            called=[]
            def reveal(bus,sender,path,iface,method,params,invocation):
                called.extend(params.unpack()[0])
                invocation.return_value(None)
            bus=Gio.bus_get_sync(Gio.BusType.SESSION,None)
            name="org.freedesktop.FileManager1"
            reply=bus.call_sync("org.freedesktop.DBus","/org/freedesktop/DBus","org.freedesktop.DBus","RequestName",
                GLib.Variant("(su)",(name,4)),None,Gio.DBusCallFlags.NONE,1000,None)
            assert reply.unpack()[0]==1
            spec=Gio.DBusNodeInfo.new_for_xml('<node><interface name="org.freedesktop.FileManager1"><method name="ShowItems"><arg type="as" direction="in"/><arg type="s" direction="in"/></method></interface></node>')
            bus.register_object("/org/freedesktop/FileManager1",spec.interfaces[0],reveal,None,None)
            ui.click("#spot-reveal")
            def received():
                while GLib.MainContext.default().iteration(False): pass
                return called
            assert wait_for("selección en carpeta",received,4)==[dest.as_uri()]
            wait_for("fin de selección",ready)
            ui.read("""Object.defineProperties(navigator,{
                canShare:{value:({files})=>files.length===1 && files[0].type==="image/png"},
                share:{value:async data=>{const f=data.files[0];window.payload=[Object.keys(data),f.name,f.size];throw new DOMException("Cancel","AbortError")}}
            });""")
            change("#spot-format",1)
            assert not ui.visible("#spot-reveal")
            ui.click("#spot-share")
            payload=wait_for("entrega al selector",lambda:ui.read("return window.payload"))
            assert payload[:2]==[["files"],"aiSuited-mesa-river-1080x1080.png"] and payload[2]>10000
            assert not ui.text("#study-dialog-status")
            change("#spot-decision",4)
            full_label=ui.read("return document.querySelector('.spot-preview canvas').getAttribute('aria-label')")
            assert all(word in full_label for word in ["Mano completa","Ciegas","Preflop","Flop","Turn","River","Resultado","cobra"]),full_label
            capture("mano-completa")
            change("#spot-unit",1)
            change("#spot-decision",0)
            assert "Resultado" not in ui.read("return document.querySelector('.spot-preview canvas').getAttribute('aria-label')")
            capture("preflop")
            ui.read("document.querySelector('#study-dialog').close();void openHand('h1-a2fb405802',999,true)")
            wait_for("Omaha",lambda:ui.read("return state.hand.game==='PLO4' && !state.handLoading"))
            ui.click("#btn-share-hand")
            wait_for("vista Omaha",ready)
            assert ui.read("return document.querySelector('#spot-table').getAttribute('aria-pressed')==='true'")
            capture("omaha")
            label=ui.read("return document.querySelector('.spot-preview canvas').getAttribute('aria-label')")
            assert sorted(label.split(" · ")[3].split())==["8h","9h","Ad","As"],label
            ui.click("#spot-classic")
            wait_for("vuelta al clásico",ready)
            assert ui.read("return document.querySelector('#spot-classic').getAttribute('aria-pressed')==='true'")
            print("ambos diseños, preferencia, gestor, menú simulado y PLO4 OK",flush=True)
            (results/"resultado.json").write_text(json.dumps(dict(estado="ok",selectorSimulado=payload)))
            print("OK")
        except Exception:
            capture("fallo")
            print(ui.text("#study-dialog-status"),flush=True)
            raise
        finally:
            driver.stop()
            time.sleep(.6)  # SQLite termina de cerrar el perfil temporal.

if __name__=="__main__":
    run(Path(sys.argv[1]).resolve(),Path(sys.argv[2]).resolve())
