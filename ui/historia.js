"use strict";

// El dibujo y el archivo reciben solo esta proyección del estado ANTERIOR a la decisión.
const spotFormats = [
  {name:"Instagram Stories", width:1080, height:1920, ratio:"9:16"},
  {name:"WhatsApp · Discord", width:1080, height:1080, ratio:"1:1"},
  {name:"X", width:1600, height:900, ratio:"16:9"}
];
const spotMoves = new Map([
  ["Pasa","Check"],["Iguala","Call"],["Sube","Raise"],["Se retira","Fold"],["Apuesta","Bet"]
]);
function spotMove(step) {
  return spotMoves.get(step.action.replace(/ \(all-in\)$/,""));
}
function spotChoices(hand) {
  if(!hand?.hero || hand.seats.filter(p=>p.name===hand.hero).length!==1) return [];
  return hand.steps.flatMap((s,i)=>s.actor===hand.hero && spotMove(s) ? [i] : []);
}
// Solo etiquetas controladas y datos numéricos. Nunca se dibuja texto del historial.
const spotPosts = new Map([
  ["Pone el ante","Ante"],["Pone la ciega pequeña","SB"],["Pone la ciega grande","BB"],
  ["Pone la ciega del botón","BTN blind"],["Pone el ante vivo","Live ante"],
  ["Pone el straddle","Straddle"],["Pone fichas","Post"],["La sala añade fichas al bote","Drop"]
]);
function spotAt(hand,index) {
  const complete=index==="full";
  if(complete) index=hand.steps.length;
  else if(!spotChoices(hand).includes(index)) return null;
  const hero=hand.seats.findIndex(p=>p.name===hand.hero);
  const before=hand.steps.slice(0,index);
  const street=(complete?before.at(-1):hand.steps[index])?.street;
  const board=before.at(-1)?.board ?? [];
  if(hero<0 || !Object.hasOwn(streets,street) || board.length!==streets[street].cards ||
    !/^(NLHE|PLO[456]|PLO4 Hi\/Lo)$/.test(hand.game) ||
    ![2,4,5,6].includes(hand.heroCards.length) ||
    ![...board,...hand.heroCards].every(c=>/^[2-9TJQKA][shdc]$/.test(c))) return null;
  const table=index===0 ? {stacks:hand.seats.map(p=>p.stack),bets:hand.seats.map(()=>0)} : hand.table?.[index-1];
  if(!table || ![...table.stacks,...table.bets].every(Number.isFinite)) return null;
  const position=i=>{
    const label=hand.positions?.[i];
    if(!["BB","SB","BTN","CO","MP1","MP2","EP"].includes(label)) return "P"+(i+1);
    return hand.positions.indexOf(label)===hand.positions.lastIndexOf(label)?label:label+(i+1);
  };
  const history=[],opening={},active=new Set();
  let pot=0,paidOut=false;
  for(const [i,s] of before.entries()) {
    if(!Object.hasOwn(streets,s.street)||!Number.isFinite(s.amount)||!Number.isFinite(s.pot)) return null;
    if(s.action==="Se reparten cartas comunitarias") {
      opening[s.street]=s.pot;
      pot=s.pot;
      continue;
    }
    const seat=hand.seats.findIndex(p=>p.name===s.actor);
    const action=s.action.replace(/ \(all-in\)$/,"");
    const post=spotPosts.get(action),returned=action==="Recupera la apuesta no igualada";
    const collect=action==="Cobra del bote";
    const move=post??spotMove(s)??(returned?"Refund":collect?"Win":null);
    if(!move || (seat<0 && move!=="Drop" && !returned) || (collect && !complete)) return null;
    if(seat>=0) active.add(seat);
    const amount=move==="Raise"?hand.table[i]?.bets[seat]:s.amount;
    if(!Number.isFinite(amount)) return null;
    if(!collect) {
      if(post || opening[s.street]==null) opening[s.street]=post?s.pot:pot;
      pot=s.pot;
    } else paidOut=true;
    history.push({street:s.street,group:post?"posts":collect?"paid":s.street,player:seat<0?"":position(seat),
      move,amount,allIn:s.action.endsWith(" (all-in)")});
  }
  if(complete && !paidOut) return null;
  const folded=new Set(history.filter(m=>m.move==="Fold").map(m=>m.player));
  const players=hand.seats.map((_,i)=>i)
    .filter(i=>!hand.sittingOut?.[i] || active.has(i) || i===hero)
    .sort((i,j)=>hand.seats[i].seat-hand.seats[j].seat)
    .map(i=>({position:position(i),button:hand.buttonSeat>0 && hand.buttonSeat===hand.seats[i].seat,
      stack:hand.seats[i].stack,now:table.stacks[i],bet:table.bets[i],folded:folded.has(position(i))}));
  if(players.some(p=>![p.stack,p.now,p.bet].every(Number.isFinite))) return null;
  const stack=table.stacks[hero];
  const price=Math.max(0,Math.max(...table.bets)-table.bets[hero]);
  const rivals=players.filter(p=>p.position!==position(hero) && !folded.has(p.position));
  const other=rivals.length===1 ? {position:rivals[0].position,stack:rivals[0].now} : null;
  const positive=n=>Number.isFinite(n) && n>0?n:null;
  const amountPosted=move=>history.find(m=>m.move===move&&!m.allIn)?.amount;
  const bb=hand.bbAssumed?null:positive(hand.bb);
  const antes=history.filter(m=>m.move==="Ante");
  return {game:hand.game,format:["cash","tournament"].includes(hand.format)?hand.format:null,street,board,history,other,
    cards:hand.heroCards,position:position(hero),stack,pot,opening,players,complete,
    call:complete?null:Math.min(stack,price),bb,unit:bb?"bb":"native",
    currency:hand.format==="cash" && ["USD","EUR","GBP","CAD","CNY","BRL","RUB","INR","MXN","USDT","C$"].includes(hand.currency)?hand.currency:null,
    level:hand.format==="tournament"?positive(hand.level):null,max:positive(hand.maxSeats),
    sb:positive(hand.sb)??positive(amountPosted("SB")),
    ante:positive(hand.ante)??(antes.length && antes.every(m=>m.amount===antes[0].amount)?antes[0].amount:null)};
}

