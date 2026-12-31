export function cardState({installed,latest,update,error,checked,busy,progress}={}){
 const primary=installed?{label:'Open',action:'open'}:{label:'Launch',action:'web'};
 let side=null;
 if(busy)side={label:progress==null?'Starting…':progress<100?progress+'%':'Installing…',action:null};
 else if(update)side={label:'Update',action:'install'};
 else if(installed)side={label:'Web',action:'web'};
 else if(latest)side={label:'Install',action:'install'};
 else if(error)side={label:'Retry',action:'check'};
 const chip=update?'Update '+latest:installed?'Installed '+installed:latest?'Desktop '+latest:error?'Check failed':checked?'Web only':'';
 return {primary,side,chip};
}
export function launcherState({latest,update,manual,busy,progress,checking}={}){
 if(busy)return {label:progress==null?'Starting…':progress<100?'Updating '+progress+'%':'Restarting…',action:null};
 if(checking)return {label:'Checking…',action:null};
 if(update)return {label:(manual?'Get launcher ':'Update launcher ')+latest,action:manual?'page':'install'};
 return {label:'Check for updates',action:'check'};
}
export function summary(apps){
 const updates=apps.filter(a=>a.update).length;
 if(updates)return updates+(updates===1?' update':' updates');
 return apps.some(a=>a.error)?'Check failed':'Up to date';
}
