"""Cliente MCP por stdio. No abre agentes ni la biblioteca del jugador."""
import json
from pathlib import Path
import subprocess
import sys


def run(exe, readonly):
    args = [exe, 'mcp', '--ejemplo'] + (['--solo-lectura'] if readonly else [])
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding='utf8') as proc:
        def rpc(method, params):
            print(json.dumps(dict(jsonrpc='2.0',id=1,method=method,params=params)), file=proc.stdin, flush=True)
            return json.loads(proc.stdout.readline())

        def call(name, error=False, **data):
            r=rpc('tools/call',dict(name=name,arguments=data))['result']
            assert r['isError']==error, r
            text=r['content'][0]['text']
            print(name, 'rechazo esperado' if error else 'OK')
            return text if error else json.loads(text)

        try:
            assert 'result' in rpc('initialize',{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'prueba-local','version':'1'}})
            uri='aisuited://skills/aisuited-vocabulario/SKILL.md'
            assert uri in [r['uri'] for r in rpc('resources/list',{})['result']['resources']]
            assert 'guardar_frase' in rpc('resources/read',dict(uri=uri))['result']['contents'][0]['text']
            tools={t['name'] for t in rpc('tools/list',{})['result']['tools']}
            assert {'listar_vocabulario','probar_frase'} <= tools
            assert ('guardar_frase' in tools) == ('quitar_frase' in tools) == (not readonly)
            listing=call('listar_vocabulario')
            assert not listing['propias'] and 'call' in listing['incluido']['sinonimos']
            if readonly:
                for name in ['guardar_frase','quitar_frase']:
                    assert rpc('tools/call',dict(name=name,arguments={}))['error']['code']==-32602
                print('Modo de solo lectura OK')
                return
            for phrase in ['Pagué 2bb en el river y perdí','I called 2bb on the river and lost','Paguei 2bb no river e perdi']:
                hit=call('probar_frase',frase=phrase)
                assert hit['filtro']==dict(wager='call:river:2bb',outcome='lost'),hit
                assert call('buscar_manos',filtro=hit['filtro'])['total']==2
            phrase='Mi farol favorito'
            assert call('probar_frase',frase=phrase)['filtro'] is None
            saved=call('guardar_frase',frase=phrase,filtro=dict(position='SB'))
            assert call('probar_frase',frase=phrase)['filtro']==dict(position='SB')
            call('guardar_frase',True,frase='Pagué el shove',filtro=dict(position='BB'))
            call('guardar_frase',True,frase=phrase.lower(),filtro=dict(position='BB'))
            call('guardar_frase',id=saved['id'],frase='Mi otra línea',filtro=dict(wager='shove:any'))
            assert call('listar_vocabulario')['propias'][0]['frase']=='Mi otra línea'
            call('quitar_frase',id=saved['id'])
            assert not call('listar_vocabulario')['propias']
        finally:
            proc.stdin.close()
            proc.wait(timeout=8)
            assert proc.returncode==0


if __name__=='__main__':
    for readonly in (False,True):
        run(str(Path(sys.argv[1]).resolve()),readonly)
