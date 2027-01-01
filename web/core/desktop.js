import {cardState,launcherState,summary} from './state.js';
import {LAUNCHER,releasesPage} from './releases.js';
export function desktop({core,slots,report,status,control}){
 const info={launcher:{}},ids=Object.keys(slots);
 for(const id of ids)info[id]={};
 let checking=false;
 const name=id=>slots[id]?.name||'Launcher';
 function draw(id){if(id==='launcher')control(launcherState({...info.launcher,checking}));else slots[id].show(cardState(info[id]))}
 function merge(rows){for(const row of rows){const app=info[row.id];if(app&&!app.busy)Object.assign(app,row)}for(const id in info)draw(id)}
 async function web(url){try{await core.invoke('plugin:opener|open_url',{url})}catch{report('Could not open '+url)}}
 async function local(){try{merge(await core.invoke('installed_apps'))}catch(error){report('Could not read installed apps: '+error)}}
 async function open(id){
  const app=info[id];if(app.busy||app.opening)return;
  app.opening=true;report('');
  try{await core.invoke('open_app',{id})}catch(error){report(name(id)+': '+error);await local()}
  app.opening=false;
 }
 async function install(id){
  const app=info[id];if(app.busy)return;
  app.busy=true;app.progress=null;report('');draw(id);
  const on=new core.Channel();on.onmessage=message=>{app.progress=message.percent;draw(id)};
  try{const version=await core.invoke('install_app',{id,on});Object.assign(app,{installed:version,latest:version,update:false})}
  catch(error){report(name(id)+': '+error)}
  app.busy=false;draw(id);
  if(id!=='launcher')status(summary(ids.map(i=>info[i])));
 }
 async function check(manual){
  if(checking)return;
  checking=true;draw('launcher');status('Checking…');if(manual)report('');
  try{merge((await core.invoke('check_apps',{force:Boolean(manual)})).map(row=>({...row,checked:true})))}
  catch(error){merge(Object.keys(info).map(id=>({id,error:String(error)})))}
  checking=false;draw('launcher');
  const failed=Object.values(info).find(a=>a.error);
  status(summary(ids.map(id=>info[id])));
  if(manual&&failed)report(failed.error);
 }
 async function refresh(){
  const seen=()=>ids.map(id=>info[id].installed).join();
  const before=seen();await local();
  if(before!==seen())await check(false);
 }
 function act(id,action){
  if(action==='open')open(id);
  else if(action==='web')web(slots[id].web);
  else if(action==='install')install(id);
  else if(action==='check')check(true);
  else if(action==='page')web(releasesPage(LAUNCHER)+'/latest');
 }
 const ready=local().then(()=>check(false));
 setInterval(()=>check(false),6*60*60*1000);
 ready.then(()=>window.addEventListener('focus',refresh));
 return {act,ready};
}
