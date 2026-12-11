// Exporta las capas del icono de aiSuited desde icono.html con Chromium sin ventana.
// Uso: node exportar.cjs CARPETA_DE_SALIDA [lado]
//   THREE_DIR: carpeta del paquete three 0.160.0 (por defecto, ./three junto a este archivo).
//   PERFIL_CHROMIUM: carpeta del perfil temporal de Chromium (por defecto, una nueva en /tmp).
// No usa la red: sirve los archivos en 127.0.0.1 y renderiza con SwiftShader.
const fs = require('node:fs'), os = require('node:os'), path = require('node:path'), http = require('node:http');
const { spawn } = require('node:child_process');

const aqui = __dirname;
const three = path.resolve(process.env.THREE_DIR || path.join(aqui, 'three'));
const salida = path.resolve(process.argv[2] || '.');
const lado = Number(process.argv[3] || 1024);
const perfil = process.env.PERFIL_CHROMIUM ? path.resolve(process.env.PERFIL_CHROMIUM) : fs.mkdtempSync(path.join(os.tmpdir(), 'aisuited-icono-'));
const tipos = { '.js': 'application/javascript', '.json': 'application/json', '.html': 'text/html; charset=utf-8' };

const srv = http.createServer((req, res) => {
  const ruta = decodeURIComponent(new URL(req.url, 'http://localhost').pathname);
  const [raiz, rel] = ruta.startsWith('/three/') ? [three, ruta.slice(7)] : [aqui, ruta.slice(1)];
  const f = path.resolve(raiz, rel);
  if (!f.startsWith(raiz + path.sep) || !fs.statSync(f, { throwIfNoEntry: false })?.isFile()) { res.writeHead(404).end(); return; }
  res.setHeader('Content-Type', tipos[path.extname(f)] || 'application/octet-stream');
  fs.createReadStream(f).pipe(res);
});
const espera = (ms) => new Promise((ok) => setTimeout(ok, ms));
let chrome, sock;

(async () => {
  fs.mkdirSync(salida, { recursive: true });
  fs.mkdirSync(perfil, { recursive: true });
  await new Promise((ok) => srv.listen(0, '127.0.0.1', ok));
  const desde = Date.now() - 50;
  chrome = spawn(process.env.CHROMIUM || 'chromium', ['--headless', '--disable-background-networking', '--no-first-run',
    '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--disable-dev-shm-usage',
    '--remote-debugging-port=0', '--user-data-dir=' + perfil, '--window-size=800,600', 'about:blank'], { stdio: 'ignore' });
  let puerto;
  // Un perfil reutilizado guarda el puerto de la vez anterior: solo vale el archivo nuevo.
  const marca = path.join(perfil, 'DevToolsActivePort');
  for (let i = 0; i < 100 && !puerto; i++) {
    await espera(100);
    try { if (fs.statSync(marca).mtimeMs >= desde) puerto = fs.readFileSync(marca, 'utf8').split('\n')[0]; } catch {}
  }
  if (!puerto) throw new Error('Chromium no abrió el puerto de depuración');
  const lista = await (await fetch('http://127.0.0.1:' + puerto + '/json/list')).json();
  sock = new WebSocket(lista.find((x) => x.type === 'page').webSocketDebuggerUrl);
  await new Promise((ok) => { sock.onopen = ok; });
  const pend = new Map(); let n = 0;
  sock.onmessage = (ev) => { const v = JSON.parse(ev.data); if (pend.has(v.id)) { pend.get(v.id)(v.result); pend.delete(v.id); } };
  const cdp = (method, params) => new Promise((ok) => { const id = ++n; pend.set(id, ok); sock.send(JSON.stringify({ id, method, params })); });
  await cdp('Page.navigate', { url: 'http://127.0.0.1:' + srv.address().port + '/icono.html?tam=' + lado + (process.env.CONSULTA ? '&' + process.env.CONSULTA : '') });
  for (let i = 0; i < 600; i++) {
    await espera(500);
    const r = await cdp('Runtime.evaluate', { expression: 'JSON.stringify({r: window.resultado || null, e: window.error || null})', returnByValue: true });
    const { r: res, e } = JSON.parse(r.result.value);
    if (e) throw new Error(e);
    if (res) {
      for (const [nombre, url] of Object.entries(res)) {
        const f = path.join(salida, nombre + '.png');
        fs.writeFileSync(f, Buffer.from(url.split(',')[1], 'base64'));
        console.log(f);
      }
      return;
    }
  }
  throw new Error('La escena no terminó a tiempo');
})().catch((e) => { console.error(e); process.exitCode = 1; }).finally(() => {
  sock?.close(); chrome?.kill(); srv.close();
  if (!process.env.PERFIL_CHROMIUM) setTimeout(() => fs.rmSync(perfil, { recursive: true, force: true }), 500);
});