function spotUnit(s) { return s.bb && s.unit==="bb"?"bb":s.currency||tr("fichas"); }
function spotNumber(value,digits=10,min=0) {
  return numberFormatter({minimumFractionDigits:min,maximumFractionDigits:digits}).format(value);
}
function spotAmount(s,n,withUnit=true) {
  const bb=spotUnit(s)==="bb";
  const value=bb?n/s.bb:n;
  let amount=spotNumber(value,bb?3:10);
  if(value!==0 && Math.abs(value)<0.0005 && bb) amount=spotNumber(value,10);
  return amount+(withUnit?" "+spotUnit(s):"");
}
function spotStakes(s) {
  const raw=n=>n==null?"—":spotNumber(n,10,s.currency?2:0);
  const values=[];
  if(s.level) values.push(tr("Nivel {0}",s.level));
  values.push(tr("Ciegas")+" "+raw(s.sb)+" / "+raw(s.bb)+(s.currency?" "+s.currency:""));
  if(s.ante) values.push("Ante "+raw(s.ante));
  return values.join("    ·    ");
}

// Una entrada por acción, en orden. Solo agrupamos antes idénticos que pagó toda la mesa.
function spotSections(s) {
  const money=n=>spotAmount(s,n,false);
  const initial=s.players.map(p=>({player:p.position,text:(p.button && p.position!=="BTN"?"(BTN) ":"")+money(p.stack)}));
  const groups=[{label:tr("Stacks"),sub:tr("Iniciales"),items:initial}];
  const posts=s.history.filter(m=>m.group==="posts");
  const antes=posts.filter(m=>m.move==="Ante");
  const uniform=antes.length===s.players.length && new Set(antes.map(m=>m.player)).size===s.players.length &&
    antes.every((m,i)=>m===posts[i] && !m.allIn && m.amount===antes[0].amount);
  function item(m) {
    const amount=m.amount>0?money(m.amount):"";
    const action=m.player===m.move && (m.move==="SB"||m.move==="BB")?"":
      m.move==="Win"?tr("cobra"):m.move==="Refund"?tr("recupera"):m.move;
    return {player:m.player,text:[action,amount,m.allIn?"all-in":""].filter(Boolean).join(" ")};
  }
  if(posts.length) {
    const items=uniform?[{player:"Ante",text:antes.length+" × "+money(antes[0].amount)},...posts.slice(antes.length).map(item)]:posts.map(item);
    groups.push({label:tr("Aportes"),items});
  }
  for(const [street,info] of Object.entries(streets)) {
    const items=s.history.filter(m=>m.group===street).map(item);
    const current=street===s.street;
    if(current && !s.complete) items.push({player:s.position,text:"?",question:true});
    if(!items.length) items.push({player:"",text:tr("Sin acción")});
    const pot=s.opening[street]??(current?s.pot:0);
    groups.push({label:tr(info.label),sub:tr("Bote")+" "+money(pot),items,current:current&&!s.complete});
    if(current) break;
  }
  if(s.complete) groups.push({label:tr("Resultado"),items:s.history.filter(m=>m.group==="paid").map(item),current:true});
  return groups;
}

