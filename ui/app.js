const invoke=window.__TAURI_INTERNALS__.invoke, el=id=>document.getElementById(id);
let init=false,prev;
async function refresh(){
 const s=await invoke('state');
 el('status').textContent=s.status;
 el('status').classList.toggle('online',s.status==='Verbonden');
 el('update').textContent=s.update||'';
 if(!init){
   for(const k of ['clipboard','cleanup','autostart','notify'])el(k).checked=s[k];
   for(const k of ['folder','days'])el(k).value=s[k];
   init=true;
 }
 const list=s.files.slice(0,20);
 if(prev===JSON.stringify(list))return;
 prev=JSON.stringify(list);
 el('items').textContent=list.length?'':'Nog geen foto’s ontvangen.';
 for(const f of list){
   const row=document.createElement('div');row.className='file';
   const date=document.createElement('span');date.textContent=new Date(f.at).toLocaleString('nl-NL',{dateStyle:'short',timeStyle:'short'});
   row.append(f.name,date);el('items').append(row);
 }
}
el('open').onclick=()=>invoke('open_folder');
document.querySelector('form').onsubmit=async e=>{
 e.preventDefault();
 try{
   const data={folder:el('folder').value,days:+el('days').value};
   for(const k of ['clipboard','cleanup','autostart','notify'])data[k]=el(k).checked;
   await invoke('configure',data);el('msg').textContent='Opgeslagen';
 }catch(err){el('msg').textContent=String(err)}
};
refresh();setInterval(refresh,2000);
