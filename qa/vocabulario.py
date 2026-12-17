"""Atajos en la interfaz real. Solo se usan perfiles desechables y las cuatro manos de práctica."""
import json
import sys
import tempfile
from pathlib import Path
from control import WebKit, wait_for
from e2e import UI, Session, Report


def run(binary, results, lang):
    results.mkdir(parents=True)
    with tempfile.TemporaryDirectory(dir=results) as temp:
        driver = WebKit(binary, Path(temp), results)
        ui = UI(driver)
        session = Session(ui, Report(results, binary), None)
        read, click = ui.read, ui.click

        def see(selector):
            wait_for(selector, lambda: ui.visible(selector))

        def capture(name):
            (results / (name + '.png')).write_bytes(driver.screenshot())

        def fill(selector, text):
            read("""const e=document.querySelector(arguments[0]);e.value=arguments[1];
                for (const type of ['input','change']) e.dispatchEvent(new Event(type,{bubbles:true}));""", selector, text)

        def search(phrase):
            fill('#ask-input', phrase)
            click('#ask-form button')
            see('#ask-result button')
            print(lang, phrase, ui.text('#ask-result'), flush=True)

        try:
            session.open()
            session.skip_tour()
            if lang != 'es':
                click('#btn-help')
                fill('#locale', lang)
                wait_for(lang, lambda: read("return document.documentElement.lang===arguments[0] && !document.querySelector('#help-dialog').open", lang))
            see('#ask-sample')
            click('#ask-sample')
            see('#practice-bar')
            if ui.visible('#tour-dialog[open]'):
                click('#btn-tour-skip')
            wait_for('cuatro manos', lambda: ui.text('#summary-meta').startswith('4 '))
            search('Pagué 2bb en el river y perdí' if lang=='es' else 'I called 2bb on the river and lost')
            assert '2 ' in ui.text('#ask-result') and ui.visible('#ask-result .primario')
            see("#home-chart")
            capture('busqueda')
            click('#ask-result button:nth-of-type(4)')
            see('#phrase-name')
            assert read('''return !!document.querySelector('.phrase-panel option[value="call:river:2bb"]:checked')''')
            assert '2bb' in ui.text('.phrase-panel .scenario-info')
            read("document.querySelector('#study-dialog').close()")
            # Lectura parcial: se busca con lo entendido, se nombra lo demás y se ofrece enseñarlo.
            partial='Manos donde pagué el river y perdí por una trampa' if lang=='es' else 'Hands where I called the river and lost to a trap'
            search(partial)
            notice=ui.text('#ask-result .ask-partial')
            assert ('No entendí: trampa' if lang=='es' else 'Not understood: trap') in notice, notice
            assert '2 ' in ui.text('#ask-result') and ui.visible('#ask-result .primario')
            capture('parcial')
            read("[...document.querySelectorAll('#ask-result button')].find(b=>b.textContent===arguments[0]).click()",
                 'Enseñar una frase' if lang=='es' else 'Teach a phrase')
            see('#phrase-name')
            assert read("return document.querySelector('#phrase-name').value")==partial
            assert 'river' in ui.text('.phrase-panel .scenario-info').lower()
            capture('parcial-ensenar')
            read("document.querySelector('#study-dialog').close()")
            phrase='Mi trampa favorita' if lang=='es' else 'My favorite trap'
            search(phrase)
            assert not ui.visible('#ask-result .primario')
            click('#ask-result button:last-child')
            see('#phrase-name')
            assert read("return document.querySelector('#phrase-name').value")==phrase
            fill('.phrase-panel .form-grid:first-child label:nth-child(2) select','lost')
            fill('.phrase-panel .form-grid:nth-of-type(2) label:last-child select','c')
            assert 'River' in ui.text('.phrase-panel .scenario-info')
            capture('ensenar')
            assert read('''const o=document.querySelector('.phrase-panel option[value="callShove:river"]');
                const select=o.closest('select');
                select.value=o.value;select.dispatchEvent(new Event('change',{bubbles:true}));
                const desc=document.querySelector('.phrase-panel .scenario-info').textContent;
                select.value='';select.dispatchEvent(new Event('change',{bubbles:true}));
                return desc.includes('Call vs all-in');''')
            fill('#phrase-name','call river')
            click('#phrase-save')
            see('#study-dialog-status')
            assert ui.visible('#phrase-name')
            capture('conflicto')
            fill('#phrase-name',phrase)
            click('#phrase-save')
            see('.phrase-panel .rule-row')
            capture('lista')
            click('.phrase-panel .rule-row button:nth-of-type(3)')
            see('#phrase-text')
            code=read("return document.querySelector('#phrase-text').value")
            assert json.loads(code)==dict(schema='aiSuited.phrase/v1',frase=phrase,filtro={'outcome':'lost','streetActions':{'river':'c'}})
            click('.phrase-panel button:last-child')
            see('.phrase-panel .rule-row')
            click('.phrase-panel .rule-row button:nth-of-type(2)')
            fill('#phrase-name',phrase+' II')
            click('#phrase-save')
            see('.phrase-panel .rule-row')
            assert phrase+' II' in ui.text('.phrase-panel')
            click('.phrase-panel .rule-row button:last-child')
            click('.phrase-panel .rule-row .primario')
            wait_for('eliminada',lambda:not ui.visible('.phrase-panel .rule-row'))
            click('.phrase-panel button.tonal')
            see('#phrase-text')
            fill('#phrase-text',code)
            click('.phrase-panel button.primario')
            see('#phrase-name')
            click('#phrase-save')
            see('.phrase-panel .rule-row')
            click('.phrase-panel .rule-row button.tonal')
            see('#ask-result .primario')
            assert '2 ' in ui.text('#ask-result')
            capture('atajo')
            print(lang,'OK · tamaño de la apuesta, colisión, alta, edición, eliminar, importar y buscar',flush=True)
        except Exception:
            capture('fallo')
            print(read("return document.querySelector('#study-dialog')?.innerText.slice(-550)"),flush=True)
            raise
        finally:
            driver.stop()


if __name__=='__main__':
    for language in sys.argv[3:] or ['es','en']:
        run(Path(sys.argv[1]).resolve(),Path(sys.argv[2]).resolve()/language,language)
