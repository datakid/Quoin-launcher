export const LAUNCHER='datakid/Quoin-launcher';
const KEY='quion.releases',FRESH=10*60*1000;
const suffixes={
 windows:{x64:['_x64-setup.exe'],arm64:['_x64-setup.exe']},
 macos:{arm64:['_universal.dmg','_aarch64.dmg'],x64:['_universal.dmg','_x64.dmg']},
 linux:{x64:['_amd64.AppImage'],arm64:[]}
};
export const releasesPage=repo=>'https://github.com/'+repo+'/releases';
export async function detect(nav=navigator){
 const ua=nav.userAgent||'',data=nav.userAgentData;
 if(data?.mobile||/Android|iPhone|iPad|iPod|CrOS/.test(ua)||/Mac/.test(ua)&&nav.maxTouchPoints>1)return null;
 const os=/Windows/.test(ua)?'windows':/Mac/.test(ua)?'macos':/Linux/.test(ua)?'linux':null;
 if(!os)return null;
 let arch=os==='macos'?'arm64':/aarch64|arm/i.test(ua)?'arm64':'x64';
 try{const high=await data?.getHighEntropyValues?.(['architecture']);if(high?.architecture)arch=high.architecture==='arm'?'arm64':'x64'}catch{}
 return {os,arch};
}
export function pick(list,target,repo){
 const wanted=suffixes[target?.os]?.[target.arch]||[];
 for(const release of list){
  if(release.draft)continue;
  for(const suffix of wanted){
   const asset=release.assets.find(a=>a.name.endsWith(suffix)&&a.browser_download_url.startsWith(releasesPage(repo)+'/download/'));
   if(asset)return {version:release.tag_name.replace(/^v/,''),url:asset.browser_download_url,size:asset.size};
  }
 }
 return null;
}
const SYSTEMS=[['Windows','windows','x64'],['macOS · Apple silicon','macos','arm64'],['macOS · Intel','macos','x64'],['Linux','linux','x64']];
export function builds(list,repo){
 const found=[];
 for(const [label,os,arch] of SYSTEMS){
  const build=pick(list,{os,arch},repo);if(!build)continue;
  const same=found.find(b=>b.url===build.url);
  if(same){same.label='macOS';same.arches.push(arch)}else found.push({...build,label,os,arches:[arch]});
 }
 return found;
}
export const fitsHere=(build,target)=>build.os===target.os&&(build.os==='windows'||build.arches.includes(target.arch));
function read(storage){try{return JSON.parse(storage.getItem(KEY))||{}}catch{return {}}}
export async function releases(repo,{get=(...a)=>fetch(...a),storage=globalThis.localStorage,now=Date.now()}={}){
 const saved=read(storage)[repo];
 if(saved&&now-saved.at<FRESH)return saved.list;
 try{
  const reply=await get('https://api.github.com/repos/'+repo+'/releases?per_page=10',{headers:{Accept:'application/vnd.github+json'}});
  if(!reply.ok)throw Error('GitHub answered '+reply.status);
  const list=(await reply.json()).map(r=>({tag_name:r.tag_name,draft:r.draft,assets:r.assets.map(a=>({name:a.name,size:a.size,browser_download_url:a.browser_download_url}))}));
  try{storage.setItem(KEY,JSON.stringify({...read(storage),[repo]:{at:now,list}}))}catch{}
  return list;
 }catch(error){if(saved)return saved.list;throw error}
}