// Se parte únicamente entre jugadas. Cada página conserva la mesa y sus datos.
function spotPages(s,f,measure) {
  const tall=f.height>f.width,wide=f.width>f.height;
  const size=tall?36:wide?30:29,max=wide?554:770;
  const rowHeight=tall?63:wide?55:41;
  const sectionGap=tall?24:wide?21:13;
  const capacity=tall?738:wide?712:423;
  const groups=spotSections(s);
  const pages=[[]];
  let used=0;
  for(const group of groups) {
    const rows=[];
    let row=[],width=0;
    for(const item of group.items) {
      const label=(item.player?item.player+"  ":"")+item.text;
      const length=Math.ceil(measure(label,size))+6;
      if(row.length && width+size+length>max){rows.push(row);row=[];width=0;}
      if(row.length) width+=size;
      row.push({...item,width:length});
      width+=length;
    }
    if(row.length) rows.push(row);
    const groupHeight=rows.length*rowHeight+sectionGap;
    if(used && used+groupHeight>capacity && groupHeight<=capacity) {pages.push([]);used=0;}
    while(rows.length) {
      if(used+rowHeight+sectionGap>capacity) {pages.push([]);used=0;}
      const n=Math.floor((capacity-used-sectionGap)/rowHeight);
      const part=rows.splice(0,n);
      pages.at(-1).push({label:group.label,sub:group.sub,current:group.current,rows:part});
      used+=part.length*rowHeight+sectionGap;
    }
  }
  return {pages,size,rowHeight,sectionGap,capacity};
}

function layoutSpot(canvas,s,f) {
  const c=canvas.getContext("2d");
  return spotPages(s,f,(str,size)=>{
    c.font="650 "+size+"px 'Geist', sans-serif";
    return c.measureText(str).width;
  });
}

// El orden de los asientos se gira para que el jugador quede abajo. Los números
// originales se usan en spotAt para ordenar, nunca para rotular la imagen.
function spotSeats(s) {
  const i=s.players.findIndex(p=>p.position===s.position);
  const players=s.players.slice(i).concat(s.players.slice(0,i));
  const n=players.length;
  const coordinates=[[.5,.892]];
  if(n>12) {
    // Para las mesas muy numerosas, dejamos libre el espacio de las cartas propias.
    const side=Math.floor((n-1)/3),top=n-1-2*side;
    for(let j=0;j<side;j++) coordinates.push([.054,.88-.76*j/(side-1)]);
    for(let j=0;j<top;j++) coordinates.push([.13+.74*j/(top-1),.065]);
    for(let j=0;j<side;j++) coordinates.push([.946,.12+.76*j/(side-1)]);
  } else {
    const side=n>=10?3:n>=6?2:n>=4?1:0;
    const bottom=n>=8?1:0;
    const top=n-1-side*2-bottom*2;
    if(bottom) coordinates.push([.16,.857]);
    for(let j=0;j<side;j++) coordinates.push([.098, .50+((side-1)/2-j)*.237]);
    for(let j=0;j<top;j++) coordinates.push([.5+(j-(top-1)/2)*(top>3?.21:.25),.108]);
    for(let j=0;j<side;j++) coordinates.push([.902,.50+(j-(side-1)/2)*.237]);
    if(bottom) coordinates.push([.84,.857]);
  }
  return players.map((p,i)=>({...p,x:coordinates[i][0],y:coordinates[i][1]}));
}

