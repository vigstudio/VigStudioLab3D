// Printer page: connect over the local network, watch, control and send prints.
const phases={IDLE:'Sẵn sàng',PREPARE:'Đang chuẩn bị',SLICING:'Đang chuẩn bị',RUNNING:'Đang in',PAUSE:'Tạm dừng',FINISH:'In xong',FAILED:'Đã dừng do lỗi',INIT:'Đang khởi động',OFFLINE:'Ngoại tuyến'}
const speeds=['Êm','Chuẩn','Nhanh','Rất nhanh']
export const minutes=m=>m>=60?Math.floor(m/60)+' giờ '+Math.round(m%60)+' phút':Math.round(m)+' phút'
// Reports leave fields out and may send numbers as text.
export function view(s){
 const p=s?.print||{},n=k=>p[k]==null||p[k]===''?null:+p[k]
 const trays=Array.from({length:4},(_,i)=>{
  const t=(p.ams?.ams?.[0]?.tray||[]).find(t=>+t.id===i)
  return t?.tray_type?{type:t.tray_type,color:'#'+(/^[0-9a-f]{6}/i.exec(t.tray_color||'')?.[0]||'cccccc'),left:+t.remain>=0?+t.remain:null}:null
 })
 const code=n('print_error')?(n('print_error')>>>0).toString(16).toUpperCase().padStart(8,'0').replace(/(.{4})/,'$1-'):null
 return {online:s?.status==='online',state:p.gcode_state||null,busy:!['IDLE','FINISH','FAILED'].includes(p.gcode_state),percent:n('mc_percent')??0,left:n('mc_remaining_time'),layer:n('layer_num'),layers:n('total_layer_num'),
  nozzle:n('nozzle_temper'),nozzleGoal:n('nozzle_target_temper'),bed:n('bed_temper'),bedGoal:n('bed_target_temper'),speed:n('spd_lvl'),
  light:(p.lights_report||[]).find(l=>l.node==='chamber_light')?.mode==='on',job:p.subtask_name||'',trays,code,hasAms:!!p.ams?.ams?.length,active:p.ams?.tray_now==null?null:+p.ams.tray_now}
}
// Start from the tray with the same material and the closest colour.
export function match(colors,types,used,trays){
 const rgb=c=>[1,3,5].map(i=>parseInt(c.slice(i,i+2),16))
 return colors.map((c,i)=>{
  if(!used[i])return -1
  let best=-1,score=Infinity
  trays.forEach((t,j)=>{
   if(!t)return
   const a=rgb(c),b=rgb(t.color),d=Math.hypot(a[0]-b[0],a[1]-b[1],a[2]-b[2])+(t.type===types[i]?0:1000)
   if(d<score){score=d;best=j}
  })
  return best
 })
}
export function printer({invoke,task,notice,status,esc,icon,icons,open,shown,thumbnail,state,studio}){
 const $=id=>document.getElementById(id)
 let now={status:'none'},saved=null,timer=null,camera=false,frame=null,job='',found=null
 const act=(kind,value=0)=>invoke('printer_command',{kind,value}).then(()=>setTimeout(poll,400),e=>notice('Máy in không nhận lệnh',String(e)))
 async function poll(){
  now=await invoke('printer_state');live()
  if(now.job?.phase&&now.job.phase!==job){
   job=now.job.phase
   if(job==='error')notice('Gửi bản in không thành công',now.job.message)
   if(job==='sent')status(now.job.message)
  }
  if(now.status==='none')stopPoll()
 }
 function startPoll(){if(!timer)timer=setInterval(()=>poll().catch(()=>{}),1500);return poll()}
 function stopPoll(){clearInterval(timer);timer=null}
 async function connect(device=null){
  await task('Đang kết nối máy in…',async()=>{
   await invoke('printer_connect',{device});now={status:'connecting'}
   for(let i=0;i<40;i++){
    await new Promise(r=>setTimeout(r,300));await startPoll()
    if(now.status==='online'||now.error)break
   }
   saved=await invoke('printer_saved')
   if(now.status!=='online'){const why=now.error||'Máy in không trả lời.';if(!saved||now.stopped){await invoke('printer_disconnect',{forget:false});now={status:'none'}}throw why}
   status('Đã kết nối '+(now.device.name||'máy in'))
  })
  open()
 }
 function badge(el,cfg){
  const v=view(now),name=now.device?.name||saved?.name||'Bambu Lab A1'
  const text=now.status==='none'?(saved?'Chưa kết nối':'Thêm máy in'):v.online?(phases[v.state]||'Đang đọc trạng thái')+(v.state==='RUNNING'?' '+v.percent+'%':''):now.status==='connecting'?'Đang kết nối…':'Mất kết nối'
  el.innerHTML='<button id="machineOpen">'+icon('printer')+'<span><b>'+esc(name)+'</b><small>'+(cfg?'Đầu 0,4 mm · PEI nhám':'Khổ in 256 × 256 × 256')+'</small></span><em class="'+(v.online?'live':'')+'">'+text+'</em></button>'
  $('machineOpen').onclick=open
  icons()
 }
 const online='<h3>Tài khoản Bambu (online)</h3><p>Bambu không cho phần mềm ngoài gửi lệnh in qua đám mây. Mở tấm này trong Bambu Studio, đăng nhập ở đó, rồi cắt lớp và gửi in. Bambu Studio chỉ nhận hình khối, nên cần chọn lại màu và thông số.</p><button class="wide" id="toStudio">'+icon('external-link')+'Mở trong Bambu Studio</button>'
 const openStudio=()=>task('Mở Bambu Studio…',async()=>{if(await studio())status('Đang mở Bambu Studio. Cắt lớp và gửi in ở đó.')})
 function form(p){
  p.innerHTML='<h3>'+icon('wifi')+'Cùng mạng Wi-Fi (không cần Internet)</h3><button class="card" id="scan"><b>Dò máy in trong mạng</b><small>Khoảng 6 giây</small></button><div id="found"></div>'+
   '<form id="connect"><label class="field"><span>Địa chỉ IP</span><input name="ip" required placeholder="192.168.1.20" value="'+esc(saved?.ip||'')+'"></label><label class="field"><span>Số sê-ri</span><input name="serial" required placeholder="039…" value="'+esc(saved?.serial||'')+'"></label><label class="field"><span>Mã truy cập</span><input name="code" required type="password" autocomplete="off" maxlength="8" placeholder="8 ký tự"></label><input type="hidden" name="name" value="'+esc(saved?.name||'')+'"><button class="primary wide">Kết nối</button></form>'+
   (saved?'<div class="row"><button id="again">Kết nối lại '+esc(saved.name||saved.ip)+'</button><button id="forget">Quên máy</button></div>':'')+
   '<details><summary>Bật quyền điều khiển trên A1</summary><p>1. Trên màn hình máy: Cài đặt → WLAN → bật <b>Chỉ LAN</b>.<br>2. Tắt rồi bật lại máy.<br>3. Vào lại mục đó, bật <b>Chế độ nhà phát triển</b>.<br>4. Đọc lại Mã truy cập vì mã có thể đổi.</p><p>Khi bật Chỉ LAN, Bambu Handy và in qua đám mây sẽ ngừng hoạt động với máy này. Tắt Chỉ LAN để dùng lại.</p></details>'+online
  $('toStudio').onclick=openStudio
  const f=$('connect')
  f.onsubmit=e=>{e.preventDefault();connect({ip:f.ip.value.trim(),serial:f.serial.value,code:f.code.value,name:f.elements.name.value})}
  if($('again'))$('again').onclick=()=>connect()
  if($('forget'))$('forget').onclick=()=>notice('Quên máy in?','Xóa địa chỉ và mã truy cập đã lưu trên máy tính này.','Quên máy',async()=>{await invoke('printer_disconnect',{forget:true});saved=null;open()})
  const list=()=>{
   $('found').innerHTML=found.map((d,i)=>'<button class="card" data-found="'+i+'"><b>'+esc(d.name)+'</b><small>'+esc(d.ip)+' · '+(d.a1?'A1':'Không phải A1, chưa hỗ trợ')+(d.lan?'':' · chưa bật Chỉ LAN')+'</small></button>').join('')||'<div class="note">Không thấy máy nào. Kiểm tra máy đang bật và cùng mạng, hoặc nhập tay bên dưới.</div>'
   document.querySelectorAll('[data-found]').forEach(b=>b.onclick=()=>{const d=found[b.dataset.found];f.ip.value=d.ip;f.serial.value=d.serial;f.elements.name.value=d.name;f.code.focus()})
  }
  if(found)list()
  $('scan').onclick=()=>task('Đang dò máy in…',async()=>{found=await invoke('printer_scan');list()})
 }
 function controls(p){
  p.innerHTML='<div id="live"></div><h3>Nhiệt độ</h3>'+[['nozzle','Đầu in',260],['bed','Bàn in',80]].map(([k,n,max])=>'<form class="field heat" data-heat="'+k+'"><span>'+n+'</span><b id="'+k+'Now"></b><input type="number" min="0" max="'+max+'" step="1" placeholder="°C" aria-label="'+n+'"><button>Đặt</button></form>').join('')+
   '<h3>Tốc độ</h3><div class="seg" id="speeds">'+speeds.map((s,i)=>'<button data-speed="'+(i+1)+'">'+s+'</button>').join('')+'</div>'+
   '<h3>Di chuyển<span class="grow"></span><select id="stepSize" aria-label="Bước"><option value="1">1 mm</option><option value="10" selected>10 mm</option><option value="50">50 mm</option></select></h3><div class="jog">'+
   [['y',1,'arrow-up','Y+'],['x',-1,'arrow-left','X−'],['home',0,'house','Về gốc'],['x',1,'arrow-right','X+'],['y',-1,'arrow-down','Y−'],['z',1,'plus','Z+'],['z',-1,'minus','Z−']].map(([k,d,ic,t],i)=>'<button data-jog="'+k+'" data-dir="'+d+'" class="j'+i+'" title="'+t+'">'+icon(ic)+(k==='z'?t:'')+'</button>').join('')+'</div>'+
   '<h3>AMS Lite<span class="grow"></span><button class="inline" id="unload">Rút nhựa</button></h3><div id="trays"></div>'+
   '<h3>Camera<span class="grow"></span><button class="inline" id="cam">'+(camera?'Tắt':'Bật')+'</button></h3><img id="frame" alt="Hình từ camera máy in" hidden>'+
   '<div class="row"><button id="lamp">'+icon('lightbulb')+'Đèn</button><button id="leave">'+icon('unplug')+'Ngắt kết nối</button></div>'+online
  document.querySelectorAll('[data-heat]').forEach(f=>f.onsubmit=e=>{e.preventDefault();const i=f.querySelector('input');if(i.value!=='')act(f.dataset.heat,+i.value);i.value=''})
  document.querySelectorAll('[data-speed]').forEach(b=>b.onclick=()=>act('speed',+b.dataset.speed))
  document.querySelectorAll('[data-jog]').forEach(b=>b.onclick=()=>act(b.dataset.jog,+b.dataset.dir*+$('stepSize').value))
  $('unload').onclick=()=>notice('Rút nhựa?','Đầu in sẽ nóng lên 220 °C rồi rút sợi đang nạp.','Rút nhựa',()=>act('unload'))
  $('toStudio').onclick=openStudio
  $('lamp').onclick=()=>act('light',view(now).light?0:1)
  $('leave').onclick=async()=>{camera=false;await invoke('printer_disconnect',{forget:false});stopPoll();now={status:'none'};open()}
  $('cam').onclick=()=>{camera=!camera;$('cam').textContent=camera?'Tắt':'Bật';if(camera)film();else $('frame').hidden=true}
  if(camera)film()
  live()
 }
 async function film(){
  if(film.on)return
  film.on=true
  try{while(camera&&shown()&&now.status==='online'){
   const raw=await invoke('printer_frame'),bytes=raw instanceof ArrayBuffer?new Uint8Array(raw):Uint8Array.from(raw)
   if(bytes.length&&$('frame')){
    const url=URL.createObjectURL(new Blob([bytes],{type:'image/jpeg'}))
    $('frame').src=url;$('frame').hidden=false
    if(frame)URL.revokeObjectURL(frame);frame=url
   }
   await new Promise(r=>setTimeout(r,700))
  }}catch(e){status('Camera: '+e)}finally{film.on=false}
 }
 let looked=''
 function live(){
  const el=$('machineOpen');if(el)badge(el.parentElement,true)
  if(!shown())return
  const v=view(now),kind=now.status==='none'?'none':'live'
  if(kind==='none'||!$('live')){if(looked!==kind||!$('panel').firstChild)panel($('panel'));if(kind==='none')return}
  if(!$('live'))return
  const up=now.job?.phase==='upload'||now.job?.phase==='check'
  $('live').innerHTML=(now.locked?'<div class="note warn">Máy đang chặn lệnh từ phần mềm ngoài. Bật Chế độ nhà phát triển trên màn hình máy để điều khiển và gửi bản in.</div>':'')+
   (!v.online?'<div class="note warn">'+(now.status==='connecting'?'Đang kết nối lại…':'Mất kết nối. '+esc(now.error||''))+'</div>':'')+
   (up?'<div class="note">'+esc(now.job.message)+' · '+now.job.percent+'%<progress max="100" value="'+now.job.percent+'"></progress></div>':'')+
   '<div class="job"><b>'+(phases[v.state]||'Đang đọc trạng thái…')+'</b>'+(v.job?'<small>'+esc(v.job)+'</small>':'')+
   (v.busy&&v.state?'<progress max="100" value="'+v.percent+'"></progress><small>'+v.percent+'%'+(v.layers?' · lớp '+v.layer+'/'+v.layers:'')+(v.left?' · còn '+minutes(v.left):'')+'</small><div class="row">'+(v.state==='PAUSE'?'<button id="resume" class="primary">'+icon('play')+'In tiếp</button>':'<button id="pause">'+icon('pause')+'Tạm dừng</button>')+'<button id="halt">'+icon('square')+'Dừng in</button></div>':'')+'</div>'+
   (v.code?'<div class="note warn">Máy báo lỗi '+v.code+'. Xem chi tiết trên màn hình máy in.</div>':'')
  const t=(a,b)=>a==null?'–':Math.round(a)+(b?' / '+Math.round(b):'')+' °C'
  $('nozzleNow').textContent=t(v.nozzle,v.nozzleGoal);$('bedNow').textContent=t(v.bed,v.bedGoal)
  document.querySelectorAll('[data-speed]').forEach(b=>b.classList.toggle('on',+b.dataset.speed===v.speed))
  const off=!v.online||v.busy
  document.querySelectorAll('[data-jog],#unload').forEach(b=>b.disabled=off)
  document.querySelectorAll('.heat button,[data-speed],#lamp').forEach(b=>b.disabled=!v.online)
  $('lamp').classList.toggle('active',v.light)
  $('trays').innerHTML=v.hasAms?v.trays.map((t,i)=>'<button data-tray="'+i+'" '+(t&&!off?'':'disabled')+' class="'+(v.active===i?'picked':'')+'" title="Nạp khe '+(i+1)+'"><i style="background:'+(t?.color||'transparent')+'"></i>'+(i+1)+'<small>'+(t?esc(t.type)+(t.left!=null?' '+t.left+'%':''):'Trống')+'</small></button>').join(''):'<small>Không thấy AMS Lite.</small>'
  document.querySelectorAll('[data-tray]').forEach(b=>b.onclick=()=>notice('Nạp khe '+(+b.dataset.tray+1)+'?','Đầu in sẽ nóng lên 220 °C và đổi sang nhựa ở khe này.','Nạp nhựa',()=>act('load',+b.dataset.tray)))
  if($('pause'))$('pause').onclick=()=>act('pause')
  if($('resume'))$('resume').onclick=()=>act('resume')
  if($('halt'))$('halt').onclick=()=>notice('Dừng bản in?','Bản in đang chạy sẽ bị hủy và không thể tiếp tục.','Dừng in',()=>act('stop'))
  icons()
 }
 function panel(p){
  looked=now.status==='none'?'none':'live'
  if(looked==='none')form(p);else controls(p)
  icons()
 }
 // ---- Send dialog ----
 async function send(report,colors,cfg,name){
  if(now.status!=='none')await poll()
  const v=view(now),types=colors.map((_,i)=>cfg.filament_type?.[i]||cfg.filament_type?.[0]||'PLA'),used=report.slots
  const image=await thumbnail(),count=used.filter(Boolean).length,p=$('popup')
  let map=match(colors,types,used,v.trays),spool=!v.hasAms
  const order=start=>({name,slots:spool?[]:map,level:$('oLevel').checked,flow:$('oFlow').checked,start,image,edit:state()})
  function draw(){
   const holes=!spool&&used.some((u,i)=>u&&map[i]<0),wrong=!spool&&used.some((u,i)=>u&&v.trays[map[i]]&&v.trays[map[i]].type!==types[i])
   const ready=v.online&&!now.locked&&!report.warning
   const block=!v.online?'':report.warning?report.warning:now.locked?'Máy đang chặn lệnh từ phần mềm ngoài. Bật Chế độ nhà phát triển trên máy.':v.busy?'Máy đang bận. Bạn vẫn có thể lưu tệp vào thẻ nhớ.':spool&&count>1?'Bản in này dùng '+count+' màu nên cần AMS Lite.':holes?'Chọn khe có nhựa cho từng màu.':''
   const checked=id=>$(id)?$(id).checked:id==='oLevel'
   const level=checked('oLevel'),flow=checked('oFlow')
   p.innerHTML='<h2>In '+esc(name)+'</h2><p>'+report.count+' lớp · '+report.estimate[0].toFixed(1)+' g nhựa · '+report.changes+' lần đổi màu</p>'+
    (v.online?'<h3>'+icon('printer')+esc(now.device.name||'Bambu Lab A1')+'</h3>'+(v.hasAms?'<label class="field"><span>Lấy nhựa từ</span><select id="oFrom"><option value="ams">AMS Lite</option><option value="spool" '+(spool?'selected':'')+'>Cuộn ngoài</option></select></label>':'')+
     (spool?'':used.map((u,i)=>u?'<label class="field"><span class="row"><i class="swatch" style="background:'+colors[i]+'"></i>Màu '+(i+1)+' · '+esc(types[i])+'</span><select data-map="'+i+'"><option value="-1">Chọn khe</option>'+v.trays.map((t,j)=>'<option value="'+j+'" '+(map[i]===j?'selected':'')+(t?'':' disabled')+'>Khe '+(j+1)+' · '+(t?esc(t.type):'trống')+'</option>').join('')+'</select><i class="swatch" style="background:'+(v.trays[map[i]]?.color||'transparent')+'"></i></label>':'').join(''))+
     '<label class="field"><span>Cân bàn trước khi in</span><input type="checkbox" id="oLevel" '+(level?'checked':'')+'></label><label class="field"><span>Hiệu chỉnh lưu lượng</span><input type="checkbox" id="oFlow" '+(flow?'checked':'')+'></label>'+
     (wrong?'<div class="note warn">Loại nhựa trong khe khác với loại đã cắt lớp.</div>':'')+(block?'<div class="note warn">'+esc(block)+'</div>':'')+
     '<div class="note">Bản thử nghiệm, chưa kiểm chứng trên máy thật. Dọn sạch bàn in và đứng cạnh máy khi in lớp đầu.</div><button class="primary wide" id="oPrint" '+(!ready||v.busy||holes||spool&&count>1?'disabled':'')+'>'+icon('send')+'Gửi và in</button><button class="wide" id="oStore" '+(ready?'':'disabled')+'>Chỉ lưu vào thẻ nhớ</button>'
     :'<div class="note">Chưa kết nối máy in. Kết nối qua Wi-Fi để gửi thẳng, hoặc dùng Bambu Studio.</div><input type="checkbox" id="oLevel" checked hidden><input type="checkbox" id="oFlow" hidden><button class="primary wide" id="oConnect">'+icon('wifi')+'Kết nối máy in</button>')+
    '<button class="wide" id="oStudio">'+icon('external-link')+'Mở trong Bambu Studio (cắt lớp lại)</button><div class="row"><div class="grow"></div><button id="back">Đóng</button></div>'
   icons()
   $('back').onclick=()=>p.close()
   const on=(id,fn)=>{if($(id))$(id).onclick=fn}
   if($('oFrom'))$('oFrom').onchange=e=>{spool=e.target.value==='spool';draw()}
   p.querySelectorAll('[data-map]').forEach(s=>s.onchange=()=>{map[s.dataset.map]=+s.value;draw()})
   on('oConnect',()=>{p.close();open()})
   const go=start=>{
    const o=order(start);p.close()
    return task('Đóng gói bản in…',async()=>{job='';await invoke('printer_send',{order:o});open();await poll()})
   }
   on('oPrint',()=>go(true));on('oStore',()=>go(false))
   on('oStudio',()=>{p.close();openStudio()})
  }
  draw();if(!p.open)p.showModal()
 }
 return {badge,panel,send,async init(){saved=await invoke('printer_saved')}}
}
