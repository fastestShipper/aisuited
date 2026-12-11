(() => {
  const dialog = document.querySelector("#pedido");
  const form = document.querySelector("#pedido-form");
  const status = form.querySelector("output");
  const submit = form.querySelector("button[type=submit]");
  const idea = form.elements.idea;
  const adjuntos = form.elements.adjuntos;
  const cuenta = form.querySelector(".pd-cuenta");
  const miniaturas = form.querySelector(".pd-miniaturas");
  const MAX_ARCHIVOS = 3, MAX_BYTES = 2 * 1024 * 1024;
  // Claves de la tabla de locale.js; se traducen al mostrarlas.
  const MUCHOS = "Hay muchos pedidos. Prueba más tarde.";
  const REVISA = "Revisa el texto y usa capturas PNG, JPEG o WebP.";
  let requestId;
  document.querySelector("#btn-pedido").onclick = () => {
    document.querySelector("#help-dialog").close();
    dialog.showModal();
    idea.focus();
  };
  function estado(texto, tipo) {
    status.textContent = texto;
    if (tipo) status.dataset.estado = tipo; else delete status.dataset.estado;
  }
  function contar() {
    const n = idea.value.length;
    cuenta.textContent = `${n} / ${idea.maxLength}`;
    if (n > idea.maxLength - 50) cuenta.dataset.cerca = ""; else delete cuenta.dataset.cerca;
  }
  function peso(bytes) {
    return bytes < 1024 * 1024 ? `${Math.max(1, Math.round(bytes / 1024))} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }
  function encode(file) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onerror = reject;
      reader.onload = () => resolve(reader.result.split(",")[1]);
      reader.readAsDataURL(file);
    });
  }
  function quitar(indice) {
    const restantes = new DataTransfer();
    [...adjuntos.files].forEach((f, i) => { if (i !== indice) restantes.items.add(f); });
    adjuntos.files = restantes.files;
    pintarAdjuntos();
  }
  async function pintarAdjuntos() {
    const files = [...adjuntos.files];
    miniaturas.replaceChildren();
    for (const [i, file] of files.entries()) {
      const li = document.createElement("li");
      const img = document.createElement("img");
      img.alt = "";
      if (file.size <= MAX_BYTES) img.src = `data:${file.type};base64,${await encode(file)}`;
      const nombre = document.createElement("span");
      nombre.className = "pd-nombre";
      const titulo = document.createElement("span");
      titulo.textContent = file.name;
      const tam = document.createElement("small");
      tam.textContent = peso(file.size);
      nombre.append(titulo, tam);
      const boton = document.createElement("button");
      boton.type = "button";
      boton.textContent = "×";
      boton.setAttribute("aria-label", tr("Quitar {0}", file.name));
      boton.onclick = () => quitar(i);
      li.append(img, nombre, boton);
      miniaturas.append(li);
    }
    if (files.length > MAX_ARCHIVOS) estado(tr("Elige hasta {0} capturas.", MAX_ARCHIVOS), "error");
    else if (files.some(f => !f.size || f.size > MAX_BYTES)) estado(tr("Cada captura debe pesar menos de 2 MB."), "error");
    else estado("");
  }
  idea.oninput = () => { requestId = undefined; contar(); if (status.dataset.estado !== "error") estado(""); };
  adjuntos.onchange = () => { requestId = undefined; pintarAdjuntos(); };
  idea.onkeydown = e => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); form.requestSubmit(); } };
  form.onsubmit = async e => {
    e.preventDefault();
    if (submit.disabled) return;
    const text = idea.value.trim();
    const files = [...adjuntos.files];
    if (!text || files.length > MAX_ARCHIVOS || files.some(f => !f.size || f.size > MAX_BYTES)) {
      estado(tr("Escribe el pedido y elige hasta 3 imágenes de 2 MB."), "error"); idea.focus(); return;
    }
    requestId ||= crypto.randomUUID();
    submit.disabled = idea.disabled = adjuntos.disabled = true;
    estado(tr("Enviando…"));
    try {
      const demo = await window.__TAURI__.core.invoke("pedidos_demo_local");
      const url = demo ? "http://127.0.0.1:18567/api/pedidos" : "https://aisuited.app/api/pedidos";
      const response = await fetch(url, {method:"POST", credentials:"omit", referrerPolicy:"no-referrer",
        headers:{"Content-Type":"application/json"}, signal:AbortSignal.timeout(20000),
        body:JSON.stringify({id:requestId, text, images:await Promise.all(files.map(encode))})});
      if (!response.ok) {
        if (response.status === 429) throw Error(MUCHOS);
        if (response.status === 400) throw Error(REVISA);
        throw Error();
      }
      const receipt = await response.json();
      if (receipt.id !== requestId) throw Error();
      form.reset(); requestId = undefined; contar(); miniaturas.replaceChildren();
      estado(tr(demo ? "Pedido recibido en la demo local." : "Pedido recibido. Gracias por la idea."), "ok");
    } catch (error) {
      estado(tr([MUCHOS, REVISA].includes(error.message)
        ? error.message : "No se pudo confirmar el envío. Tu pedido sigue aquí para reintentar."), "error");
    } finally {
      submit.disabled = idea.disabled = adjuntos.disabled = false;
    }
  };
  contar();
})();