function drawSpotTable(ctx,s,rect,paint) {
  const {left,top,width:w,height:h}=rect;
  const {box,cards,text}=paint;
  const cx=left+w/2,cy=top+h/2;
  const gold="#ffcf72",pale="#e7efff",navy="#071222",aqua="#72f5db";
  const large=s.players.length>12;
  const money=n=>spotAmount(s,n,spotUnit(s)==="bb");
  const seats=spotSeats(s);
  function oval(inset,color) {
    const width=w*.904-inset*2,height=h*.83-inset*2;
    box(cx-width/2,cy-height/2,width,height,height*.5,color);
  }
  const edge=ctx.createLinearGradient(0,top,0,top+h);
  edge.addColorStop(0,"#fff0b5");edge.addColorStop(.45,"#b37835");edge.addColorStop(1,"#ffdd88");
  const felt=ctx.createRadialGradient(cx,cy,0,cx,cy,w*.45);
  felt.addColorStop(0,"#18579b");felt.addColorStop(.78,"#143977");felt.addColorStop(1,"#0e2347");
  ctx.save();
  ctx.shadowColor="#020515d0";ctx.shadowBlur=22;ctx.shadowOffsetY=10;
  oval(0,edge);
  ctx.restore();
  oval(3,navy);oval(14,edge);oval(16,felt);
  oval(34,"#ffffff13");oval(36,felt);
  const pre=!s.board.length,slots=pre?s.cards.length:5;
  const size=Math.min(h*.219,(w*.54-8*(slots-1))/slots);
  cards(pre?s.cards:s.board,cx,cy-size*.675,size,8,slots);
  const font=Math.min(35,h*.075,w*.04);
  const pot=tr("Bote").toUpperCase()+"   "+money(s.pot);
  text(pot,cx,cy-h*.218,font,pale,"center",w*.54);
  const delta=s.stack-seats[0].stack;
  const answer=s.complete?tr("Tu balance")+"   "+(delta>0?"+":"")+money(delta):tr("Para pagar")+"   "+money(s.call);
  text(answer,cx,cy+h*.218,font,gold,"center",w*.55);
  const nameSize=Math.min(h*.057,w*.032),valueSize=Math.min(h*.063,w*.034);
  for(const [index,p] of seats.entries()) {
    const x=left+p.x*w,y=top+p.y*h;
    const own=index===0;
    const width=own?w*.426:w*.184;
    const height=h*.204;
    const bet=p.bet>0 && !p.folded;
    const fg=own?navy:p.folded?"#abb7cf":pale;
    if(large && !own) {
      // En mesas excepcionales, la lista de stacks identifica cada posición.
      text(p.position,x,y,Math.min(22,w*.024),fg,"center",w*.072);
      continue;
    }
    box(x-width/2,y-height/2,width,height,17,own?gold:p.folded?"#475474":"#92baf2");
    if(!own) box(x-width/2+2,y-height/2+2,width-4,height-4,15,p.folded?"#1c2943":navy);
    let center=x,space=width-14;
    if(own&&!pre) {
      const cardSize=Math.min(height*.61,(width*.52-4*(s.cards.length-1))/s.cards.length);
      const cardArea=cardSize*s.cards.length+4*(s.cards.length-1);
      cards(s.cards,x-width/2+cardArea/2+10,y-cardSize*.675,cardSize,4);
      center+=(cardArea+10)/2;
      space-=cardArea+10;
    }
    const lines=bet?3:2;
    const gap=height/(lines+.35);
    const label=(own?tr("Tú").toUpperCase()+" · ":"")+p.position;
    text(label,center,y-gap*(lines-1)/2,nameSize,own?navy:p.folded?fg:"#9fc3ff","center",space);
    text(p.folded?"Fold":p.now===0&&!s.complete?"All-in":money(p.now),center,y+(bet?0:gap*.5),valueSize,fg,"center",space);
    if(bet) text(tr("En mesa")+" "+money(p.bet),center,y+gap,nameSize*.88,own?"#512e00":aqua,"center",space);
    if(p.button) {
      const r=Math.min(17,height*.169);
      const bx=x+width/2-r*.63,by=y-height/2+r*.65;
      box(bx-r-2,by-r-2,2*r+4,2*r+4,r+2,navy);
      box(bx-r,by-r,2*r,2*r,r,"#fff9e6");
      text("D",bx,by,r*1.35,navy,"center",r*1.7);
    }
  }
}

