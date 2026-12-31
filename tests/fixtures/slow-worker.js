const wait=ms=>{const end=performance.now()+ms;while(performance.now()<end);};
wait(900);
self.onmessage=({data})=>{
 const {protocol,requestId,projectId,revision,payload}=data;
 wait(payload.work);
 self.postMessage({protocol,requestId,projectId,revision,result:'done'});
};
self.postMessage({protocol:1,type:'ready'});
