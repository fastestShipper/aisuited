(() => {
  "use strict";
  const button = document.getElementById("btn-curve");
  if (!button) return;
  const labels={
    es:["Curva de resultados","Cerrar","No hay manos para esta selección.","Elige una moneda de cash o un solo torneo para mostrar la curva.","Resultado","Con showdown","Sin showdown","Desde","Hasta","Ver manos del tramo","Fichas","No se pudo cargar la curva."],
    en:["Results graph","Close","No hands in this selection.","Select one cash currency or a single tournament to display the graph.","Result","Showdown","Non-showdown","From","To","View hands in range","Chips","Could not load the graph."],
    pt:["Curva de resultados","Fechar","Não há mãos nesta seleção.","Escolha uma moeda de cash ou um único torneio para exibir a curva.","Resultado","Com showdown","Sem showdown","De","Até","Ver mãos do período","Fichas","Não foi possível carregar a curva."],
    de:["Ergebniskurve","Schließen","Keine Hände für diese Auswahl.","Für die Kurve eine Cash-Währung oder ein einzelnes Turnier auswählen.","Ergebnis","Mit Showdown","Ohne Showdown","Von","Bis","Hände im Zeitraum öffnen","Chips","Kurve konnte nicht geladen werden."],
    zh:["成绩曲线","关闭","当前选择没有牌局。","请选择同一种现金桌货币或单场锦标赛。","结果","摊牌","未摊牌","从","至","查看所选牌局","筹码","无法加载曲线。"],
    ru:["График результатов","Закрыть","В выборке нет раздач.","Выберите одну валюту кеш-игры или отдельный турнир.","Результат","Со вскрытием","Без вскрытия","С","До","Раздачи за период","Фишки","Не удалось загрузить график."]
  };
  const dialog=element("dialog",null,"dialog wide-dialog");
  dialog.id="curve-dialog"; dialog.setAttribute("aria-labelledby","curve-title");
  document.body.append(dialog);
  let generation=0;
  dialog.addEventListener("close",()=>{generation++;});
  const token=(name,fallback)=>getComputedStyle(document.documentElement).getPropertyValue(name).trim()||fallback;
  // La curva de Inicio y este diálogo comparten la lectura de una misma selección.
  const read=selected=>window.resultGraph?window.resultGraph(selected):invoke("result_graph",{filter:selected});
  async function openCurve(selected) {
    const version=++generation;
    const w=labels[activeLang]||labels.es;
    const header=element("header",null,"study-head"), title=element("h2",w[0]);
    title.id="curve-title";header.append(title,control(w[1],()=>dialog.close()));
    dialog.replaceChildren(header);dialog.showModal();
    try {
      const data=await read(selected);
      if(version!==generation || !dialog.open)return;
      if(data.kind!=="data"){dialog.append(element("p",w[data.kind==="empty"?2:3]));return;}
      const points=data.points,unit=data.unit==="chips"?w[10]:data.unit;
      const num=n=>numberFormatter({maximumFractionDigits:2}).format(n);
      const day=t=>new Intl.DateTimeFormat(activeLang,{dateStyle:"medium"}).format(t*1000);
      const plot=element("canvas");plot.width=800;plot.height=240;plot.style.width="100%";plot.style.height="auto";
      plot.setAttribute("role","img");plot.setAttribute("aria-label",w[0]+" · "+unit);
      const caption=element("p");caption.setAttribute("role","status");
      const choices=element("div",null,"actions");
      const counts=points.reduce((n,p)=>({all:n.all+p.hands,covered:n.covered+p.covered,sampled:n.sampled+p.sampled}),{all:0,covered:0,sampled:0});
      const evName=counts.sampled?"All-in EV ≈":"All-in EV";
      const evCaption={es:"Manos con ajuste disponible",en:"Hands with adjustment available",pt:"Mãos com ajuste disponível",de:"Hände mit verfügbarer Anpassung",zh:"可计算调整值的牌局",ru:"Раздачи с доступной корректировкой"};
      const sampleCaption={es:"estimadas",en:"estimated",pt:"estimadas",de:"geschätzt",zh:"估算",ru:"оценочных"};
      const coverage=element("p",evName+" · "+(evCaption[activeLang]||evCaption.es)+" "+counts.covered+"/"+counts.all+" · "+counts.sampled+" "+(sampleCaption[activeLang]||sampleCaption.es),"subtle");
      // Cada serie tiene color y trazo propios: también se distinguen en Inkpaper.
      const lines=[
        ["net",w[4],token("--chart-1","#5cb8ff"),[]],
        ["showdown",w[5],token("--chart-3","#4ad968"),[7,4]],
        ["nonShowdown",w[6],token("--chart-4","#fedf43"),[2,4]],
        ["adjusted",evName,token("--chart-2","#ea8dff"),[10,4,2,4]],
      ];
      const active=new Set(["net"]);
      for(const [key,label] of lines){
        if(!points.some(p=>p[key]!=null))continue;
        const input=element("input");input.type="checkbox";input.checked=active.has(key);
        input.onchange=()=>{if(input.checked)active.add(key);else active.delete(key);draw();};
        const wrap=element("label",null,"check");wrap.append(input,document.createTextNode(" "+label));choices.append(wrap);
      }
      const ranges=element("div",null,"scope-controls");
      function slider(label,value) {
        const wrap=element("label",label),input=element("input");input.type="range";input.min="0";input.step="1";
        input.max=String(points.length-1);input.value=String(value);input.disabled=points.length===1;
        wrap.append(input);ranges.append(wrap);return input;
      }
      const lower=slider(w[7],0),upper=slider(w[8],points.length-1);
      lower.oninput=()=>{if(+upper.value<+lower.value)upper.value=lower.value;draw();};
      upper.oninput=()=>{if(+lower.value>+upper.value)lower.value=upper.value;draw();};
      const position=event=>{
        const rect=plot.getBoundingClientRect();
        const ratio=((event.clientX-rect.left)*800/rect.width-42)/746;
        return Math.min(points.length-1,Math.max(0,Math.round(ratio*points.length)-1));
      };
      let start=null;
      plot.onpointerdown=e=>{start=position(e);plot.setPointerCapture(e.pointerId);};
      plot.onpointermove=e=>{if(start===null)return;const at=position(e);lower.value=Math.min(start,at);upper.value=Math.max(start,at);draw();};
      plot.onpointerup=e=>{if(start===null)return;plot.onpointermove(e);start=null;};
      plot.onpointercancel=()=>{start=null;};
      function draw(){
        const a=+lower.value,b=+upper.value;
        const ctx=plot.getContext("2d");ctx.clearRect(0,0,800,240);
        const vals=points.flatMap(p=>[...active].map(k=>p[k]).filter(v=>v!=null));
        const min=Math.min(0,...vals),max=Math.max(0,...vals);
        const x=i=>42+i/points.length*746, y=v=>max===min?112:18+(max-v)/(max-min)*185;
        const ink=getComputedStyle(dialog).color;
        ctx.setLineDash([]);
        ctx.globalAlpha=.1;ctx.fillStyle=ink;
        ctx.fillRect(x(a),8,x(b+1)-x(a),200);
        ctx.globalAlpha=1;
        ctx.strokeStyle=token("--line-strong","#898989");ctx.lineWidth=1;
        ctx.beginPath();ctx.moveTo(x(0),y(0));ctx.lineTo(x(points.length),y(0));ctx.stroke();
        ctx.fillStyle=ink;ctx.font="12px "+(getComputedStyle(dialog).fontFamily||"sans-serif");
        ctx.fillText(num(max),0,16);ctx.fillText(num(min),0,206);
        for(const [key,,color,dash] of lines){
          if(!active.has(key))continue;
          ctx.strokeStyle=color;ctx.lineWidth=2.5;ctx.setLineDash(dash);ctx.beginPath();ctx.moveTo(x(0),y(0));
          let gap=false;points.forEach((p,i)=>{if(p[key]==null){gap=true;return;}if(gap)ctx.moveTo(x(i+1),y(p[key]));else ctx.lineTo(x(i+1),y(p[key]));gap=false;});ctx.stroke();
        }
        ctx.setLineDash([]);
        caption.textContent=day(points[a].from)+" – "+day(points[b].to-1)+" · "+w[4]+" "+num(points[b].net-(a?points[a-1].net:0))+" "+unit;
        lower.setAttribute("aria-valuetext",day(points[a].from));upper.setAttribute("aria-valuetext",day(points[b].to-1));
      }
      const apply=control(w[9],()=>{
        // El tramo queda dentro del período elegido: se toma la intersección en vez de
        // anidar dos rangos, para que el selector de fechas siga mostrándolo.
        const from=Math.max(points[+lower.value].from,selected.from??-Infinity);
        const to=Math.min(points[+upper.value].to,selected.to??Infinity);
        dialog.close();void setBase({...selected,from,to},w[0],"first");
        showView("manos",true);
      });
      dialog.append(choices,plot,caption,coverage,ranges,apply);draw();
    }catch{if(dialog.open&&version===generation)dialog.append(element("p",w[11]));}
  }
  window.abrirCurva=openCurve;
  button.onclick=()=>openCurve(handFilter(filter.checked));
})();