function drawSpot(canvas,s,format,layout=layoutSpot(canvas,s,format),page=0) {
  const {width:w,height:h}=format;
  canvas.width=w;
  canvas.height=h;
  const c=canvas.getContext("2d");
  const tall=h>w,wide=w>h;
  const mesa=s.design==="table";
  const white="#f7fff9",mint=mesa?"#b7d5ff":"#96ffcc",lime=mesa?"#ffcf72":"#ddff78",muted=mesa?"#b6c6e0":"#b0cdc8";
  function box(x,y,width,height,r,color) {
    c.beginPath();c.roundRect(x,y,width,height,r);c.fillStyle=color;c.fill();
  }
  function text(t,x,y,size,color=white,align="left",max=w-100,weight=700,font="Geist") {
    c.font=weight+" "+size+"px '"+font+"', sans-serif";
    const width=c.measureText(t).width;
    if(width>max) c.font=weight+" "+size*max/width+"px '"+font+"', sans-serif";
    c.textAlign=align;c.textBaseline="middle";c.fillStyle=color;c.fillText(t,x,y);
  }
  function glyph(path,x,y,scale,color) {
    c.save();c.translate(x,y);c.scale(scale,scale);c.fillStyle=color;c.fill(new Path2D(path));c.restore();
  }
  const club=byId("marca-trebol").querySelector("path").getAttribute("d");
  const suitPath={
    c:club,d:"M0 0L38 50L0 100L-38 50Z",
    h:"M0 99C-10 86 -49 57 -49 29C-49 0 -14 -9 0 16C14 -9 49 0 49 29C49 57 10 86 0 99Z",
    s:"M0 0C-9 14 -46 39 -46 60C-46 84 -21 89 -6 75Q-7 91 -18 100H18Q7 91 6 75C21 89 46 84 46 60C46 39 9 14 0 0Z"
  };
  function cards(values,cx,y,size,gap,slots=values.length) {
    const height=size*1.35;
    for(let i=0;i<slots;i++) {
      const x=cx-(slots*size+(slots-1)*gap)/2+i*(size+gap);
      const card=values[i];
      if(!card) {
        box(x,y,size,height,size*.095,"#ffffff0d");
        c.setLineDash([9,8]);c.strokeStyle="#ffffff42";c.lineWidth=2;c.stroke();c.setLineDash([]);
        continue;
      }
      const suit=card[1],rank=card[0]==="T"?"10":card[0];
      const color={s:"#172335",h:"#da2349",d:"#125dc0",c:"#007751"}[suit];
      c.save();c.shadowColor="#0006";c.shadowBlur=16;c.shadowOffsetY=9;
      box(x,y,size,height,size*.095,"#fcfffe");c.restore();
      text(rank,x+size*.5,y+size*.39,size*.68,color,"center",size*.80);
      glyph(suitPath[suit],x+size*.5,y+size*.76,size*.0047,color);
    }
  }
  const bg=c.createLinearGradient(0,0,w*.5,h);
  if(mesa) {bg.addColorStop(0,"#101932");bg.addColorStop(.38,"#162d59");bg.addColorStop(1,"#080e20");}
  else {bg.addColorStop(0,"#091920");bg.addColorStop(.44,"#083c35");bg.addColorStop(1,"#07151c");}
  c.fillStyle=bg;c.fillRect(0,0,w,h);
  const glow=c.createRadialGradient(w*.91,h*.22,0,w*.91,h*.22,w*.76);
  glow.addColorStop(0,mesa?"#556cff3d":"#20bc842e");glow.addColorStop(1,"#20bc8400");c.fillStyle=glow;c.fillRect(0,0,w,h);
  // Marcas tenues de la mesa, fuera de la zona de lectura.
  for(let i=0;i<8;i++){
    c.beginPath();c.ellipse(w*.84,-h*.18,w*(.38+i*.033),h*(.33+i*.023),-.24,0,2*Math.PI);
    c.strokeStyle="#97ffcf0d";c.lineWidth=2;c.stroke();
  }
  const left=wide?58:56,aside=wide?782:w-left,block=aside-left;
  const top=mesa?(tall?140:wide?74:42):(tall?157:wide?81:53);
  glyph(club,left+21,top-22,.43,mint);
  text("aiSuited",left+54,top,39,white,"left",198,700,"Space Grotesk");
  const table=s.players.length+" "+tr("Jugadores")+(s.max?"   ·   "+s.max+"-max":"");
  const tag=[s.format==="tournament"?tr("Torneo"):s.format==="cash"?"Cash":null,s.game,table].filter(Boolean).join("   ·   ").toUpperCase();
  text(tag,aside,top,tall?32:26,mint,"right",block-254,600);
  const heading=s.complete?tr("Mano completa"):tr("¿Qué harías tú?");
  if(mesa) {
    text(heading,left,tall?227:wide?165:103,tall?91:wide?77:63,white,"left",block,700,"Plus Jakarta Sans");
    text(spotStakes(s),left,tall?312:wide?240:163,tall?35:wide?30:29,lime,"left",block,600);
    const tableTop=tall?360:wide?285:193;
    drawSpotTable(c,s,{left,top:tableTop,width:block,height:tall?538:wide?534:362},{box,cards,text});
  } else {
    text(heading,left,tall?268:wide?204:133,tall?111:wide?89:79,white,"left",block,700,"Plus Jakarta Sans");
    const stakesY=tall?371:wide?296:203;
    text(spotStakes(s),left,stakesY,tall?37:wide?31:30,mint,"left",block,600);
    const pre=!s.board.length;
    const community=pre?s.cards:s.board;
    const slots=pre?community.length:5;
    const cardGap=tall?17:13;
    const size=Math.min(tall?161:wide?133:123,(block-(slots-1)*cardGap)/slots);
    const boardY=tall?434:wide?371:244;
    cards(community,left+block/2,boardY,size,cardGap,slots);

    const mid=tall?785:wide?683:489;
    const tray=tall?181:wide?165:122;
    box(left-7,mid-tray/2,block+14,tray,tall?28:21,"#031919bf");
    const cardWidth=pre?0:block*(s.cards.length>=4 ? .39 : .29);
    if(!pre) {
      const size=Math.min(tall?102:wide?78:73,(cardWidth-7*(s.cards.length-1))/s.cards.length);
      cards(s.cards,left+cardWidth*.5,mid-size*.675,size,7);
    }
    const col=(block-cardWidth)/3;
    function stat(i,label,value,bright=false) {
      const cx=left+cardWidth+(i+.5)*col;
      if(i>0) box(cx-col/2,mid-tray*.28,2,tray*.56,1,"#ffffff29");
      text(label.toUpperCase(),cx,mid-tray*.18,tall?28:wide?23:22,bright?lime:muted,"center",col-16,600);
      text(value,cx,mid+tray*.13,tall?49:wide?39:38,bright?lime:white,"center",col-16);
    }
    const figure=n=>spotAmount(s,n,spotUnit(s)==="bb");
    stat(0,tr("Tú")+" · "+s.position,figure(s.stack));
    stat(1,tr("Bote"),figure(s.pot));
    if(s.complete) {
      const delta=s.stack-s.players.find(p=>p.position===s.position).stack;
      stat(2,tr("Tu balance"),(delta>0?"+":"")+figure(delta),true);
    } else stat(2,tr("Para pagar"),figure(s.call),true);
  }

  const x=wide?846:left;
  const actionWidth=w-x-left;
  const itemX=x+(wide?140:188);
  const titleY=wide?81:tall?947:593;
  const start=wide?118:tall?993:619;
  const {pages,size:fontSize,capacity,rowHeight,sectionGap}=layout;
  const groups=pages[page];
  const unit=spotUnit(s);
  const pageCounter=pages.length>1?"    "+(page+1)+" / "+pages.length:"";
  text(tr("Acción").toUpperCase()+"   ·   "+unit,x,titleY,tall?30:24,mint,"left",actionWidth*.48,650);
  const right=!mesa && s.other && !s.complete?s.other.position+"   ·   "+spotAmount(s,s.other.stack):tr(streets[s.street].label).toUpperCase();
  text(right+pageCounter,w-left,titleY,tall?30:24,muted,"right",actionWidth*.5,600);
  const rows=groups.reduce((n,g)=>n+g.rows.length,0);
  const extra=Math.max(0,Math.min(tall?36:wide?36:18,(capacity-rows*rowHeight-groups.length*sectionGap)/groups.length));
  let y=start;
  for(const group of groups) {
    const pad=(sectionGap+extra)/2;
    const height=group.rows.length*rowHeight+pad*2;
    if(group.current) box(x-12,y+2,actionWidth+24,height-4,16,mesa?"#ffcf7219":"#94ffce1a");
    else box(x,y,actionWidth,1.5,0,"#ccfff328");
    const header=y+height/2;
    const labelSize=tall?33:wide?27:26;
    text(group.label,x+5,header-(group.sub?labelSize*.46:0),labelSize,group.current?mint:white,"left",itemX-x-18);
    if(group.sub) text(group.sub,x+5,header+labelSize*.58,labelSize*.77,muted,"left",itemX-x-17,500);
    for(const [i,row] of group.rows.entries()) {
      const cy=y+pad+(i+.5)*rowHeight;
      let cursor=itemX;
      for(const [j,item] of row.entries()) {
        if(j) {
          c.beginPath();
          c.moveTo(cursor+fontSize*.24,cy-5);c.lineTo(cursor+fontSize*.4,cy);c.lineTo(cursor+fontSize*.24,cy+5);
          c.strokeStyle="#87b9ac";c.lineWidth=2.5;c.stroke();
          cursor+=fontSize;
        }
        const area=Math.min(item.width,w-left-cursor);
        const seatColor=item.question?lime:item.player===s.position?mint:muted;
        c.font="650 "+fontSize+"px 'Geist', sans-serif";
        const prefix=item.player?item.player+"  ":"";
        const labelWidth=c.measureText(prefix).width*Math.min(1,area/item.width);
        if(prefix) text(prefix,cursor,cy,fontSize,seatColor,"left",labelWidth,650);
        text(item.text,cursor+labelWidth,cy,fontSize,item.question?lime:white,"left",area-labelWidth,600);
        cursor+=item.width;
      }
    }
    y+=height;
  }
}

