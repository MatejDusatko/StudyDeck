const $=id=>document.getElementById(id);
let cards=[],current=null,shown=false,editing=null,busy=false;
function el(tag,cls,text){const n=document.createElement(tag);if(cls)n.className=cls;if(text!==undefined)n.textContent=text;return n;}
async function api(path,options={}){const r=await fetch('/api/cards'+path,{...options,headers:{'Content-Type':'application/json'}});
 const j=await r.json();if(!r.ok)throw Error(j.error||'Request failed.');return j;}
function render(){
 const selected=$('deck').value,decks=[...new Set(cards.filter(c=>!c.archived).map(c=>c.deck))].sort();
 $('deck').replaceChildren(new Option('All decks',''),...decks.map(d=>new Option(d,d)));
 if(decks.includes(selected))$('deck').value=selected;
 const visible=cards.filter(c=>!c.archived&&(!$('deck').value||c.deck===$('deck').value));
 const due=visible.filter(c=>c.due<=Date.now()/1000);
 $('due').textContent=due.length;$('total').textContent=visible.length;
 $('reviews').textContent=visible.reduce((n,c)=>n+c.reviews,0);
 current=due.find(c=>c.id===current?.id)||due[0]||null;
 $('side').textContent=shown&&current?'ANSWER':'QUESTION';
 $('face').textContent=current?(shown?current.back:current.front):'No cards due';
 $('flip').hidden=!current||shown;$('grades').hidden=!current||!shown;
 const library=cards.filter(c=>(!c.archived||$('show-archived').checked)&&(!$('deck').value||c.deck===$('deck').value));
 $('library').replaceChildren(...library.map(c=>{
   const row=el('div','card-row'),info=el('div',''),edit=el('button','secondary','Edit');
   info.append(el('strong','',c.front),el('small','',c.deck+' · '+(c.archived?'Archived':c.due<=Date.now()/1000?'Due now':new Date(c.due*1000).toLocaleDateString())));
   edit.onclick=()=>open(c);row.append(info,edit);return row;
 }));
 if(!library.length)$('library').append(el('p','','No cards in this deck.'));
}
async function load(){cards=await api('');render();}
function open(c=null){editing=c;$('editor-title').textContent=c?'Edit card':'New card';
 $('deck-name').value=c?.deck||$('deck').value||'';$('front').value=c?.front||'';$('back').value=c?.back||'';
 $('archive').hidden=!c;$('archive').textContent=c?.archived?'Restore':'Archive';$('form-error').textContent='';$('editor').showModal();}
async function save(archive=false){
 const body={deck:$('deck-name').value,front:$('front').value,back:$('back').value,archived:archive||editing?.archived||false};
 if(archive&&editing?.archived)body.archived=false;
 try{await api(editing?'/'+editing.id:'',{method:editing?'PUT':'POST',body:JSON.stringify(body)});
 $('editor').close();shown=false;await load();}catch(e){$('form-error').textContent=e.message;}
}
$('new').onclick=()=>open();$('cancel').onclick=()=>$('editor').close();$('archive').onclick=()=>save(true);
$('show-archived').onchange=render;
$('form').onsubmit=e=>{e.preventDefault();save();};$('deck').onchange=()=>{shown=false;current=null;render();};
$('flip').onclick=()=>{shown=true;render();};
document.querySelectorAll('[data-grade]').forEach(b=>b.onclick=async()=>{
 if(!current||busy)return;busy=true;
 try{await api('/'+current.id+'/review',{method:'POST',body:JSON.stringify({grade:b.dataset.grade})});
 shown=false;current=null;await load();$('error').textContent='';}catch(e){$('error').textContent=e.message;}finally{busy=false;}
});
load().catch(e=>{$('error').textContent=e.message;});
setInterval(()=>{if(!shown)render();},30000);
