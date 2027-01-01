import {apps} from './apps/registry.js';
import {desktop} from './core/desktop.js';
import {LAUNCHER,builds,detect,fitsHere,releases,releasesPage} from './core/releases.js';
const $=id=>document.getElementById(id), native=window.__TAURI__, slots={}, theme=window.appearance;
function el(tag,cls='',text=''){const node=document.createElement(tag);node.className=cls;node.textContent=text;return node}
function icon(name){const svg=document.createElementNS('http://www.w3.org/2000/svg','svg'),use=document.createElementNS(svg.namespaceURI,'use');use.setAttribute('href','#'+name);svg.setAttribute('aria-hidden','true');svg.append(use);return svg}
function https(value){try{const u=new URL(value);return u.protocol==='https:'&&!u.username&&!u.password}catch{return false}}
const ids=new Set(),letters=new Set();
const list=apps.filter(a=>{
 if(!a||a.enabled!==true||!['live','source','planned'].includes(a.status)||!['name','role','language','id','letter','mark'].every(k=>typeof a[k]==='string'&&a[k].trim())||!/^[A-Z]$/.test(a.letter)||ids.has(a.id)||letters.has(a.letter)||!/^brand\/[\w-]+\.svg$/.test(a.mark))return false;
 if(a.status==='live'&&(!https(a.webUrl)||(a.desktop!=null&&!https(a.desktop.url))))return false;
 if(a.status!=='planned'&&!https(a.sourceUrl))return false;
 ids.add(a.id);letters.add(a.letter);return true;
});
const commands=[],launchers=[];let last=null;
function remember(id){for(const c of $('apps').children)c.classList.toggle('last',c.dataset.id===id);try{localStorage.setItem('quion.last',id)}catch{}}
function link(label,url,primary,app){const a=el('a',primary?'primary':'source',label);a.href=url;a.target='_blank';a.rel='noopener noreferrer';a.setAttribute('aria-label',label+' — '+app.name);if(primary)a.append(icon('arrow'));else a.prepend(icon('code'));return a}
function report(text){$('error').textContent=text?'Error: '+text:'';$('error').hidden=!text}
let manager=null;
function slot(app,card,primary,actions){
 const chip=el('span','state'),side=el('button','source side'),action={primary:'web',side:null},glyphs={install:'down',web:'arrow',check:'again'};
 const update={id:app.id,mark:app.mark,label:'',keywords:'install update desktop '+app.role+' '+app.language,hidden:true,run:()=>manager.act(app.id,'install')};
 card.firstChild.append(chip);commands.push(update,{id:app.id,mark:app.mark,label:'Open on the web · '+app.name,keywords:app.role+' '+app.language,run:()=>manager.act(app.id,'web')});
 primary.addEventListener('click',e=>{if(action.primary!=='open')return;e.preventDefault();e.stopPropagation();manager.act(app.id,'open')});
 side.onclick=()=>{if(action.side)manager.act(app.id,action.side)};
 return {name:app.name,web:app.webUrl,show(state){
  action.primary=state.primary.action;action.side=state.side?.action;
  primary.firstChild.data=state.primary.label;primary.setAttribute('aria-label',state.primary.label+' — '+app.name);
  chip.textContent=state.chip;
  update.hidden=action.side!=='install';update.label=(state.side?.label||'')+' '+app.name;
  if(!state.side){side.remove();return}
  side.textContent=state.side.label;side.setAttribute('aria-label',state.side.label+' — '+app.name);side.setAttribute('aria-disabled',String(!action.side));
  if(action.side)side.prepend(icon(glyphs[action.side]));
  if(!side.isConnected)primary.after(side);
 }};
}
if(native){document.addEventListener('click',async e=>{
 const anchor=e.target.closest('a[href]');if(!anchor)return;e.preventDefault();$('error').hidden=true;
 try{await native.core.invoke('plugin:opener|open_url',{url:anchor.href})}catch{$('error').textContent='Error: Could not open '+anchor.href;$('error').hidden=false}
})}
list.forEach((a,i)=>{
 const card=el('article'),top=el('div','top'),mark=el('img','mark'),keys=el('div','keys'),actions=el('div','actions'),stage=el('div','stage');card.dataset.id=a.id;stage.append(icon('art-'+a.id),el('span','badge','Last opened'));mark.alt='';mark.src=a.mark;if(/^#[0-9a-f]{6}$/i.test(a.accent))card.style.setProperty('--accent',a.accent);
 const live=a.status==='live',planned=a.status==='planned';let primary;
 if(!planned){keys.append(el('kbd','',a.letter));if(i<9)keys.append('/',el('kbd','',i+1));
 primary=link(live?'Launch':'View source',live?(native?a.desktop?.url??a.webUrl:a.webUrl):a.sourceUrl,true,a);actions.append(primary);
 commands.push({id:a.id,mark:a.mark,label:(live?'Launch ':'View source · ')+a.name,keywords:a.role+' '+a.language,key:a.letter,run:()=>primary.click()});
 if(live){const source=link('Source',a.sourceUrl,false,a);actions.append(source);commands.push({id:a.id,mark:a.mark,label:'View source · '+a.name,keywords:a.role+' '+a.language,run:()=>source.click()})}
 }else actions.append(el('span','pending','Planned'));
 if(primary){card.classList.add('go');primary.addEventListener('click',()=>remember(a.id));card.addEventListener('click',e=>{if(!e.target.closest('a,button')&&!String(getSelection()))primary.click()})}
 launchers.push(primary);top.append(mark,keys);card.append(stage,top,el('h3','',a.name),el('p','',a.role),actions);$('apps').append(card);
 if(native&&live&&a.repo)slots[a.id]=slot(a,card,primary,actions);
});
$('status').textContent=list.filter(a=>a.status==='live').length+' live';
try{last=localStorage.getItem('quion.last');const card=Array.from($('apps').children).find(c=>c.dataset.id===last);if(card)card.classList.add('last')}catch{}
const recent=commands.findIndex(c=>c.id===last&&c.label.startsWith('Launch '));
if(recent>0)commands.unshift(commands.splice(recent,1)[0]);
$('legal').textContent=(list.length?list.map(a=>'for '+a.language).join(' / ')+' — ':'')+'Quoin is not affiliated with Microsoft.';
if(!list.length)$('apps').textContent='No applications configured.';
const menu=$('choices'),trigger=$('theme');
function toggleMenu(show){menu.hidden=!show;trigger.setAttribute('aria-expanded',String(show));if(show)menu.querySelector('[aria-pressed=true]').focus()}
function update(){ $('modeName').textContent=theme.modes[theme.current];$('modeIcon').setAttribute('href','#'+theme.current);for(const b of menu.children)b.setAttribute('aria-pressed',String(b.value===theme.current)) }
for(const [mode,title] of Object.entries(theme.modes)){
 const b=el('button','',title);b.value=mode;b.prepend(icon(mode));const run=()=>{theme.set(mode);update()};b.onclick=()=>{run();toggleMenu(false);trigger.focus()};menu.append(b);commands.push({label:'Theme · '+title,run});
}
update();trigger.onclick=()=>toggleMenu(menu.hidden);
for(const type of ['pointerdown','focusin'])document.addEventListener(type,e=>{if(!e.target.closest('.themes'))toggleMenu(false)});
const dialog=$('palette'),picker=$('picker'),filter=$('filter'),results=$('results');let selected=0;
commands.push({label:'Open a workbook in Quoin web',keywords:'excel xlsx xlsm file upload power query vba',run:()=>$('quoin').click()});
commands.push({label:'Launcher source',run:()=>$('repo').click()});
function highlight(index){const rows=results.children;if(!rows.length)return;selected=(index+rows.length)%rows.length;Array.from(rows).forEach((r,i)=>r.classList.toggle('active',i===selected));rows[selected].scrollIntoView({block:'nearest'})}
function search(){results.replaceChildren();for(const c of commands){if(c.hidden||!(c.label+' '+(c.keywords||'')).toLowerCase().includes(filter.value.trim().toLowerCase()))continue;const b=el('button','',c.label);if(c.mark){const im=el('img','hit');im.src=c.mark;im.alt='';b.prepend(im)}if(c.key)b.append(el('kbd','',c.key));b.onclick=()=>{dialog.close();c.run()};results.append(b)}if(!results.children.length)results.textContent='No matching commands';highlight(0)}
function open(){toggleMenu(false);filter.value='';dialog.showModal();search();filter.focus()}
if(/Mac|iPhone|iPad/.test(navigator.platform))$('mod').textContent='⌘ K';
$('commands').onclick=open;$('close').onclick=()=>dialog.close();filter.oninput=search;dialog.onclick=e=>{if(e.target===dialog)dialog.close()};
results.addEventListener('pointermove',e=>{const row=e.target.closest('button'),i=row?Array.from(results.children).indexOf(row):-1;if(i>=0&&i!==selected){selected=i;Array.from(results.children).forEach((r,n)=>r.classList.toggle('active',n===i))}});
document.addEventListener('keydown',e=>{
 const key=e.key.toLowerCase(),dir=key==='arrowdown'?1:key==='arrowup'?-1:0;
 if(e.isComposing||e.altKey||e.repeat&&!dir)return;
 if(picker.open){if(dir){e.preventDefault();const rows=Array.from($('builds').children);rows[(rows.indexOf(e.target)+dir+rows.length)%rows.length].focus()}return}
 if((e.ctrlKey||e.metaKey)&&key==='k'){e.preventDefault();dialog.open?dialog.close():open();return}
 if(e.metaKey||e.ctrlKey)return;
 if(dialog.open){if(dir){e.preventDefault();filter.focus();highlight(selected+dir)}else if(key==='enter'&&e.target===filter){e.preventDefault();results.children[selected]?.click()}return}
 if(!menu.hidden){if(key==='escape'){toggleMenu(false);trigger.focus()}else if(dir){e.preventDefault();const rows=Array.from(menu.children);rows[(rows.indexOf(e.target)+dir+rows.length)%rows.length].focus()}return}
 if(key==='/'){e.preventDefault();open();return}
 const step=dir||(key==='arrowright'?1:key==='arrowleft'?-1:0);
 if(step){const rows=launchers.filter(Boolean);if(!rows.length)return;e.preventDefault();let i=rows.indexOf(e.target);if(i<0)i=step>0?-1:0;rows[(i+step+rows.length)%rows.length].focus();return}
 const i=/^[1-9]$/.test(key)?Number(key)-1:list.findIndex(a=>a.letter===key.toUpperCase());if(launchers[i]){e.preventDefault();launchers[i].click()}
});
const get=$('get');
function choose(title,found,target){
 const rows=found.map(build=>{
  const a=el('a','',build.label),here=fitsHere(build,target);a.href=build.url;a.rel='noopener noreferrer';
  if(here){a.dataset.here='';a.append(el('kbd','','This computer'))}
  a.append(el('small','',build.version+' · '+Math.max(1,Math.round(build.size/1048576))+' MB'));a.onclick=()=>picker.close();return a;
 });
 $('pickerTitle').textContent=title;$('builds').replaceChildren(...rows);toggleMenu(false);picker.showModal();
 ($('builds').querySelector('[data-here]')||rows[0]).focus();
}
$('done').onclick=()=>picker.close();picker.onclick=e=>{if(e.target===picker)picker.close()};
async function downloads(){
 const target=await detect();if(!target)return;
 const offer=async(repo,a,title)=>{
  let found;try{found=builds(await releases(repo),repo)}catch{}
  if(found&&!found.length)return false;
  a.href=releasesPage(repo);a.target='_blank';a.rel='noopener noreferrer';a.replaceChildren(icon('down'),found?title:'Releases');
  if(found){a.setAttribute('aria-haspopup','dialog');a.onclick=e=>{e.preventDefault();choose(a.dataset.heading,found,target)}}
  return true;
 };
 get.dataset.heading='Quoin Launcher';
 offer(LAUNCHER,get,'Get desktop app').then(shown=>{
  if(!shown)return;
  get.hidden=false;commands.push({label:'Get the desktop launcher',keywords:'download install windows macos mac linux',run:()=>get.click()});
 });
 for(const app of list){
  if(app.status!=='live'||!app.repo)continue;
  const a=el('a','source side'),card=Array.from($('apps').children).find(c=>c.dataset.id===app.id);a.dataset.heading=app.name;
  offer(app.repo,a,'Download').then(shown=>{
   if(!shown)return;
   a.setAttribute('aria-label',a.textContent+' — '+app.name);card.querySelector('.primary').after(a);
   commands.push({id:app.id,mark:app.mark,label:a.textContent+' · '+app.name,keywords:'install desktop windows macos mac linux '+app.role+' '+app.language,run:()=>a.click()});
  });
 }
}
if(native){
 let action=null;
 get.href=releasesPage(LAUNCHER);get.setAttribute('role','button');get.hidden=false;
 get.onclick=e=>{e.preventDefault();e.stopPropagation();if(action)manager.act('launcher',action)};
 commands.push({label:'Check for updates',keywords:'install upgrade version',run:()=>manager.act('launcher','check')});
 manager=desktop({core:native.core,slots,report,status:text=>{$('status').textContent=text},control(state){action=state.action;get.textContent=state.label;get.setAttribute('aria-disabled',String(!action))}});
}else downloads();