// El archivo debe estar listo antes del clic. El selector nativo requiere el gesto del usuario.
function spotFiles(value) { return Array.isArray(value)?value:[value]; }
function shareableSpot(nav,value) {
  const files=spotFiles(value);
  try { return files.length>0 && typeof nav.share==="function" && nav.canShare?.({files})===true; }
  catch { return false; }
}
function shareSpot(nav,value) { return nav.share({files:spotFiles(value)}); }
async function spotSeries(files) {
  const parts=[];
  for(const file of files) {
    const header=new Uint8Array(4);
    new DataView(header.buffer).setUint32(0,file.size,true);
    parts.push(header,file);
  }
  return new Uint8Array(await new Blob(parts).arrayBuffer());
}
function spotPixels(canvas) {
  return new Uint8Array(canvas.getContext("2d").getImageData(0,0,canvas.width,canvas.height).data.buffer);
}
// Avisos de Rust que se muestran tal cual (setStatus los traduce). El resto de fallos usa un aviso propio.
const spotReasons=["Ya hay un PNG con ese nombre y no se reemplazó. Elige otro nombre o escríbelo con .png para reemplazarlo.",
  "Otro programa está usando el portapapeles. Vuelve a intentarlo en un momento.",
  "En macOS, aiSuited no puede copiar la imagen al portapapeles. Usa Guardar PNG y adjunta el archivo."];
