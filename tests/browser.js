import {run,tests} from './core.js';
import {Runtime as Before} from './fixtures/runtime-before.js';
import {Runtime as After} from '../fixes/kit-runtime/index.js';
const url=new URL('./fixtures/slow-worker.js',import.meta.url);
const attempt=(Runtime,work,budget)=>new Runtime(url).request('p',1,{work},{budget}).catch(e=>e.message);
const check=(got,want)=>{if(got!==want)throw Error('got '+got+', wanted '+want)};
const pause=ms=>new Promise(r=>setTimeout(r,ms));
async function until(test,label){for(let i=0;i<100;i++){if(test())return;await pause(50)}throw Error('Timed out waiting for '+label)}
function mock(){
 const calls=[],later=ms=>new Promise(r=>setTimeout(r,ms));let fail=false;
 const have=window.have={m:'0.1.2',d:null,v:null},latest={m:'0.1.3',d:null,v:'0.2.0',launcher:'9.0.0'};
 const replies={
  installed_apps:()=>['m','d','v'].map(id=>({id,installed:have[id]})),
  check_apps:()=>['m','d','v','launcher'].map(id=>{const installed=id==='launcher'?'0.3.0':have[id];return {id,installed,latest:latest[id],error:null,update:!!installed&&installed!==latest[id]&&!!latest[id]}}),
  open_app:()=>null,
  'plugin:opener|open_url':()=>null,
  async install_app({id,on}){for(const percent of [10,60,100]){on.onmessage({percent});await later(60)}if(window.failInstall)throw 'Download did not match its checksum';have[id]=latest[id];return latest[id]}
 };
 window.calls=calls;
 window.__TAURI__={core:{Channel:class{},async invoke(name,args){calls.push([name,args?.id||args?.url||'']);await later(20);return replies[name](args)}}};
}
async function launcher(){
 const base=new URL('../web/',import.meta.url).href,html=await (await fetch(base+'index.html')).text();
 const frame=document.createElement('iframe');frame.style.cssText='width:1180px;height:640px;border:0';
 frame.srcdoc=html.replace('<head>','<head><base href="'+base+'"><script>('+mock+')()</'+'script>');
 document.body.append(frame);
 await until(()=>frame.contentDocument?.getElementById('status')?.textContent.includes('update'),'the update check');
 return frame;
}
function site(){
 localStorage.removeItem('quion.releases');
 const asset=(repo,name)=>({name,size:52428800,browser_download_url:'https://github.com/'+repo+'/releases/download/v1/'+name});
 window.fetch=async url=>{const repo=url.split('/repos/')[1].split('/releases')[0];return {ok:true,json:async()=>repo.endsWith('Quoin-V')?[]:[{tag_name:'v1.0.0',draft:false,assets:['Q_x64-setup.exe','Q_aarch64.dmg','Q_amd64.AppImage'].map(n=>asset(repo,n))}]}};
}
const all={...tests,
 async 'web offers every platform for each app'(){
  const base=new URL('../web/',import.meta.url).href,html=await (await fetch(base+'index.html')).text();
  const frame=document.createElement('iframe');frame.style.cssText='width:1180px;height:640px;border:0';
  frame.srcdoc=html.replace('<head>','<head><base href="'+base+'"><script>('+site+')()</'+'script>');
  document.body.append(frame);
  const doc=()=>frame.contentDocument,side=id=>doc().querySelector('[data-id='+id+'] .side');
  await until(()=>doc()?.querySelectorAll('.side').length===2&&!doc().getElementById('get').hidden,'the download buttons');
  check(side('v'),null);side('m').click();
  const rows=()=>Array.from(doc().querySelectorAll('#builds a'));
  check(doc().getElementById('picker').open,true);check(doc().getElementById('pickerTitle').textContent,'Quoin M');
  check(rows().map(a=>a.href.split('/').pop()).join(),'Q_x64-setup.exe,Q_aarch64.dmg,Q_amd64.AppImage');
  check(rows().filter(a=>'here' in a.dataset).length,1);check(rows()[0].querySelector('small').textContent,'1.0.0 · 50 MB');
  doc().getElementById('done').click();check(doc().getElementById('picker').open,false);
  frame.remove();localStorage.removeItem('quion.releases');
 },
 async 'bug: the old runtime counts engine loading as run time'(){check(await attempt(Before,0,{ms:300}),'Stopped after 300 ms')},
 async 'fix: the new runtime waits for the engine, then runs'(){check(await attempt(After,0,{ms:300}),'done')},
 async 'fix: the new runtime still stops a long run'(){check(await attempt(After,2000,{ms:300}),'Stopped after 300 ms')},
 async 'desktop window installs, updates, opens and reports errors'(){
  const frame=await launcher(),win=frame.contentWindow,doc=frame.contentDocument;
  const card=id=>doc.querySelector('[data-id='+id+']'),side=id=>card(id).querySelector('.side'),label=id=>side(id)?.textContent??null,open=id=>card(id).querySelector('.primary');
  const called=(name,arg)=>win.calls.some(c=>c[0]===name&&c[1]===arg);
  check(open('m').textContent,'Open');check(label('m'),'Update');check(card('m').querySelector('.state').textContent,'Update 0.1.3');
  check(open('d').textContent,'Launch');check(label('d'),null);check(card('d').querySelector('.state').textContent,'Web only');
  check(open('v').textContent,'Launch');check(label('v'),'Install');check(doc.getElementById('get').textContent,'Update launcher 9.0.0');
  open('m').click();await until(()=>called('open_app','m'),'open_app');check(called('plugin:opener|open_url','https://quion-m.vercel.app/'),false);
  open('d').click();await until(()=>called('plugin:opener|open_url','https://quion-d.vercel.app/'),'the D web link');
  win.failInstall=true;side('v').click();await until(()=>!doc.getElementById('error').hidden,'the install error');await until(()=>label('v')==='Install','Install to return');
  win.failInstall=false;side('v').click();await until(()=>/%/.test(label('v')),'progress');await until(()=>open('v').textContent==='Open','V to install');
  check(label('v'),'Web');check(doc.getElementById('error').hidden,true);
  side('m').click();await until(()=>label('m')==='Web','M to update');check(doc.getElementById('status').textContent,'Up to date');
  const checks=()=>win.calls.filter(c=>c[0]==='check_apps').length,seen=checks();
  win.have.v=null;win.dispatchEvent(new win.Event('focus'));
  await until(()=>open('v').textContent==='Launch','the removed app to show');await until(()=>checks()===seen+1,'a new check');
  await until(()=>label('v')==='Install','Install after removal');
  document.body.dataset.done='yes';
 }
};
await run(all,text=>{console.log(text);document.getElementById('log').textContent+=text+'\n'});
document.body.dataset.done='yes';
