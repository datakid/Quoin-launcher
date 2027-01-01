import {apps} from '../web/apps/registry.js';
import {builds,detect,fitsHere,pick,releases} from '../web/core/releases.js';
import {cardState,launcherState,summary} from '../web/core/state.js';
const equal=(got,want)=>{const a=JSON.stringify(got),b=JSON.stringify(want);if(a!==b)throw Error('got '+a+', wanted '+b)};
const repo='datakid/Quoin-M',asset=name=>({name,size:1,browser_download_url:'https://github.com/'+repo+'/releases/download/v1/'+name});
const list=[
 {tag_name:'v0.3.0',draft:true,assets:[asset('Q_0.3.0_x64-setup.exe')]},
 {tag_name:'v0.2.0',draft:false,assets:[]},
 {tag_name:'v0.1.3-alpha',draft:false,assets:['Q_0.1.3_aarch64.dmg','Q_0.1.3_x64-setup.exe','Q_0.1.3_amd64.AppImage','Q_0.1.3_amd64.deb'].map(asset)}
];
function store(){const data={};return {getItem:k=>data[k]??null,setItem:(k,v)=>{data[k]=v}}}
const reply=(body,ok=true,status=200)=>async()=>({ok,status,json:async()=>body});
export const tests={
 'picks the newest published build for each system'(){
  equal(pick(list,{os:'windows',arch:'x64'},repo).url.split('/').pop(),'Q_0.1.3_x64-setup.exe');
  equal(pick(list,{os:'macos',arch:'arm64'},repo).url.split('/').pop(),'Q_0.1.3_aarch64.dmg');
  equal(pick(list,{os:'linux',arch:'x64'},repo).version,'0.1.3-alpha');
 },
 'lists the latest build of each platform'(){
  const older={tag_name:'v0.1.0',draft:false,assets:[asset('Q_0.1.0_x64.dmg')]};
  equal(builds([...list,older],repo).map(b=>[b.label,b.version]),[['Windows','0.1.3-alpha'],['macOS · Apple silicon','0.1.3-alpha'],['macOS · Intel','0.1.0'],['Linux','0.1.3-alpha']]);
  const universal=builds([{tag_name:'v1',draft:false,assets:[asset('Q_1_universal.dmg')]}],repo);
  equal(universal.map(b=>b.label),['macOS']);equal(fitsHere(universal[0],{os:'macos',arch:'x64'}),true);equal(fitsHere(universal[0],{os:'linux',arch:'x64'}),false);
 },
 'offers nothing when no build fits'(){
  equal(pick(list,{os:'macos',arch:'x64'},repo),null);equal(pick([],{os:'windows',arch:'x64'},repo),null);equal(pick(list,null,repo),null);
 },
 'refuses files from another repository'(){equal(pick(list,{os:'windows',arch:'x64'},'datakid/Other'),null)},
 async 'detects desktops and skips phones'(){
  equal(await detect({userAgent:'Mozilla/5.0 (Windows NT 10.0; Win64; x64)'}),{os:'windows',arch:'x64'});
  equal(await detect({userAgent:'Mozilla/5.0 (X11; Linux x86_64)'}),{os:'linux',arch:'x64'});
  equal(await detect({userAgent:'Macintosh; Intel Mac OS X',maxTouchPoints:0,userAgentData:{getHighEntropyValues:async()=>({architecture:'x86'})}}),{os:'macos',arch:'x64'});
  equal(await detect({userAgent:'Macintosh; Intel Mac OS X',maxTouchPoints:5}),null);
  equal(await detect({userAgent:'Linux; Android 15'}),null);
 },
 async 'caches releases and falls back to the saved copy'(){
  const storage=store();let calls=0;const get=(...a)=>{calls++;return reply(list)(...a)};
  await releases(repo,{get,storage,now:1000});await releases(repo,{get,storage,now:2000});equal(calls,1);
  equal((await releases(repo,{get:reply({},false,403),storage,now:9e9})).length,3);
  let failed=false;try{await releases(repo,{get:reply({},false,403),storage:store()})}catch{failed=true}equal(failed,true);
 },
 'primary always opens and never installs'(){
  for(const installed of [null,'0.1.0'])for(const latest of [null,'0.2.0'])for(const error of [null,'x'])for(const busy of [false,true]){
   equal(cardState({installed,latest,error,busy,checked:true,update:!!(installed&&latest)}).primary.action,installed?'open':'web');
  }
 },
 'side action follows the install state'(){
  const side=s=>cardState({checked:true,...s}).side?.label??null;
  equal(side({latest:'0.2.0'}),'Install');equal(side({installed:'0.1.0',latest:'0.2.0',update:true}),'Update');
  equal(side({installed:'0.2.0',latest:'0.2.0'}),'Web');equal(side({}),null);equal(side({error:'x'}),'Retry');
  equal(side({busy:true}),'Starting…');equal(side({busy:true,progress:42}),'42%');equal(side({busy:true,progress:100}),'Installing…');
 },
 'launcher control and summary'(){
  equal(launcherState({}).action,'check');equal(launcherState({update:true,latest:'1.0.0'}).action,'install');equal(launcherState({update:true,manual:true,latest:'1.0.0'}).action,'page');
  equal(summary([{update:true},{}]),'1 update');equal(summary([{error:'x'}]),'Check failed');equal(summary([{}]),'Up to date');
 },
 'every live app names its release repository'(){for(const a of apps)if(a.status==='live'&&!/^datakid\/[\w-]+$/.test(a.repo))throw Error(a.id+' has no repo')}
};
export async function run(all,log=console.log){
 let failed=0;
 for(const [name,test] of Object.entries(all)){try{await test();log('PASS '+name)}catch(error){failed++;log('FAIL '+name+': '+error.message)}}
 log((failed?'FAILED ':'OK ')+(Object.keys(all).length-failed)+'/'+Object.keys(all).length);
 return failed;
}