function spotError(action,error,count) {
  if(action==="reveal") return "No se pudo mostrar el archivo guardado.";
  if(error?.name==="AbortError") return "";
  if(spotReasons.includes(error)) return error;
  if(action==="save") return count===1?"No se pudo guardar la imagen. Elige una carpeta con permiso de escritura.":
    "No se pudieron guardar las imágenes.";
  if(action==="copy") return "No se pudo copiar la imagen. Prueba con Guardar PNG.";
  return "No se pudo compartir. Prueba con Guardar PNG.";
}
async function copySpot(canvas,file) {
  if(typeof ClipboardItem!=="undefined" && navigator.clipboard?.write) {
    try { await navigator.clipboard.write([new ClipboardItem({"image/png":file})]); return; }
    catch { /* WebKitGTK puede denegar el portapapeles web. */ }
  }
  await invoke("copy_spot_png",spotPixels(canvas));
}

function openSpot() {
  const hand=state.hand, choices=spotChoices(hand);
  if(!choices.length || state.handLoading) return;
  const body=showStudyDialog("Compartir mano");
  const panel=element("div",null,"spot-panel"),preview=element("div",null,"spot-preview");
  const canvas=element("canvas");
  canvas.setAttribute("role","img");
  const tools=element("div",null,"spot-tools");
  const decision=element("select"),format=element("select"),units=element("select");
  decision.id="spot-decision";format.id="spot-format";units.id="spot-unit";
  const designKey="aiSuited.spotDesign";
  let design=stored(designKey)==="table"?"table":"classic";
  const designs=element("div",null,"segmento spot-designs");
  designs.setAttribute("role","group");
  designs.setAttribute("aria-label",tr("Diseño"));
  const designOptions=["classic","table"].map((key,i)=>{
    const button=control(i?"Mesa":"Clásico",()=>{
      if(busy || design===key) return;
      design=key;
      store(designKey,key);
      render();
    });
    button.id="spot-"+key;
    designs.append(button);
    return button;
  });
  const counts={};
  for(const i of choices) {
    const street=hand.steps[i].street;
    counts[street]=(counts[street]||0)+1;
    decision.append(option(i,tr(streets[street].label)+" · "+tr("Decisión {0}",counts[street])));
  }
  decision.append(option("full",tr("Mano completa con resultado")));
  decision.value=(state.step>0 && choices.find(i=>i>=state.step)) || choices.at(-1);
  spotFormats.forEach((f,i)=>format.append(option(i,f.name+"  ·  "+f.ratio)));
  if(hand.bb>0 && !hand.bbAssumed) units.append(option("bb",tr("Ciegas")+" (bb)"));
  units.append(option("native",tr("Importes originales")));
  const summary=element("p",null,"subtle"),note=element("p",null,"subtle"),privacy=element("p",null,"subtle");
  let version=0,files=[],page=0,busy=false,s,f,layout;
  const share=control("Compartir…",()=>send("share"),"primario");
  const save=control("Guardar PNG",()=>send("save"),"tonal");
  const copy=control("Copiar imagen",()=>send("copy"),"tonal");
  const reveal=control("Mostrar en carpeta",()=>send("reveal"),"tonal");
  reveal.id="spot-reveal";
  share.id="spot-share";save.id="spot-save";copy.id="spot-copy";
  const pager=element("div",null,"spot-pager"),counter=element("output");
  const prev=control("Anterior",()=>show(page-1)),next=control("Siguiente",()=>show(page+1));
  pager.append(prev,counter,next);
  const status=msg=>{if(panel.isConnected) setStatus("study-dialog-status",msg);};
  function sync() {
    const multi=files.length>1;
    share.hidden=!shareableSpot(navigator,files);
    const single=share.hidden && multi && shareableSpot(navigator,files[page]);
    if(single) share.hidden=false;
    share.textContent=tr(single?"Compartir esta imagen":multi?"Compartir todas":"Compartir…");
    save.className=share.hidden?"primario":"tonal";
    save.textContent=tr(multi?"Guardar todos los PNG":"Guardar PNG");
    copy.textContent=tr(multi?"Copiar esta imagen":"Copiar imagen");
    for(const button of [share,save,copy,reveal]) button.disabled=busy || !files.length;
    decision.disabled=format.disabled=units.disabled=busy;
    for(const button of designOptions) {
      button.setAttribute("aria-pressed",String(button.id==="spot-"+design));
      button.disabled=busy;
    }
    pager.hidden=!multi;
    prev.disabled=busy || page===0;
    next.disabled=busy || page>=files.length-1;
    counter.textContent=(page+1)+" / "+files.length;
    note.textContent=tr(multi?"La acción continúa en las siguientes imágenes. Al guardar, elige dónde crear la carpeta de la mano.":
      share.hidden?"Guarda el archivo para adjuntarlo o copia la imagen y pégala en tu chat.":"Elige la app de destino en el menú de tu dispositivo.");
  }
  function show(i) {
    if(busy || !files[i]) return;
    page=i;
    drawSpot(canvas,s,f,layout,page);
    const lines=layout.pages[page].map(g=>g.label+" "+(g.sub||"")+" "+g.rows.flat().map(m=>m.player+" "+m.text).join(", "));
    canvas.setAttribute("aria-label",[tr(s.complete?"Mano completa":"¿Qué harías tú?"),s.game,s.position,s.cards.join(" "),s.board.join(" "),
      spotStakes(s),tr("Bote"),spotAmount(s,s.pot),...(s.complete?[]:[tr("Para pagar"),spotAmount(s,s.call)]),...lines].join(" · "));
    if(s.design==="table") {
      const seats=spotSeats(s).map(p=>p.position+" "+(p.folded?"Fold":spotAmount(s,p.now))+
        (p.bet>0?" "+tr("En mesa")+" "+spotAmount(s,p.bet):""));
      canvas.setAttribute("aria-label",canvas.getAttribute("aria-label")+" · "+tr("Mesa")+" · "+seats.join(", "));
    }
    canvas.hidden=false;
    status("");sync();
  }
  async function render() {
    const request=++version;
    files=[];page=0;reveal.hidden=true;sync();status("");canvas.hidden=true;summary.textContent="";
    s=spotAt(hand,decision.value==="full"?"full":Number(decision.value));
    if(!s) {status("No se pudo reconstruir esta decisión.");return;}
    privacy.textContent=tr(s.complete?"Incluye tus cartas, todas las acciones y el resultado. Los nombres permanecen ocultos.":
      "Se muestran tus cartas hasta el momento de decidir. Se ocultan los nombres, tu respuesta y el resultado.");
    s.unit=units.value;
    s.design=design;
    f=spotFormats[Number(format.value)];
    const current=()=>request===version && panel.isConnected && byId("study-dialog").open;
    try {
      await Promise.all(["Geist","Space Grotesk","Plus Jakarta Sans"].map(family=>document.fonts.load('700 44px "'+family+'"')));
      if(!current()) return;
      layout=layoutSpot(canvas,s,f);
      const ready=[];
      const total=layout.pages.length;
      for(let i=0;i<total;i++) {
        drawSpot(canvas,s,f,layout,i);
        const blob=await new Promise(resolve=>canvas.toBlob(resolve,"image/png"));
        if(!current()) return;
        if(!blob) throw new Error();
        const suffix=total>1?"-"+String(i+1).padStart(3,"0"):"";
        ready.push(new File([blob],(design==="table"?"aiSuited-mesa-":"aiSuited-")+(s.complete?"full":s.street)+"-"+f.width+"x"+f.height+suffix+".png",{type:"image/png"}));
      }
      files=ready;
      summary.textContent=(total>1?total+" × ":"")+"PNG  ·  "+f.width+" × "+f.height+" px";
      show(0);
    } catch { if(current()) status("No se pudo generar la imagen."); }
  }
  async function send(action) {
    if(!files.length || busy) return;
    busy=true;sync();status("");
    try {
      if(action==="share") await shareSpot(navigator,shareableSpot(navigator,files)?files:files[page]);
      if(action==="save") {
        const saved=files.length===1?await invoke("save_spot_png",spotPixels(canvas)):
          await invoke("save_spot_series",await spotSeries(files));
        if(saved) {reveal.hidden=false;status(files.length===1?"Imagen guardada.":"Imágenes guardadas.");}
      }
      if(action==="reveal") await invoke("reveal_spot_png");
      if(action==="copy") { await copySpot(canvas,files[page]);status("Imagen copiada."); }
    } catch(e) {
      const message=spotError(action,e,files.length);
      if(message) status(message);
    } finally {busy=false;sync();}
  }
  decision.onchange=format.onchange=units.onchange=render;
  preview.append(canvas,pager);
  tools.append(designs,formField("Contenido",decision),formField("Tamaño",format),formField("Unidad",units),summary,
    privacy,share,save,copy,reveal,note);
  panel.append(preview,tools);body.append(panel);
  render();
}
byId("btn-share-hand").addEventListener("click",openSpot);
