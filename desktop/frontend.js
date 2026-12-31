import {effects} from './effects.js'
import {workspace,tools} from './workspace.js'
import {printer} from './printer.js'
import {editSetting} from './settings.js'
import {library} from './library.js'
import * as T from 'three'
import {OrbitControls} from 'three/examples/jsm/controls/OrbitControls.js'
import {TransformControls} from 'three/examples/jsm/controls/TransformControls.js'
import {createIcons,Layers3,FolderOpen,Save,Box,Layers2,Slice,ChevronDown,Scan,Plus,Minus,Grid3x3,PackageOpen,Printer,SlidersHorizontal,Rotate3d,Palette,Trees,Settings2,Scissors,Undo2,Redo2,Search,Shell,Wind,Check,Info,Library,MousePointer2,ArrowDownToLine,Maximize,Shapes,Cylinder,Circle,Cone,Pencil,Copy,Trash2,Wifi,Camera,House,Lightbulb,Pause,Play,Square,Send,RefreshCw,Unplug,ExternalLink,Thermometer,ArrowUp,ArrowDown,ArrowLeft,ArrowRight,FileBox,PersonStanding} from 'lucide'
const $=id=>document.getElementById(id), all=s=>Array.from(document.querySelectorAll(s)), invoke=window.__TAURI__.core.invoke
const icons=()=>createIcons({icons:{Layers3,FolderOpen,Save,Box,Layers2,Slice,ChevronDown,Scan,Plus,Minus,Grid3x3,PackageOpen,Printer,SlidersHorizontal,Rotate3d,Palette,Trees,Settings2,Scissors,Undo2,Redo2,Search,Shell,Wind,Check,Info,Library,MousePointer2,ArrowDownToLine,Maximize,Shapes,Cylinder,Circle,Cone,Pencil,Copy,Trash2,Wifi,Camera,House,Lightbulb,Pause,Play,Square,Send,RefreshCw,Unplug,ExternalLink,Thermometer,ArrowUp,ArrowDown,ArrowLeft,ArrowRight,FileBox,PersonStanding}})
const icon=Object.assign(k=>'<i data-lucide="'+k+'"></i>',{draw:icons}),esc=v=>String(v).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
let boot,used,cfg,info,report,colors,tab=6,dirty=false,busy=false,preset=-1
let renderer,scene,cam,ctrl,mesh=null,bed,modelSize=new T.Vector3(),box,layerNum=1,layerId=0,lines,zoom=1,pan=[0,0],ams=false,only=false,mode=false
const state=()=>({cfg,palette:colors.map(c=>[1,3,5].map(i=>parseInt(c.slice(i,i+2),16)))})
function status(t){$('status').textContent=t;$('status').title=t}
window.onerror=(m,s,l,c,e)=>{status(m+' '+l+' '+c);console.error(e)}
window.onunhandledrejection=e=>status(e.reason)
async function task(msg,fn){
if(busy)return
busy=true;$('veil').hidden=false;$('veil').querySelector('span').textContent=msg
try{await fn()}catch(e){status('Lỗi • '+e);notice('Không hoàn tất được',String(e))}finally{busy=false;$('veil').hidden=true}
}
function notice(title,t,action,fn){
let p=$('popup');p.innerHTML='<h2>'+esc(title)+'</h2><p style="white-space:pre-line;overflow-wrap:anywhere">'+esc(t)+'</p><div class="row"><div class="grow"></div><button id="back">'+(action?'Quay lại':'Đóng')+'</button>'+(action?'<button id="confirm" class="primary">'+esc(action)+'</button>':'')+'</div>';p.showModal();$('back').onclick=()=>p.close();if(action)$('confirm').onclick=()=>{p.close();fn()}
}
// A checklist in the same dialog. Resolves to the ticked rows, or null when dismissed.
function ask(title,t,rows,action){
 const p=$('popup')
 return new Promise(done=>{
  p.innerHTML='<h2>'+esc(title)+'</h2><p>'+esc(t)+'</p><div class="checks">'+rows.map((r,i)=>'<label><input type="checkbox" value="'+i+'">'+r+'</label>').join('')+'</div><div class="row"><div class="grow"></div><button id="back">Quay lại</button><button id="confirm" class="primary">'+esc(action)+'</button></div>'
  let answer=null
  p.addEventListener('close',()=>done(answer),{once:true})
  $('back').onclick=()=>p.close()
  $('confirm').onclick=()=>{answer=[...p.querySelectorAll('.checks input:checked')].map(e=>+e.value);p.close()}
  p.showModal()
 })
}
function changed(){dirty=true;clearBoardReport();if(mode)show(false);if(wantLive())queueLive();else status('Có thay đổi · Cắt lại để cập nhật đường in')}
// Picture shown on the printer's screen and in Bambu Studio.
async function thumbnail(){
 if(!renderer)return []
 const v=renderer.domElement,out=document.createElement('canvas'),nodes=layoutBoard.nodes()
 out.width=out.height=512
 const b=new T.Box3();nodes.forEach(n=>b.expandByObject(n));if(b.isEmpty())return []
 const cam2=new T.OrthographicCamera(-1,1,1,-1,.1,4000),r=b.getSize(new T.Vector3()).length()*.52
 cam2.up.set(0,0,1);cam2.position.copy(b.getCenter(new T.Vector3())).add(new T.Vector3(.56,-1,.9).normalize().multiplyScalar(1500));cam2.lookAt(b.getCenter(new T.Vector3()))
 cam2.left=cam2.bottom=-r;cam2.right=cam2.top=r;cam2.updateProjectionMatrix()
 const size=renderer.getSize(new T.Vector2()),ratio=renderer.getPixelRatio()
 const stage=new T.Group(),hidden=[]
 scene.children.forEach(c=>{if(c.visible&&!c.isLight){hidden.push(c);c.visible=false}})
 nodes.forEach(n=>{n.updateWorldMatrix(true,false);const m=new T.Mesh(n.geometry,n.material);m.matrixAutoUpdate=false;m.matrix.copy(n.matrixWorld);stage.add(m)})
 scene.add(stage)
 renderer.setPixelRatio(1);renderer.setSize(512,512,false);renderer.render(scene,cam2)
 out.getContext('2d').drawImage(v,0,0)
 scene.remove(stage);hidden.forEach(c=>c.visible=true)
 renderer.setPixelRatio(ratio);renderer.setSize(size.x,size.y,false);draw()
 const blob=await new Promise(d=>out.toBlob(d,'image/png'))
 return blob?[...new Uint8Array(await blob.arrayBuffer())]:[]
}
// One main button at a time: slice first, then print.
function buttons(){
 const ready=!!info,done=!!report&&!stale
 $('slice').hidden=done;$('print').hidden=!done;$('export').disabled=!done
 for(const k of ['preview','movie','model'])$(k).disabled=!ready
 $('quick').hidden=!ready||mode||review&&!liveOn||tab===5||tab===7
}
const read=k=>Array.isArray(cfg[k])?cfg[k][0]:cfg[k],num=k=>parseFloat(read(k))||0
function set(k,v){if(Array.isArray(cfg[k]))cfg[k][0]=String(v);else cfg[k]=String(v);changed()}
function initView(){
if(renderer)return
let el=$('view');renderer=new T.WebGLRenderer({antialias:true,alpha:true});renderer.setPixelRatio(Math.min(devicePixelRatio,1.6));el.append(renderer.domElement)
scene=new T.Scene();cam=new T.OrthographicCamera(-1,1,1,-1,.1,4000);cam.up.set(0,0,1);cam.position.set(460,-470,460)
ctrl=new OrbitControls(cam,renderer.domElement);ctrl.minZoom=.15;ctrl.maxZoom=70;ctrl.addEventListener('change',draw)
let hemi=new T.HemisphereLight(0xffffff,0xa9adb1,1.5);hemi.position.set(0,0,1);scene.add(hemi)
for(let [x,y,z,i] of [[-4,-6,8,2.1],[2,4,5,1.25]]){let d=new T.DirectionalLight(0xffffff,i);d.position.set(x,y,z);scene.add(d)}
bed=new T.Group();scene.add(bed)
let plate=new T.Mesh(new T.BoxGeometry(256,256,3),new T.MeshStandardMaterial({color:0x4a5158,roughness:1}));plate.position.set(128,128,-1.8);bed.add(plate)
for(let j=0;j<2;j++){let pts=[]
for(let i=0;i<=256;i+=8){if((i%32===0)!==!!j)continue;pts.push(i,0,-.02,i,256,-.02,0,i,-.02,256,i,-.02)}
let g=new T.BufferGeometry();g.setAttribute('position',new T.Float32BufferAttribute(pts,3));bed.add(new T.LineSegments(g,new T.LineBasicMaterial({color:j?0xa3abb2:0x6d767e,transparent:true,opacity:.8})))}
const axes=new T.AxesHelper(28);axes.position.set(0,0,0);bed.add(axes)
new ResizeObserver(resize).observe($('stage'))
}
let pendingDraw=0,gpuFence=null
function draw(){
 if(!renderer||mode||pendingDraw)return
 pendingDraw=requestAnimationFrame(renderView)
}
function renderView(){
 pendingDraw=0
 if(mode)return
 const gl=renderer.getContext()
 if(gl.isContextLost()){gpuFence=null;pauseFilm();return}
 if(gpuFence){
   if(gl.clientWaitSync(gpuFence,0,0)===gl.TIMEOUT_EXPIRED){draw();return}
   gl.deleteSync(gpuFence);gpuFence=null
 }
 renderer.render(scene,cam);triad()
 if(review){gpuFence=gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE,0);gl.flush()}
}
// Axis directions as seen from the current camera.
function triad(){
 const c=$('triad').getContext('2d'),q=cam.quaternion.clone().invert()
 c.clearRect(0,0,144,144);c.lineWidth=4;c.font='600 21px "Noto Sans",sans-serif';c.textAlign='center';c.textBaseline='middle'
 const ends=[['X',[1,0,0],'#c03328'],['Y',[0,1,0],'#3d8a35'],['Z',[0,0,1],'#2b63b8']].map(([n,v,k])=>[n,new T.Vector3(...v).applyQuaternion(q),k]).sort((a,b)=>a[1].z-b[1].z)
 for(const [n,v,k] of ends){
  c.strokeStyle=c.fillStyle=k;c.beginPath();c.moveTo(72,72);c.lineTo(72+v.x*44,72-v.y*44);c.stroke()
  if(Math.hypot(v.x,v.y)>.2)c.fillText(n,72+v.x*58,72-v.y*58)
 }
}
function resize(){if(!renderer||!box)return;if(mode){drawLayer();return}
let w=$('stage').clientWidth,h=$('stage').clientHeight,s=Math.max(1,modelSize.length())*.63/Math.min(w,h)
if(onBoard()&&!review&&cam.position.z-ctrl.target.z>799.99)s=.57*Math.max(modelSize.x/(w*.91),modelSize.y/(h*.8))
cam.left=-s*w;cam.right=s*w;cam.top=s*h;cam.bottom=-s*h;cam.updateProjectionMatrix();renderer.setSize(w,h);draw()}
function look(id='iso'){
if(!box)return
const d={iso:[.56,-1,1.18],top:[0,-.001,1],front:[0,-1,.0001],side:[1,0,.0001],bottom:[0,-.001,-1]}[id]
const dir=d?new T.Vector3(...d):cam.position.clone().sub(ctrl.target)
if(d){layoutBoard?.showBeds(id!=='bottom');if(review)bed.visible=id!=='bottom'}
ctrl.target.copy(box.getCenter(new T.Vector3()));cam.position.copy(ctrl.target).add(dir.normalize().multiplyScalar(800));cam.zoom=1;ctrl.update();if(d)all('#angles button').forEach(e=>e.classList.toggle('on',e.id===id));resize()}
function measure(){
box=new T.Box3().setFromObject(mesh,true);modelSize=box.getSize(new T.Vector3())
$('stats').textContent=modelSize.toArray().map(v=>v.toFixed(1)).join(' × ')+' mm'
resize()
}
function projected(){
let area=0,flat=0
for(const node of layoutBoard?.nodes()||[]){
const v=node.geometry.attributes.position.array,n=node.geometry.attributes.normal.array
const dir=new T.Vector3(0,0,1).applyQuaternion(node.quaternion.clone().invert())
for(let i=0;i<v.length;i+=9){
const nz=n[i]*dir.x+n[i+1]*dir.y+n[i+2]*dir.z
if(nz>-.70710678||v[i]*dir.x+v[i+1]*dir.y+v[i+2]*dir.z+node.position.z<.15)continue
let ax=v[i+3]-v[i],ay=v[i+4]-v[i+1],az=v[i+5]-v[i+2],bx=v[i+6]-v[i],by=v[i+7]-v[i+1],bz=v[i+8]-v[i+2]
const projectedArea=Math.abs((ay*bz-az*by)*dir.x+(az*bx-ax*bz)*dir.y+(ax*by-ay*bx)*dir.z)*.5
area+=projectedArea;if(nz<-.985)flat+=projectedArea
}}
return {area,flat}
}
function tint(){layoutBoard?.tint()}
async function openFile(path,force=false){
if((dirty||layoutBoard?.modified)&&!force)return notice('Mở dự án khác?','Bạn còn thay đổi chưa lưu.','Bỏ thay đổi',()=>openFile(path,true))
let opened=false
await task('Đang đọc mô hình…',async()=>{
const data=await invoke('load',{path:path||null});if(!data)return
if(mode||review)leave()
edition++;stale=false
closeParts();dropFocus();layoutBoard?.dispose();layoutBoard=null;splitOptions=null;strategy='auto';initView();clearFilm()
info=data;cfg=structuredClone(data.cfg);dirty=false;preset=-1;report=null
colors=['#27ad9a','#2b3442','#f36362','#418cfd'].map((d,i)=>data.palette?'#'+data.palette[i].map(n=>n.toString(16).padStart(2,'0')).join(''): /^#[a-f0-9]{6}/i.test(cfg.filament_colour?.[i])?cfg.filament_colour[i].slice(0,7):d)
$('stage').className='ready';$('file').innerHTML=icon('file-box')+'<b>'+esc(data.name)+'</b>'
all('.needs').forEach(e=>e.disabled=false);bed.visible=false
const names=await invoke('prepare_workspace')
layoutBoard=workspace({scene,cam,bed,canvas:renderer.domElement,ctrl,draw,colors:()=>colors,invoke,task,notice,ask,status,esc,icon,plates:1,
 frame:(b,keep)=>{box=b;modelSize=b.getSize(new T.Vector3());look(keep?null:'iso')},
 invalidate:clearBoardReport,enabled:()=>onBoard()&&!review&&!mode,shown:()=>tab===6,library:openLibrary,split:splitObject,
 risk:()=>tab===3?-Math.cos((num('support_threshold_angle')||45)*Math.PI/180):null,
 gizmo:()=>new TransformControls(cam,renderer.domElement),
 editPalette:(i,c)=>{colors[i]=c;cfg.filament_colour=colors.slice();dirty=true}
})
tab=6;await layoutBoard.load(names,true);layoutBoard.focus();look()
switchTab({'--settings':4,'--support':3}[boot.mode]??6);opened=true
status(!/\.(obj|glb)$/i.test(data.name)?'Kéo mẫu để dời · Chọn công cụ trên thanh phía trên để chỉnh':data.palette?'Đã gom màu trong tệp về các khe nhựa · Bấm ô màu để chỉnh theo cuộn nhựa bạn có':'Tệp này không kèm màu · Dùng Tô màu để tô')
})
if(opened&&!$('popup').open)layoutBoard.checkSize(true)
}
const rail=[6,0,3,4,7]
const markTab=n=>all('#rail button').forEach(b=>b.classList.toggle('on',b.dataset.tab===String(n)))
function openLibrary(){
 return library({invoke,hasModel:!!info,choose:async(path,add)=>{
  if(!add)return openFile(path)
  if(mode||review)show(false)
  if(tab!==6)switchTab(6)
  await layoutBoard.add([path]);if(!$('popup').open)layoutBoard.checkSize()
 }}).catch(e=>notice('Không mở được thư viện',String(e)))
}
const tabs={0:['sliders-horizontal','Thông số','Thông số in'],3:['trees','Giá đỡ','Giá đỡ'],4:['settings-2','Nâng cao','Mọi thông số in'],5:['scissors','Tách mẫu','Tách mẫu và tạo ngàm'],6:['box','Vật thể',''],7:['printer','Máy in','']}
const options={sparse_infill_pattern:[['gyroid','Gyroid'],['rectilinear','Đường thẳng']],support_type:[['tree(auto)','Cây'],['normal(auto)','Thẳng']]}
const units={layer_height:'mm',initial_layer_print_height:'mm',line_width:'mm',sparse_infill_density:'%',outer_wall_speed:'mm/s',inner_wall_speed:'mm/s',initial_layer_speed:'mm/s',nozzle_temperature:'°C',textured_plate_temp:'°C',support_threshold_angle:'°',support_top_z_distance:'mm',support_base_pattern_spacing:'mm',support_object_xy_distance:'mm',tree_support_branch_angle:'°',tree_support_branch_diameter:'mm',tree_support_tip_diameter:'mm',tree_support_branch_distance:'mm',tree_support_branch_diameter_angle:'°'}
const titles={sparse_infill_pattern:'Kiểu ruột',initial_layer_print_height:'Chiều cao lớp đầu',sparse_infill_density:'Mật độ ruột',support_threshold_angle:'Góc ngưỡng',support_top_z_distance:'Khe trên Z',support_object_xy_distance:'Khe ngang XY',support_base_pattern_spacing:'Khoảng cách đỡ',tree_support_branch_diameter_angle:'Góc mở nhánh',tree_support_branch_diameter:'Đường kính nhánh',tree_support_tip_diameter:'Đường kính ngọn',tree_support_branch_distance:'Khoảng nhánh',support_interface_top_layers:'Số lớp tiếp xúc'}
const guide={...effects,
layer_height:'Lớp mỏng giữ chi tiết tốt hơn nhưng tăng số lớp. Thử 0,16 mm cho mẫu nhiều chi tiết.',
initial_layer_print_height:'Lớp đầu dày hơn giúp bám bàn. Gợi ý 0,20 mm với vòi 0,4 mm.',
line_width:'Bước tính ruột và giá đỡ. Đường rộng hơn lấp khe tốt nhưng giảm độ sắc ở góc nhỏ.',
wall_loops:'Số vòng bao quanh mỗi lớp. Tăng từ 2 lên 3 để thành cứng hơn.',
sparse_infill_density:'Phần trăm ruột bên trong. Thử 10–15% cho mô hình trang trí.',
sparse_infill_pattern:'Gyroid tạo mạng cong liên tục. Đường thẳng đổi hướng X/Y theo lớp.',
top_shell_layers:'Nhiều lớp đặc hơn giúp che ruột. Độ dày tối thiểu có thể làm tăng số lớp.',
bottom_shell_layers:'Tăng để đáy dày và cứng hơn. Tính từ mặt dưới của từng vùng.',
initial_layer_speed:'In chậm lớp đầu để nhựa có thời gian bám vào bàn.',
outer_wall_speed:'Giảm tốc để bề mặt ngoài mịn hơn. Tốc độ còn chịu giới hạn lưu lượng.',
inner_wall_speed:'Tăng tốc thành trong để rút ngắn thời gian, giảm khi thành bị thiếu nhựa.',
nozzle_temperature:'Nhiệt độ sau lớp đầu. Bản xuất A1 chỉ nhận PLA trong giới hạn của hồ sơ nhựa.',
textured_plate_temp:'Nhiệt độ duy trì sau lớp đầu trên bàn PEI nhám.',
enable_support:'Tạo đường đỡ cho các phần nhô. Vùng màu cam chỉ là dự báo theo góc.',
support_type:'Cây nối các đầu đỡ về thân chung. Thẳng tạo trụ ngay dưới vùng nhô.',
support_threshold_angle:'Đo từ mặt phẳng ngang. Tăng góc để đỡ nhiều phần nhô hơn. 0 dùng 45°.',
bridge_no_support:'Bỏ giá đỡ dưới trần kín ngắn, như đáy lỗ chốt hoặc lỗ nam châm. Mặc định tối đa 10 mm.',
support_critical_regions_only:'Chỉ đỡ vùng nhô xa lớp bên dưới. Giảm nhựa nhưng có thể bỏ sót mép.',
support_remove_small_overhang:'Bỏ điểm nhô đơn lẻ không có ô vật liệu liền kề.',
support_on_build_plate_only:'Chỉ giữ giá nối xuống bàn. Vùng nằm trên mẫu có thể không được đỡ.',
tree_support_branch_angle:'Góc tối đa so với phương đứng. Tăng để nhánh vươn xa và dễ nhập thân.',
tree_support_branch_distance:'Khoảng lấy mẫu đầu nhánh. Giảm để tăng số điểm đỡ, đổi lại tốn nhựa hơn.',
tree_support_tip_diameter:'Ngọn nhỏ dễ gỡ, ngọn lớn giữ bề mặt tốt hơn. Làm tròn theo lưới.',
tree_support_branch_diameter:'Đường kính cơ sở của thân. Tăng cho vật thể cao hoặc dễ rung.',
tree_support_branch_diameter_angle:'Tốc độ tăng đường kính khi nhánh đi xuống dưới. 0 giữ đường kính tới khi gộp nhánh.',
tree_support_wall_count:'Số vòng vỏ thân. −1 tự động dùng một vòng. Thêm vòng tăng độ cứng.',
support_base_pattern:'Lưới in hai hướng trên cùng lớp. Đường thẳng đổi hướng theo lớp.',
support_interface_pattern:'Kiểu đường ở vùng tiếp xúc gần mẫu. Lưới tạo mặt đỡ dày hơn.',
support_angle:'Hướng khởi đầu trên lưới XY, làm tròn về 0° hoặc 90°.',
support_top_z_distance:'Khe giữa đỉnh giá và đáy mẫu. Thử một lớp để cân bằng độ mịn và khả năng tháo.',
support_bottom_z_distance:'Khe dưới chân giá khi giá bắt đầu trên mẫu. Không áp dụng nếu chỉ đỡ từ bàn.',
support_object_xy_distance:'Khoảng hở ngang. Tăng để tránh dính thành, giảm để đỡ sát mép.',
support_object_first_layer_gap:'Tách chân giá khỏi vật thể ở lớp đầu để dễ gỡ.',
support_interface_top_layers:'Số lớp đỡ dày ngay dưới mẫu. Tăng nếu mặt dưới bị võng.',
support_interface_bottom_layers:'Số lớp tiếp xúc trên bề mặt mẫu bên dưới chân giá.',
support_base_pattern_spacing:'Khe giữa các đường trong thân giá. Lớn hơn dùng ít nhựa hơn.',
support_interface_spacing:'Khe đường ở mặt trên của giá. 0 tạo lớp tiếp xúc đặc.',
support_bottom_interface_spacing:'Khe đường ở mặt dưới của giá.',
support_expansion:'Mở rộng vùng chân và thân của giá thẳng. Giá trị âm thu hẹp vùng đỡ.',
support_speed:'Tốc độ thân giá. Hạ tốc khi giá cao, mảnh hoặc rung.',
support_interface_speed:'Tốc độ ở các mặt tiếp xúc. Chậm hơn giúp đường đều.',
support_line_width:'Độ rộng dùng tính lượng đùn cho đường giá đỡ.',
support_filament:'Mặc định dùng nhựa đang in ở lớp đó để không đổi khe thêm. Chọn một khe nếu cần nhựa đỡ riêng. A1 hiện chỉ xuất PLA.',
support_interface_filament:'Chọn nhựa cho lớp tiếp xúc. Dùng cùng khe với thân để giảm số lần đổi màu.',
enforce_support_layers:'Tăng độ nhạy dò phần nhô ở số lớp đầu được chỉ định.',
}
Object.assign(units,{support_speed:'mm/s',support_interface_speed:'mm/s',support_line_width:'mm',support_angle:'°',support_bottom_z_distance:'mm',support_object_first_layer_gap:'mm',support_bottom_interface_spacing:'mm',support_interface_spacing:'mm',support_expansion:'mm'})
Object.assign(titles,{support_angle:'Hướng nền',support_filament:'Nhựa thân',support_interface_filament:'Nhựa tiếp xúc',support_interface_speed:'Tốc độ tiếp xúc',tree_support_wall_count:'Vòng thành cây',support_base_pattern:'Kiểu nền',support_interface_pattern:'Kiểu tiếp xúc',support_interface_top_layers:'Lớp tiếp xúc trên',support_interface_bottom_layers:'Lớp tiếp xúc dưới',support_bottom_interface_spacing:'Khe đường dưới',support_interface_spacing:'Khe đường trên',support_bottom_z_distance:'Khe dưới Z',support_critical_regions_only:'Chỉ vùng trọng yếu',bridge_no_support:'Không đỡ trần ngắn',support_remove_small_overhang:'Bỏ điểm nhô nhỏ',support_object_first_layer_gap:'Khe lớp đầu',support_expansion:'Nới rộng giá'})
const slotChoices=[['0','Mặc định'],...Array.from({length:4},(_,i)=>[String(i+1),'Khe '+(i+1)])]
Object.assign(options,{support_angle:[['0','0°'],['90','90°']],support_base_pattern:[['default','Tự động'],['rectilinear','Đường thẳng'],['rectilinear-grid','Lưới']],support_interface_pattern:[['auto','Tự động'],['rectilinear','Đường thẳng'],['rectilinear_interlaced','Đan xen'],['concentric','Đồng tâm'],['grid','Lưới']],support_filament:slotChoices,support_interface_filament:slotChoices})
const bounds={layer_height:[.04,.3,.01],initial_layer_print_height:[.04,.3,.01],line_width:[.32,.6,.01],wall_loops:[1,12,1],sparse_infill_density:[0,100,1],support_threshold_angle:[0,89,1],tree_support_branch_angle:[0,65,1],tree_support_branch_distance:[1,15,.5],tree_support_tip_diameter:[.3,5,.1],tree_support_branch_diameter:[.8,10,.1],tree_support_branch_diameter_angle:[0,20,1],tree_support_wall_count:[-1,4,1],support_expansion:[-1,3,.1],support_interface_top_layers:[0,20,1],support_interface_bottom_layers:[0,20,1],nozzle_temperature:[190,240,1],textured_plate_temp:[30,75,1]}

const shapes=[['tree_organic','Cây hữu cơ','Đầu nhỏ, ít dấu trên mặt cong. Kiểm tra các đảo nhỏ trước khi in.'],['tree_slim','Cây mảnh','Nhánh gom sớm, tiết kiệm nhựa. Tránh dùng cho phần nhô nặng.'],['tree_strong','Cây chắc','Thân lớn và nhánh gần nhau cho mẫu cao. Có thể khó tháo hơn.'],['tree_hybrid','Cây lai','Cột thẳng dưới mảng phẳng rộng, nhánh cây dưới chi tiết nhỏ.'],['snug','Ôm sát','Bám theo hình chiếu mặt nhô để giảm vùng chạm bên hông.'],['grid','Lưới chắc','Nền đan chéo và chân rộng, thích hợp cho mặt phẳng lớn.']]
const styleChoices=[['default','Mặc định'],...shapes.map(([id,name])=>[id,name])]
Object.assign(options,{support_style:styleChoices,timelapse_type:[['0','Thông thường'],['1','Mượt']],wall_filament:slotChoices,sparse_infill_filament:slotChoices,solid_infill_filament:slotChoices})
Object.assign(guide,{support_interface_loop_pattern:'Thêm một vòng ở mép lớp tiếp xúc để giữ các đường rời thành mảng. Có thể để lại dấu viền.',support_style:'Chọn hình dáng theo vùng nhô. Khi đổi kiểu, họ giá cây hoặc thẳng sẽ tự đổi theo.',support_interface_pattern:'Đường thẳng dễ bóc theo dải. Đan xen đổi hướng mỗi lớp. Đồng tâm chạy theo viền. Lưới đỡ chắc nhưng khó gỡ hơn.'})
titles.support_interface_loop_pattern='Vòng viền tiếp xúc'
function alignStyle(k){
 if(k==='support_style'&&read(k)!=='default')cfg.support_type=read(k).startsWith('tree')?'tree(auto)':'normal(auto)'
 if(k==='support_type'&&read('support_style')?.startsWith('tree')!==read(k).startsWith('tree'))cfg.support_style='default'
}
function gapHint(){
 const e=$('gapHint');if(!e)return
 const h=num('layer_height')||.16,n=Math.max(0,Math.min(50,Math.round(num('support_top_z_distance')/h)))
 e.textContent='Khe trên thực tế '+(h*n).toLocaleString('vi',{maximumFractionDigits:3})+' mm · '+n+' lớp. '+(!n?'Cảnh báo, cùng loại nhựa có thể dính chặt.':n>1?'Dễ tách hơn, mặt dưới có thể võng.':'Kiểm tra trên một mẫu nhỏ trước khi in.')
 e.classList.toggle('warn',!n)
}
function effect(k){
 const f=n=>Number(n.toFixed(3)).toLocaleString('vi',{maximumFractionDigits:3})
 const h=num('layer_height')||.16
 let value=guide[k]||''
 if(!used.has(k))return (value?value+' ':'')+'Hiện chỉ lưu trong hồ sơ. Thay đổi mục này chưa tác động đến đường in của VigStudio.'
 const v=num(k)
 if(k==='layer_height')value+=' Với chiều cao 20 mm và lớp đầu '+f(num('initial_layer_print_height'))+' mm, dự kiến '+Math.max(1,1+Math.ceil((20-num('initial_layer_print_height'))/h-1e-5))+' lớp.'
 if(k==='wall_loops'||k==='line_width')value+=' Bề dày thành danh nghĩa khoảng '+f(num('wall_loops')*num('line_width'))+' mm nếu đủ chỗ.'
 if(k==='support_top_z_distance'||k==='support_bottom_z_distance'){
  const n=Math.max(0,Math.round(v/h));value+=' Tương đương '+n+' lớp, khoảng '+f(n*h)+' mm.'+(n===0?' Không có khe, giá dễ dính vào mẫu.':'')
 }
 if(/^(top|bottom)_shell_(layers|thickness)$/.test(k)){
  const side=k.split('_')[0],n=Math.max(num(side+'_shell_layers'),Math.ceil(num(side+'_shell_thickness')/h))
  value+=' Mục tiêu '+n+' lớp đặc, xấp xỉ '+f(n*h)+' mm.'
 }
 if(k==='sparse_infill_density')value+=v===0?' Không có ruột đỡ bên dưới mặt trên.':' Mật độ hiện tại '+f(v)+'%.'
 return value
}
function updateHints(){
 all('[data-impact]').forEach(el=>el.textContent=effect(el.dataset.impact))
}
function fields(keys){return keys.split(' ').filter(k=>cfg[k]!=null).map(k=>{
let v=read(k),label=titles[k]||boot.labels[k]||k
let input=options[k]?'<select data-key="'+k+'">'+options[k].map(([x,s])=>'<option '+(x===v?'selected':'')+' value="'+x+'">'+s+'</option>').join('')+'</select>':
['enable_support','support_on_build_plate_only','support_critical_regions_only','support_remove_small_overhang','bridge_no_support','support_interface_loop_pattern'].includes(k)?'<input data-key="'+k+'" type="checkbox" '+(v==='1'?'checked':'')+'>':'<input data-key="'+k+'" type="number" step="'+(bounds[k]?.[2]??"any")+'" min="'+(bounds[k]?.[0]??0)+'" max="'+(bounds[k]?.[1]??999)+'" value="'+esc(parseFloat(v))+'"><small>'+(units[k]||'')+'</small>'
return '<div class="item"><label title="'+esc(guide[k]||k)+'" class="field '+(JSON.stringify(cfg[k])!==JSON.stringify(info.cfg[k])?'changed':'')+'"><span>'+esc(label)+(guide[k]?'<button class="tip" type="button" data-tip="'+k+'" title="Giải thích thông số">?</button>':'')+'</span>'+input+'</label><div class="explain" hidden><span data-impact="'+k+'">'+esc(effect(k))+'</span><div class="row"><small>Gốc: '+esc([info.cfg[k]].flat()[0])+' '+(units[k]||'')+'</small><div class="grow"></div><button data-restore="'+k+'">Khôi phục</button></div></div></div>'}).join('')}
function bindFields(){
all('[data-tip]').forEach(b=>b.onclick=e=>{e.preventDefault();const a=b.closest('.item').querySelector('.explain');a.hidden=!a.hidden})
all('[data-restore]').forEach(b=>b.onclick=()=>{let k=b.dataset.restore;cfg[k]=structuredClone(info.cfg[k]);alignStyle(k);preset=-1;changed();const y=$('panel').scrollTop;switchTab(tab);$('panel').scrollTop=y})
all('[data-key]').forEach(el=>el.onchange=()=>{
let k=el.dataset.key,v=el.type==='checkbox'?(el.checked?'1':'0'):el.value
if(el.type==='number'&&(!el.checkValidity()||!v)){el.value=num(k);notice('Ngoài phạm vi','Nhập giá trị từ '+el.min+' đến '+el.max+' '+(units[k]||''));return}
if(String(read(k)).endsWith('%'))v+='%'
set(k,v);alignStyle(k);gapHint();updateHints();if(k==='support_threshold_angle')tint();preset=-1;el.parentElement.classList.add('changed')
if(k==='support_type'||k==='support_style'||k==='enable_support')switchTab(tab)
})}
const head=(s,i)=>'<h3>'+icon(i)+s+'</h3>'
let partsView=null,splitOptions,splitTarget=null,strategy='auto'
const partColors=['#129889','#e39341','#448dd2','#b26aca','#c95362','#769a3c','#887969']
function closeParts(){
 if(!partsView)return
 scene.remove(partsView)
 for(const p of partsView.children){p.geometry.dispose();p.material.dispose()}
 partsView=null;if(mesh)mesh.visible=true
 invoke('discard_parts').catch(()=>{})
 if(mesh){measure();look()}
}
// The split view shows one object alone, in the orientation it has on the plate.
function dropFocus(){
 if(!mesh)return
 scene.remove(mesh);mesh.geometry.dispose();mesh.material.dispose();mesh=null
}
async function splitObject(o){
 await task('Chuẩn bị tách mẫu…',async()=>{
  const raw=await invoke('focus_object',{index:o.index,rotation:o.rotation}),buf=raw instanceof ArrayBuffer?raw:Uint8Array.from(raw).buffer
  const [nv,ni]=new Uint32Array(buf,0,2),g=new T.BufferGeometry()
  g.setAttribute('position',new T.BufferAttribute(new Float32Array(buf,8,nv*3),3));g.setIndex(new T.BufferAttribute(new Uint32Array(buf,8+nv*12,ni),1))
  const flat=g.toNonIndexed();g.dispose();flat.computeVertexNormals()
  dropFocus();mesh=new T.Mesh(flat,new T.MeshStandardMaterial({color:0x9db2c2,roughness:.7,side:T.DoubleSide}));scene.add(mesh)
  splitTarget=o;layoutBoard.hide();bed.visible=false;measure();switchTab(5);look()
 })
}
function partsPanel(p){
 const size=modelSize.toArray(),big=Math.max(...size)
 const count=boot.mode==="--split3"?3:Math.max(2,Math.min(6,Math.ceil(big/246)))
 splitOptions??={axis:3,count,pins:2,diameter:4,depth:5,gap:.2,hex:true,bias:0,joint:'pin',magnets:1,magnetSize:'6x3',magnetD:6,magnetH:3,fit:.15,most:6}
 const o=splitOptions
 const field=(key,name,min,max,step,unit='mm')=>'<label class="field"><span>'+name+'</span><input type="number" required id="split-'+key+'" min="'+min+'" max="'+max+'" step="'+step+'" value="'+o[key]+'"><small>'+unit+'</small></label>'
 p.innerHTML='<div id="partGuide" class="note">Cạnh dài nhất '+big.toFixed(1)+' mm · '+(big>256?'Đề xuất '+count+' mảnh theo trục dài nhất.':'Mẫu vừa khổ A1 theo kích thước. Có thể tách để dễ in hoặc sơn.')+'</div>'+
 '<div id="partResults"></div><form id="partForm"><label class="field"><span>Kiểu tách</span><select id="strategy"><option value="auto">Theo hình dáng</option><option value="neck">Tại chỗ thắt</option><option value="person">Tượng người đứng</option><option value="linear">Theo trục</option></select></label><div id="shapeHint" class="note"></div><label class="field"><span>Trục tách</span><select id="split-axis"><option value="3">Tự động</option>'+size.map((v,i)=>'<option value="'+i+'">'+'XYZ'[i]+' · '+v.toFixed(1)+' mm</option>').join('')+'</select></label>'+
 field('count','Số mảnh',2,6,1,'')+field('most','Tối đa số mảnh',2,7,1,'')+'<label class="field"><span>Kiểu mối ghép</span><select id="split-joint"><option value="pin">Chốt</option><option value="both">Chốt + nam châm</option><option value="magnet">Chỉ nam châm</option></select></label>'+
 '<label class="field"><span>Dạng chốt</span><select id="split-hex"><option value="1">Chốt lục giác</option><option value="0">Chốt tròn</option></select></label>'+
 field('pins','Chốt mỗi mối',1,4,1,'')+field('diameter','Đường kính ngoài',2,12,.1)+field('depth','Chiều dài chốt',2,15,.1)+field('gap','Độ rơ mỗi bên',.05,.6,.01)+
 '<label class="field"><span>Nam châm tròn</span><select id="split-magnetSize">'+['5x2','6x2','6x3','8x2','8x3','10x3'].map(v=>'<option value="'+v+'">'+v.replace('x',' × ')+' mm</option>').join('')+'<option value="own">Cỡ khác…</option></select></label>'+
 field('magnetD','Đường kính nam châm',2,20,.1)+field('magnetH','Độ dày nam châm',1,10,.1)+field('magnets','Nam châm mỗi mối',1,4,1,'')+field('fit','Lỗ rộng hơn nam châm',0,.6,.01)+
 '<div id="magnetNote" class="note">Dán sao cho mặt có <b>1 khía</b> hướng cực N ra ngoài, mặt có <b>2 khía</b> hướng cực S ra ngoài. <button type="button" id="magnetTrial">Thêm miếng thử độ khít</button></div>'+
 '<label class="field"><span>Dịch mặt cắt</span><b id="biasText"></b></label><input id="split-bias" type="range" min="-20" max="20" value="'+Math.round(o.bias*100)+'">'+
 '<label class="field"><span>Giấu đường ghép theo nếp</span><input id="followSeam" type="checkbox" checked></label>'+
 '<label class="field"><span>Tự tìm hướng ít giá đỡ</span><input id="poseSearch" type="checkbox" checked></label>'+
 '<label class="field"><span>So sánh thêm cây mảnh</span><input id="leanStand" type="checkbox" checked></label>'+
 '<label class="field"><span>Thử giá ôm sát nếu thiếu đỡ</span><input id="autoStand" type="checkbox" checked></label>'+
 '<button class="primary" id="analyze" type="submit">'+icon('scissors')+' Phân tích và tách thử</button></form>'+
 '<small>Bộ tách thử các mặt cắt lân cận và kiểm tra phần nhựa quanh lỗ. In thử một mối ghép để hiệu chỉnh độ rơ. Tệp gốc được giữ nguyên.</small>'
 $('split-axis').value=o.axis;$('split-hex').value=+o.hex;$('split-joint').value=o.joint;$('split-magnetSize').value=o.magnetSize
 $('strategy').value=strategy
 function setMode(){
  strategy=$('strategy').value
  const neck=strategy==='neck',person=strategy==='person'||neck,linear=strategy==='linear'
  for(const id of ['split-axis','split-count','split-pins','biasText','followSeam']){
   const row=$(id).closest('label');row.style.display=person?'none':'flex'
   row.querySelector('input,select')?.toggleAttribute('disabled',person)
  }
  const joint=$('split-joint').value,pin=joint!=='magnet',magnet=joint!=='pin',own=$('split-magnetSize').value==='own'
  const rows={most:neck,hex:pin,pins:pin&&!person,diameter:pin,depth:pin,gap:pin,magnetSize:magnet,magnetD:magnet&&own,magnetH:magnet&&own,magnets:magnet&&!person,fit:magnet}
  for(const [id,on] of Object.entries(rows)){
   const el=$('split-'+id);el.closest('label').style.display=on?'flex':'none';el.toggleAttribute('disabled',!on)
  }
  $('magnetNote').hidden=!magnet
  if(!own){const [d,h]=$('split-magnetSize').value.split('x');$('split-magnetD').value=d;$('split-magnetH').value=h}
  $('split-bias').style.display=person?'none':'block'
  $('shapeHint').hidden=linear
  $('shapeHint').textContent=neck?'Tìm cổ, tay, đuôi hoặc chỗ nhỏ lại rồi cắt ngang đúng chỗ đó, theo mọi góc nghiêng. Mỗi mối tối đa 1 chốt và 1 nam châm; chỗ hẹp dùng chốt nhỏ hơn.':(person?'Đặt đứng, mặt hướng −Y. ':'Tự dò tượng đứng, rồi tới chỗ thắt. Nếu không nhận ra, dùng thông số theo trục bên dưới. ')+'Tượng dùng 1 chốt, 1 nam châm mỗi mối, tự giới hạn chiều dài chốt đế. Kiểm tra tay áo và vật cầm trước khi lưu.'
 }
 const text=['joint','magnetSize']
 function readForm(){for(const k in o){const v=$('split-'+k).value;o[k]=text.includes(k)?v:k==='hex'?!!+v:k==='bias'?v/100:+v}}
 setMode()
 $('magnetTrial').onclick=()=>{
  if(!$('split-magnetD').reportValidity()||!$('split-magnetH').reportValidity())return
  readForm();const size=[o.magnetD,o.magnetH]
  switchTab(6)
  layoutBoard.magnetTrial(size,'Thử nam châm '+size.map(v=>v.toLocaleString('vi')).join(' × ')+' mm')
 }
 $('biasText').textContent=$('split-bias').value+'%'
 $('partForm').oninput=()=>{
   setMode()
   closeParts();$('partResults').replaceChildren();$('partGuide').hidden=false
   $('biasText').textContent=$('split-bias').value+'%'
 }
 $('partForm').onsubmit=e=>{
  e.preventDefault()
  readForm()
  task('Dò nếp, so sánh hướng đặt và cắt thử từng mảnh…',async()=>{
   closeParts();$('partResults').replaceChildren();$('partGuide').hidden=false
   const r=await invoke('divide',{strategy,edit:state(),options:{...o,pins:o.joint==='magnet'?0:o.pins,magnets:o.joint==='pin'?0:o.magnets,magnet:[o.magnetD,o.magnetH],natural:$('followSeam').checked},auto:$('autoStand').checked,optimize:$('poseSearch').checked,light:$('leanStand').checked})
   partsView=new T.Group()
   try{
    for(const [index,[nv,ni]] of r.buffers.entries()){
     const raw=await invoke('piece',{index}),buf=raw instanceof ArrayBuffer?raw:Uint8Array.from(raw).buffer
     const g=new T.BufferGeometry()
     g.setAttribute('position',new T.BufferAttribute(new Float32Array(buf,0,nv*3),3))
     g.setIndex(new T.BufferAttribute(new Uint32Array(buf,nv*12,ni),1))
     const flat=g.toNonIndexed();g.dispose();flat.computeVertexNormals()
     const part=new T.Mesh(flat,new T.MeshStandardMaterial({color:partColors[index],side:T.DoubleSide,roughness:.7}))
     partsView.add(part)
    }
   }catch(err){closeParts();throw err}
   scene.add(partsView);mesh.visible=false
   const ax='XYZ'[r.axis],label=i=>r.names?.[i]||'Mảnh '+(i+1)
   const result=$('partResults')
   const errors=r.checks.map((c,i)=>c.errors.length||c.floating.length?label(i)+' · '+(c.floating.length?'thiếu đỡ ở lớp '+c.floating.slice(0,6).join(', '):'lớp hở hoặc trống '+c.errors.slice(0,5).join(', ')):'').filter(Boolean)
   const plain=r.joints.filter(j=>j.plain).map(j=>j.name),need=2*r.joints.reduce((n,j)=>n+(j.magnets?.length||0),0)
   if(plain.length)errors.push('Không đủ chỗ cho nam châm, chỉ dùng chốt: '+plain.join(', ')+'. Thử nam châm nhỏ hơn hoặc kiểu Chỉ nam châm.')
   const strands=r.joints.filter(j=>j.strands).map(j=>j.name)
   if(strands.length)errors.push('Có sợi mảnh như tóc bị cắt ngang, cần dán khi ghép: '+strands.join(', '))
   const unsteady=r.checks.map((c,i)=>c.unsteady&&label(i)).filter(Boolean)
   if(unsteady.length)errors.push('Không có mặt đặt vững, phải dựa vào giá đỡ: '+unsteady.join(', ')+'. Xem lại hướng đặt trước khi in.')
   $('partGuide').hidden=true
   const fmt=mm=>(mm/1000).toLocaleString('vi',{maximumFractionDigits:1})+' m'
   const original=r.checks.every(c=>c.reference!=null)?r.checks.reduce((a,c)=>a+c.reference,0):null
   const total=r.checks.reduce((a,c)=>a+c.support,0)
   const saved=original>total?Math.round(100*(1-total/original)):0
   const heights=r.joints.map(j=>j.name?j.name+(j.pins.length?' · chốt '+(j.diameter?j.diameter.toLocaleString('vi')+' × ':'')+j.depth.toLocaleString('vi')+' mm':'')+(j.magnets?.length?' · nam châm':'')+(j.grip?' · theo rãnh tay':''):j.height.toFixed(1)+' mm · '+(j.rise>0?'theo nếp':'phẳng')).join('<br>')
   result.innerHTML=(r.method?'<div class="note">'+r.method+'</div>':'')+'<button id="toBoard" class="primary">Đưa '+r.sizes.length+' mảnh lên bàn PEI →</button><div class="partTotal"><span>Đường giá đỡ</span><b>'+(original!=null&&saved>0?fmt(original)+' → ':'')+fmt(total)+'</b>'+(saved>0?'<strong>−'+saved+'%</strong>':'')+'</div>'+
    '<label class="field"><span>Tách rời để xem</span><output id="apartText"></output></label><input type="range" id="apart" min="0" max="60" value="30">'+
    '<div id="partList">'+r.sizes.map((s,i)=>'<div class="partRow"><i style="background:'+partColors[i]+'"></i>'+label(i)+'<small>'+r.checks[i].layers+' lớp · '+(r.checks[i].support/1000).toFixed(1)+' m đỡ</small></div>').join('')+'</div>'+
    '<details id="jointInfo"><summary>Đường ghép · '+(!r.joints.length?'Giữ nguyên khối':r.names?'tối đa 1 bộ/mối':ax+' · '+[o.joint!=='magnet'&&o.pins+' chốt',o.joint!=='pin'&&o.magnets+' nam châm'].filter(Boolean).join(' + ')+'/mối')+'</summary><small>'+heights+'<br>'+(r.names?'':'Cao độ tính từ đầu trục. ')+'Mức giảm so với cùng mặt cắt, hướng ban đầu và giá đỡ trong tệp.</small></details>'+
    (need?'<div class="note">Cần '+need+' nam châm '+[o.magnetD,o.magnetH].map(v=>v.toLocaleString('vi')).join(' × ')+' mm. Mặt 1 khía hướng cực N ra ngoài, mặt 2 khía hướng cực S ra ngoài.</div>':'')+
    (errors.length?'<div class="note warn">'+errors.join('<br>')+'</div>':'')+
    '<div class="row"><button id="saveParts">Lưu từng mảnh</button><button id="cancelParts">Bỏ kết quả</button></div>'
   const room=$('apart')
   function spread(reset){
    const gap=+room.value
    $('apartText').textContent=gap+' mm';box=new T.Box3()
    partsView.children.forEach((piece,i)=>{
     piece.position.set(0,0,0)
     if(r.directions)piece.position.fromArray(r.directions[i]).multiplyScalar(gap);else piece.position.setComponent(r.axis,(i-(r.sizes.length-1)/2)*gap)
     piece.updateMatrixWorld(true);box.expandByObject(piece,true)
    })
    modelSize=box.getSize(new T.Vector3())
    if(reset)look(r.names?'front':'iso');else resize()
   }
   room.oninput=()=>spread(false)
   // Pieces were checked with these supports, so the plate starts with the same ones.
   function matchSupport(){
    if(need)set('bridge_no_support',1)
    if(!r.checks.some(c=>c.support>0))return
    const style=r.checks.some(c=>c.style==='snug')?{support_type:'normal(auto)',support_style:'snug',support_threshold_angle:50,support_critical_regions_only:0,support_expansion:0}:r.checks.some(c=>c.style==='slim')?{support_type:'tree(auto)',support_style:'tree_slim',tree_support_branch_distance:5.5}:{}
    for(const [k,v] of Object.entries({enable_support:1,...style}))set(k,v)
   }
   $('toBoard').onclick=()=>task('Xếp các mảnh lên bàn…',async()=>{
    const target=splitTarget,names=await invoke('place_parts')
    matchSupport();closeParts();dropFocus();splitTarget=null
    await layoutBoard.replace(target,names);switchTab(6);layoutBoard.show()
    status('Đã xếp '+names.length+' mảnh · Ctrl + Z để lấy lại mẫu nguyên khối')
   })
   $('cancelParts').onclick=()=>{closeParts();$('partResults').replaceChildren();$('partGuide').hidden=false}
   $('saveParts').onclick=()=>task('Lưu các mảnh 3MF…',async()=>{
    const files=await invoke('save_parts');if(files)status('Đã lưu '+files.length+' mảnh trong '+files[0].slice(0,files[0].lastIndexOf('/')))
   })
   spread(true);p.scrollTop=0;status('Kiểm tra đường ghép, rồi đưa các mảnh lên bàn PEI')
  })
 }
}

let layoutBoard=null
const onBoard=()=>!!layoutBoard&&tab!==5
// In the live view the old paths stay on screen until the new ones are ready.
function clearBoardReport(){edition++;if(liveOn)stale=true;else{report=null;clearFilm()}buttons()}

// Live preview: while a settings tab is open the plate is sliced again after every change.
const liveTabs=[0,3,4]
let live=true,liveOn=false,stale=false,edition=0,timer=0,running=null
const wantLive=()=>live&&!!info&&!!layoutBoard&&liveTabs.includes(tab)
function chip(text,failed=false){
 $('chip').hidden=!text;$('chip').classList.toggle('warn',failed)
 if(text)$('chip').innerHTML=(failed?'':'<div class="spinner"></div>')+'<span>'+esc(text)+'</span>'
}
function queueLive(wait=350){clearTimeout(timer);chip('Đang cập nhật đường in…');timer=setTimeout(refreshLive,wait)}
function liveTab(){
 if(!wantLive()||timer||running)return
 if(!report||stale)queueLive(0);else if(!liveOn)layers(layerNum,true)
}
async function cut(){
 const number=layoutBoard.number,r=await invoke('slice',{edit:state(),objects:layoutBoard.values()})
 r.plate=number;return r
}
async function refreshLive(){
 timer=0
 if(!wantLive()||mode||review&&!liveOn)return chip()
 if(busy||running)return queueLive(150)
 const mine=edition
 let failed='',next,buf
 running=(async()=>{
  try{next=await cut();if(mine===edition)buf=await invoke('paths')}catch(e){failed=String(e)}
  if(mine!==edition)return
  if(!next){buttons();return}
  // Keep looking at the same height.
  const z=report&&layerNum<report.count?report.z[layerNum-1]:Infinity
  dropFilm();report=next;stale=false
  layerNum=Math.min(next.count,next.z.filter(v=>v<z-.001).length+1)
  if(buf)try{prepareFilm(buf)}catch(e){dropFilm();failed=String(e)}
 })()
 await running;running=null
 if(mine!==edition)return wantLive()?queueLive(0):chip()
 chip(failed,!!failed);buttons()
 if(!pathMesh){if(liveOn)leave();return}
 if(failed||!wantLive()||busy||mode||review&&!liveOn)return
 await layers(layerNum,true)
 status(report.estimate[0].toFixed(1)+' g · '+report.count+' lớp · '+report.changes+' lần đổi khe · giá đỡ '+(report.support/1000).toFixed(1)+' m'+(report.warning?' · '+report.warning:''))
}
function saveBoard(){
 return task('Lưu tấm đã chọn…',async()=>{
  const file=await invoke('save_layout',{objects:layoutBoard.values(),number:layoutBoard.number,edit:state()})
  if(file){dirty=false;layoutBoard.saved();status('Đã lưu '+file)}
 })
}
// Always in reach: quality and supports, without opening the settings.
function quick(){
 if(!info)return
 const h=num('layer_height')
 const steps=[[.12,'Mịn'],[.16,'Chuẩn'],[.2,'Nhanh']]
 $('quick').innerHTML='<select id="quickHeight" aria-label="Chiều cao lớp">'+(steps.some(v=>v[0]===h)?'':'<option selected value="'+h+'">'+h.toLocaleString('vi')+' mm</option>')+steps.map(([v,n])=>'<option value="'+v+'" '+(h===v?'selected':'')+'>'+v.toFixed(2).replace('.',',')+' mm · '+n+'</option>').join('')+'</select><label><input type="checkbox" id="quickSupport" '+(num('enable_support')?'checked':'')+'>Giá đỡ tự động</label>'
 $('quickHeight').onchange=e=>{set('layer_height',e.target.value);switchTab(tab)}
 $('quickSupport').onchange=e=>{set('enable_support',e.target.checked?1:0);if(e.target.checked&&read('support_style')==='default')cfg.support_type='tree(auto)';switchTab(tab)}
}

let category=0,settingFilter="live",settingQuery=""
function switchTab(i){
if((review||mode)&&!(liveOn&&live&&liveTabs.includes(i)))leave()
if(tab===5&&i===5&&partsView)return
if(tab===5&&i!==5){closeParts();dropFocus();splitTarget=null;tab=i;layoutBoard?.show()}
const previous=tab;tab=i
if(i!==6&&i!==7&&previous===6)layoutBoard?.setTool('select')
if(info&&(i===3||previous===3))tint()
if(wantLive())setTimeout(liveTab,0);else chip()
markTab(i);quick();buttons()
$('stage').classList.toggle('split',i===5)
$('panel').scrollTop=0
$('help').hidden=!!info&&!tabs[i][2]||i===7;$('help').innerHTML='<div class="row"><h2>'+tabs[i][2]+'</h2><div class="grow"></div>'+(info&&liveTabs.includes(i)?'<label class="row" title="Tự cắt lại mỗi khi đổi thông số"><input type="checkbox" id="liveToggle" '+(live?'checked':'')+'>Xem trực tiếp</label>':'')+(i===0?'<button id="reset" title="Đặt lại thông số">'+icon('undo-2')+'</button>':'')+'</div>'
if($('liveToggle'))$('liveToggle').onchange=e=>{live=e.target.checked;clearTimeout(timer);timer=0;if(live)liveTab();else{chip();if(liveOn)leave()}}
device.badge($('machine'),cfg)
let p=$('panel')
if(i===7){device.panel(p);icons();return}
if(!info){$('help').hidden=false;$('help').innerHTML='<h2>Chưa có mô hình</h2>';p.innerHTML='<p>Mở một tệp để xem thuộc tính và thông số in.</p>';return}
if(i===0){
p.innerHTML=fields('layer_height initial_layer_print_height line_width')+'<hr>'+head('Thành và ruột','shell')+fields('wall_loops sparse_infill_density sparse_infill_pattern top_shell_layers bottom_shell_layers')+'<hr>'+head('Tốc độ','wind')+fields('initial_layer_speed outer_wall_speed inner_wall_speed')+'<hr>'+head('Nhiệt độ · Khe 1','printer')+fields('nozzle_temperature textured_plate_temp')
$('reset').onclick=()=>notice('Đặt lại thông số?','Giữ nguyên hướng và các nét tô.','Đặt lại',()=>{cfg=structuredClone(info.cfg);preset=-1;changed();switchTab(0)})
}
if(i===3){
const {area,flat}=projected();info.risk=area
const flatRate=flat/Math.max(1,area)
const tree=read('support_type').startsWith('tree'), style=read('support_style')
const group=(name,keys,open=false)=>'<details '+(open?'open':'')+'><summary>'+name+'</summary>'+fields(keys)+'</details>'
const suggested=flatRate>.7?'snug':flatRate>.22&&flat>25?'tree_hybrid':layoutBoard.tallest()>150?'tree_strong':'tree_organic'
const reason=suggested==='snug'?'Nhiều đáy phẳng':suggested==='tree_hybrid'?'Có cả đáy phẳng và mặt cong':suggested==='tree_strong'?'Mẫu cao trên 150 mm':'Nhiều mặt cong'
const profiles=[['Dễ tháo','Cây hữu cơ · 1 lớp'],['Mịn mặt đáy','Ôm sát · 3 lớp'],['Ít hao nhựa','Cây mảnh · 1 lớp'],['Chắc chắn','Cây chắc · 2 lớp']]
p.innerHTML=fields('enable_support')+'<div class="note">'+(info.risk<1?'Ít mặt nhô dưới 45°':'Mặt nhô dưới 45° ≈ '+Math.round(info.risk).toLocaleString('vi')+' mm². '+reason+'. <button id="applyShape" class="inline">Dùng '+shapes.find(x=>x[0]===suggested)[1].toLowerCase()+' ↗</button>')+' <button class="inline" id="underside">Xem mặt dưới ↗</button></div><div class="presets">'+profiles.map(([name,desc],j)=>'<button data-preset="'+j+'" class="card '+(j===preset?'on':'')+'"><b>'+name+'</b><small>'+desc+'</small></button>').join('')+'</div>'+
(num('enable_support')?fields('support_type support_style')+'<p class="explainStyle">'+(shapes.find(x=>x[0]===style)?.[2]||'Chọn kiểu dáng phù hợp với mẫu.')+'</p><div class="note" id="gapHint"></div><button class="primary" id="checkSupport">'+(live?'Ẩn / hiện mẫu để xem giá đỡ':'Cắt và xem riêng giá đỡ')+'</button>'+
group('Mặt tiếp xúc · dễ tháo','support_top_z_distance support_object_xy_distance support_interface_top_layers support_interface_spacing support_interface_pattern support_interface_loop_pattern support_interface_filament',true)+
group('Vùng cần đỡ','support_threshold_angle support_on_build_plate_only support_critical_regions_only support_remove_small_overhang bridge_no_support enforce_support_layers',true)+
(tree?group('Thân và nhánh cây','tree_support_branch_angle tree_support_branch_distance tree_support_branch_diameter tree_support_tip_diameter tree_support_branch_diameter_angle tree_support_wall_count',true):group('Độ rộng chân đỡ','support_expansion',true))+
group('Khe hở với mẫu','support_bottom_z_distance support_object_first_layer_gap',true)+
group('Tiếp xúc dưới','support_interface_bottom_layers support_bottom_interface_spacing')+
group('Cấu trúc và mật độ','support_base_pattern support_base_pattern_spacing support_angle support_line_width')+
group('Tốc độ và khe nhựa','support_speed support_interface_speed support_filament')
:'<p>Chọn cấu hình phía trên để bật giá đỡ và hiện các nhóm tinh chỉnh.</p>')
if($('applyShape'))$('applyShape').onclick=()=>{set('enable_support',1);set('support_style',suggested);alignStyle('support_style');preset=-1;switchTab(3)}
$('underside').onclick=()=>look('bottom')
if($('checkSupport'))$('checkSupport').onclick=async()=>{if(liveOn){const on=!shown[0];shown.fill(on,0,4);return seek(cursor,layerNum)}
await slice();if(!report)return;supportView="support";await movie()}
gapHint()
all('[data-preset]').forEach(e=>e.onclick=()=>{
 preset=+e.dataset.preset
 const [shape,angle,gap,xy,layers,spacing,pitch,pattern]=[
 ['tree_organic',40,1,.45,1,.42,4,'rectilinear'],['snug',50,1,.3,3,.12,3,'rectilinear_interlaced'],
 ['tree_slim',35,1,.5,1,.55,6,'rectilinear'],['tree_strong',50,1,.35,2,.3,3,'rectilinear_interlaced']][preset]
 for(const [k,v] of Object.entries({enable_support:1,support_style:shape,support_threshold_angle:angle,support_top_z_distance:gap*num('layer_height'),support_object_xy_distance:xy,support_interface_top_layers:layers,support_interface_spacing:spacing,support_interface_pattern:pattern,support_interface_loop_pattern:0,tree_support_branch_distance:pitch,support_base_pattern:'rectilinear',support_base_pattern_spacing:[2.5,2,3.5,1.8][preset],support_expansion:0}))set(k,v)
 alignStyle('support_style');switchTab(3)
})
}
if(i===6){layoutBoard.panel();icons();return}
if(i===5)partsPanel(p)
if(i===4){
const keys=Object.keys({...boot.labels,...cfg}).filter(k=>!k.startsWith('vig_'))
$('help').innerHTML+='<div class="search">'+icon('search')+'<input type="search" id="query" placeholder="Tìm thông số, ví dụ nhiệt độ…"></div><div class="seg"><button class="on" id="live">Đang dùng</button><button id="all">Tất cả</button><button id="edited">Đã sửa</button></div><div id="category" role="tablist"></div><p id="count"></p>'
const groups=['Chất lượng','Độ bền','Tốc độ','Giá đỡ','Vật liệu','Làm mát','Máy in','Khác','Mọi nhóm']
const group=k=>/support|raft/.test(k)?3:/cool|fan|ventilat/.test(k)?5:/speed|accel|travel|jerk|slowdown|velocity/.test(k)?2:/filament|flush|purge|ams|temp|flow_ratio|volumetric/.test(k)?4:/machine|printer|gcode|nozzle|bed|extruder|printable/.test(k)?6:/shell|infill|wall_loops|extra_wall|thickness/.test(k)?1:/layer|wall|surface|line_width|seam|ironing|resolution|precision|bridge|fuzzy|slicing|compensation/.test(k)?0:7
$('category').innerHTML=groups.map((name,id)=>'<button role="tab" aria-selected="'+(category===id)+'">'+name+'</button>').join('')
let filter=settingFilter
$('query').value=settingQuery
$('live').classList.remove('on');$(filter).classList.add('on')
const fold=s=>s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g,'').replaceAll('đ','d')
const edited=k=>JSON.stringify(cfg[k])!==JSON.stringify(info.cfg[k])
function render(){
 settingQuery=$('query').value;const q=fold(settingQuery);settingFilter=filter
 const list=keys.filter(k=>(category===8||group(k)===category)&&fold(k+' '+boot.labels[k]+' '+(titles[k]||'')).includes(q)&&(filter==='all'||(filter==='live'?used.has(k):edited(k))))
 list.sort((a,b)=>group(a)-group(b))
 $('count').textContent=list.length+' mục'+(filter==='live'?' · Bộ cắt và xuất G-code':' · Mục xám chỉ lưu trong dự án')
 p.replaceChildren();p.scrollTop=0
 if(!list.length)p.innerHTML='<p>Không có mục phù hợp. Thử chọn Tất cả hoặc đổi nhóm.</p>'
 if(category===3){let quick=document.createElement('button');quick.className='card';quick.textContent='Gợi ý và xem trước giá đỡ →';quick.onclick=()=>switchTab(3);p.prepend(quick)}
 let last=-1
 for(const k of list){
  if(category===8&&last!==group(k)){last=group(k);const h=document.createElement('h3');h.textContent=groups[last];p.append(h)}
  const card=document.createElement('div');p.append(card)
  const name=boot.labels[k]||k
  const refresh=()=>{
   card.className='advanced'+(used.has(k)?'':' stored')
   card.innerHTML='<div class="row"><b title="'+esc(k)+'">'+esc(name)+'</b><div class="grow"></div><button class="inline resetOne" title="Khôi phục giá trị ban đầu">Đặt lại</button></div>'+(used.has(k)?'':'<small>Chỉ lưu trong dự án</small>')
   const reset=card.querySelector('button')
   reset.hidden=!edited(k)
   const save=v=>{
    cfg[k]=v;alignStyle(k);changed();updateHints();reset.hidden=!edited(k);preset=-1
    if(k==='filament_colour'&&Array.isArray(v)){v.slice(0,4).forEach((s,i)=>{if(/^#[0-9a-f]{6}/i.test(s))colors[i]=s.slice(0,7)});tint()}
    if(k==='support_type'||k==='support_style')render()
   }
   reset.onclick=()=>{save(structuredClone(info.cfg[k]));if(filter==='edited')render();else refresh()}
   editSetting(card,k,cfg[k],{name,choices:options[k],bounds:bounds[k],unit:units[k]},save)
   if(guide[k]||used.has(k)){const hint=document.createElement('small');hint.dataset.impact=k;hint.textContent=effect(k);card.append(hint)}
  }
  refresh()
 }
}
function choose(id){category=id;all('#category button').forEach((b,i)=>b.setAttribute('aria-selected',String(i===id)));render()}
all('#category button').forEach((b,i)=>{b.onclick=()=>choose(i);b.onkeydown=e=>{let d={ArrowLeft:-1,ArrowRight:1,ArrowUp:-3,ArrowDown:3}[e.key];if(d){e.preventDefault();const n=(i+d+9)%9;choose(n);all('#category button')[n].focus()}}})
$('query').oninput=()=>choose($('query').value?8:category);for(let id of ['all','live','edited'])$(id).onclick=()=>{$(filter).classList.remove('on');filter=id;$(id).classList.add('on');render()};render()
}
bindFields();icons()}
let review=false,pathMesh,nozzle,packed,cumulative,cursor=0,frame=0,playing=false,prior=0,rate=1,supportView='all',follow=true
// The same 3D paths serve two tabs: `film` plays them back, otherwise layers are cut open.
let film=false,alone=false,extent=null
const visual={film:'ams',layers:'kind'},shown=Array(6).fill(true)
const kindNames=['Thành ngoài','Thành trong','Ruột','Mặt đặc','Giá đỡ','Mặt tiếp xúc']
function clearFilm(){dropFilm();review=false;alone=false;shown.fill(true)}
function dropFilm(){
pauseFilm()
if(pathMesh){scene.remove(pathMesh,nozzle);for(const o of pathMesh.children)o.geometry.dispose();pathMesh.material.dispose();nozzle.geometry.dispose();nozzle.material.dispose()}
pathMesh=nozzle=packed=cumulative=extent=null;cursor=0
}
function prepareFilm(buf){
packed=new Uint16Array(buf instanceof ArrayBuffer?buf:Uint8Array.from(buf).buffer)
const count=packed.length/8;report.contacts=0;report.lengths=Array(6).fill(0)
let low=[65535,65535],high=[0,0]
if(count!==report.offsets.at(-1))throw Error('Dữ liệu xem trước chưa đầy đủ')
cumulative=new Float64Array(count+1)
for(let j=0;j<count;j++){let i=j*8;const kind=packed[i+7]&7,long=Math.max(.001,Math.hypot(packed[i]-packed[i+2],packed[i+1]-packed[i+3])*.01)
if(kind===5)report.contacts++;report.lengths[kind]+=long;cumulative[j+1]=cumulative[j]+long
for(let k=0;k<2;k++){low[k]=Math.min(low[k],packed[i+k],packed[i+k+2]);high[k]=Math.max(high[k],packed[i+k],packed[i+k+2])}}
extent=new T.Box3(new T.Vector3(low[0]*.01,low[1]*.01,0),new T.Vector3(high[0]*.01,high[1]*.01,report.z.at(-1)))
const g=new T.InstancedBufferGeometry()
g.setAttribute('position',new T.Float32BufferAttribute([0,-1,0,1,-1,0,1,1,0,0,1,0,0,-1,1,1,-1,1,1,1,1,0,1,1],3))
g.setIndex([4,5,6,4,6,7,0,1,5,0,5,4,3,7,6,3,6,2,0,4,7,0,7,3,1,2,6,1,6,5,0,3,2,0,2,1])
const material=new T.ShaderMaterial({
uniforms:{palette:{value:[...lineCols,...colors].map(s=>new T.Color(s))},painted:{value:true},shown:{value:[1,1,1,1,1,1]},currentZ:{value:0},fromZ:{value:0},fade:{value:false}},
vertexShader:`
attribute vec4 ends; attribute vec4 data1;
uniform vec3 palette[10];uniform bool painted;uniform float shown[6];uniform float currentZ;uniform float fromZ;uniform bool fade;
varying vec3 tint;varying vec3 wp;varying float depthRatio;
void main(){
 int kind=int(mod(data1.w,8.));int tool=int(data1.w/8.);
 float z=data1.x*.01;
 if(shown[kind]<.5||z<fromZ){gl_Position=vec4(2.,2.,2.,1.);return;}
 vec2 a=ends.xy*.01,b=ends.zw*.01;
 vec2 axis=(b-a)/max(length(b-a),.0001);
 float width=data1.z*.01;
 vec2 p=mix(a,b,position.x)+axis*(position.x-.5)*width*.38+vec2(-axis.y,axis.x)*position.y*width*.5;
 wp=vec3(p,z-(1.-position.z)*data1.y*.0098);
 depthRatio=position.z;
 tint=palette[(painted&&kind<4)?6+tool:kind];
 if(kind>=4&&painted)tint=mix(tint,vec3(.31,.42,.56),.4);
 if(fade){if(z<currentZ-.006)tint=mix(tint,vec3(.5,.54,.58),.22);}
 else if(currentZ>0.&&abs(z-currentZ)<.006)tint=mix(tint,vec3(.18,.94,.63),.45);
 gl_Position=projectionMatrix*modelViewMatrix*vec4(wp,1.);
}`,
fragmentShader:`
varying vec3 tint;varying vec3 wp;varying float depthRatio;
void main(){
 vec3 n=normalize(cross(dFdx(wp),dFdy(wp)));
 float strength=.36+.62*max(0.,dot(n,normalize(vec3(-.5,-.75,.6))))+.1*n.z;
 float ridge=mix(.83,1.,smoothstep(.0,.3,depthRatio));
 gl_FragColor=vec4((tint*strength+.008)*ridge,1.);
 #include <colorspace_fragment>
}`})
// Keep individual GPU submissions small. Cull whole batches when zoomed in.
pathMesh=new T.Group();pathMesh.material=material
for(let first=0;first<count;first+=32768){
 const end=Math.min(count,first+32768)
 const shape=data=>{
  const part=g.clone(),attrs=new T.InstancedInterleavedBuffer(data,8)
  part.setAttribute('ends',new T.InterleavedBufferAttribute(attrs,4,0))
  part.setAttribute('data1',new T.InterleavedBufferAttribute(attrs,4,4))
  part.instanceCount=data.length/8;return part
 }
 const part=shape(packed.subarray(first*8,end*8))
 const bounds=new T.Box3(),v=new T.Vector3()
 for(let j=first*8;j<end*8;j+=8){
   bounds.expandByPoint(v.set(packed[j],packed[j+1],packed[j+4]))
   bounds.expandByPoint(v.set(packed[j+2],packed[j+3],packed[j+4]-packed[j+5]))
 }
 part.boundingSphere=bounds.getBoundingSphere(new T.Sphere())
 part.boundingSphere.center.multiplyScalar(.01);part.boundingSphere.radius=part.boundingSphere.radius*.01+5
 // The same lines without inner walls and infill, for parts deep below the cut.
 let n=0;const skin=new Uint16Array((end-first)*8)
 for(let j=first*8;j<end*8;j+=8){const k=packed[j+7]&7;if(k!==1&&k!==2){skin.set(packed.subarray(j,j+8),n);n+=8}}
 const shell=new T.Mesh(shape(skin.slice(0,n)),material);shell.geometry.boundingSphere=part.boundingSphere;shell.visible=false
 const batch=new T.Mesh(part,material)
 batch.userData={first,end,shell,top:packed[end*8-4]*.01};pathMesh.add(batch,shell)
}
scene.add(pathMesh);pathMesh.visible=false
nozzle=new T.Mesh(new T.ConeGeometry(Math.max(1,modelSize.length()*.012),Math.max(4,modelSize.length()*.05),16),new T.MeshStandardMaterial({color:0xf79825,roughness:.38}))
nozzle.rotation.x=-Math.PI/2;nozzle.visible=false;scene.add(nozzle)
}
function pauseFilm(){cancelAnimationFrame(frame);playing=0;prior=0;if($('play'))$('play').textContent=film?'▶ Phát':'▲ In lên';if($('undoPrint'))$('undoPrint').textContent='▼ Lùi xuống'}
function seek(end,specLayer){
if(!review||!packed)return
const r=report
cursor=Math.min(packed.length/8,Math.max(0,Math.round(end)))
layerNum=specLayer??Math.max(1,r.offsets.findIndex(n=>n>=cursor))
// Infill more than 12 mm below the cut is hidden by the walls and layers above it.
const deep=(film?supportView==='all'||supportView==='model':shown[0]&&shown[3]&&!alone)&&num('top_shell_layers')>0&&num('sparse_infill_density')>0?r.z[layerNum-1]-12:-1
for(const batch of pathMesh.children){
 const {first,end,shell,top}=batch.userData
 if(!shell)continue
 batch.visible=cursor>first&&!(!film&&alone&&end<=r.offsets[layerNum-1])
 batch.geometry.instanceCount=Math.max(0,Math.min(cursor,end)-first)
 shell.visible=batch.visible&&cursor>=end&&top<deep;if(shell.visible)batch.visible=false
}
let u=pathMesh.material.uniforms
u.currentZ.value=cursor===packed.length/8?0:r.z[layerNum-1]
u.fade.value=!film;u.fromZ.value=!film&&alone?r.z[layerNum-1]-.006:0
u.painted.value=visual[film?'film':'layers']==='ams'
const only={all:[0,1,2,3,4,5],model:[0,1,2,3],support:[4,5],contact:[5]}[supportView]
u.shown.value=shown.map((on,k)=>+(film?only.includes(k):on))
nozzle.visible=cursor>0&&(film?cursor<packed.length/8&&follow:cursor<r.offsets[layerNum])
if(nozzle.visible){let i=(cursor-1)*8;nozzle.position.set(packed[i+2]/100,packed[i+3]/100,packed[i+4]/100+nozzle.geometry.parameters.height/2).add(pathMesh.position)}
$('range').value=$('number').value=layerNum
$('range').style.setProperty('--at',(r.count>1?(layerNum-1)/(r.count-1):1));$('range').ariaValueNow=layerNum
$('z').textContent='Z '+r.z[layerNum-1].toFixed(2)+' mm'
if(!film){
$('move').value=cursor
$('lineInfo').textContent='Lớp '+layerNum+' / '+r.count
draw();return}
$('progress').value=cursor
$('percent').textContent=(100*cumulative[cursor]/cumulative.at(-1)).toFixed(1)+'%'
$('lineInfo').textContent=cursor.toLocaleString('vi')+' / '+(packed.length/8).toLocaleString('vi')+' đoạn'
draw()}
// `way` 1 prints upwards, -1 takes the print apart again.
function playFilm(way=1){
if(playing){const same=playing===way;pauseFilm();if(same)return}
if(way>0&&cursor>=packed.length/8)seek(0)
if(way<0&&!cursor)seek(packed.length/8)
playing=way;$(way>0?'play':'undoPrint').textContent='Ⅱ Dừng'
function advance(t){
if(!playing)return
if(prior&&t-prior<50){frame=requestAnimationFrame(advance);return}
const dt=prior?Math.min(250,t-prior):16;prior=t
const target=cumulative[cursor]+way*dt*rate*cumulative.at(-1)/(film?60000:20000)
let i=cursor+way;while(i>0&&i<packed.length/8&&(cumulative[i]-target)*way<0)i+=way
seek(i)
if(way>0?cursor>=packed.length/8:cursor<=0)pauseFilm();else frame=requestAnimationFrame(advance)}
frame=requestAnimationFrame(advance)}
function reportPanel(){
$('panel').scrollTop=0
buttons()
markTab(-1)
$('help').hidden=false;$('help').innerHTML='<h2>'+(film&&review?'Mô phỏng bản in':'Xem lớp')+'</h2>'
let r=report
if(r.plate)$('help').querySelector('h2').textContent+=' · PEI '+r.plate
$('panel').innerHTML=(review&&film?'':'<div class="seg"><button id="solid" class="'+(review?'on':'')+'">3D</button><button id="plane" class="'+(review?'':'on')+'">Mặt cắt 2D</button></div>')+(review&&!film?'':'<div class="note">'+(review?'Dựng từ từng đường đùn. Tốc độ phát theo chiều dài, không tính thời gian nung và đổi màu.':'Kéo thanh lớp hoặc dùng phím ↑ ↓. Khung nhìn tự căn theo các đường đang hiện.')+'</div>')+
(review&&!film?layerOptions():review?'<div class="seg" id="visual"><button id="mat">Màu AMS</button><button id="kind">Loại đường</button></div><div class="field"><span>Hiển thị</span><select id="filter"><option value="all">Mẫu và giá đỡ</option><option value="model">Chỉ thành phẩm</option><option value="support">Chỉ giá đỡ</option><option value="contact" '+(r.contacts?'':'disabled')+'>Chỉ mặt tiếp xúc</option></select></div><label class="field"><span>Hiện đầu phun</span><input type="checkbox" id="follow"></label><button id="finish" class="card">Xem thành phẩm hoàn tất →</button>':'<div id="layerInfo" class="note"></div>')+
head('Tổng quan','layers-3')+[['Số lớp',r.count],['Chiều cao',r.z.at(-1).toFixed(2)+' mm'],['Số lần đổi khe',r.changes],['Nhựa dự kiến',r.estimate[0].toFixed(1)+' g'],['Trong đó xả màu',r.estimate[1].toFixed(1)+' g'],['Đường giá đỡ',(r.support/1000).toFixed(1)+' m']].map(([a,b])=>'<div class="field"><span>'+a+'</span><b>'+b+'</b></div>').join('')+
(r.warning?'<div class="note warn">'+esc(r.warning)+'</div>':'')+(r.issues.length?'<button id="jump">Xem lớp có cảnh báo</button>':'')+'<button id="editAgain" class="card">← Quay lại điều chỉnh</button>'
$('editAgain').onclick=()=>show(false)
if($('jump'))$('jump').onclick=()=>jump(r.issues[0])
if(!review||!film){$('solid').onclick=()=>review||layers(layerNum);$('plane').onclick=()=>review&&show(true);if(review)bindLayers();return}
function selectColor(c){visual.film=c;$('mat').classList.toggle('on',c==='ams');$('kind').classList.toggle('on',c!=='ams');seek(cursor)}
$('filter').value=supportView;$('filter').onchange=e=>{supportView=e.target.value;seek(cursor);if(supportView==='contact')status(r.contacts.toLocaleString('vi')+' đoạn tiếp xúc trong toàn bộ bản in. Kéo đến cuối để xem tất cả.');if(supportView==='support'&&!r.support)status('Không có giá đỡ. Bật giá đỡ và cắt lại.')}
$('mat').onclick=()=>selectColor('ams');$('kind').onclick=()=>selectColor('kind')
$('mat').classList.toggle('on',visual.film==='ams');$('kind').classList.toggle('on',visual.film!=='ams')
$('finish').onclick=()=>{pauseFilm();$('filter').value=supportView='model';selectColor('ams');seek(packed.length/8,r.count)}
$('follow').checked=follow;$('follow').onchange=e=>{follow=e.target.checked;seek(cursor)}
}
// Colours, one switch per kind of path, and the single-layer view.
function layerOptions(){
 const ams=visual.layers==='ams'
 return '<div class="seg"><button id="kind" class="'+(ams?'':'on')+'">Loại đường</button><button id="mat" class="'+(ams?'on':'')+'">Màu AMS</button></div><div class="kinds">'+
 kindNames.map((name,k)=>'<label class="field"><span><input type="checkbox" data-kind="'+k+'" '+(shown[k]?'checked':'')+(report.lengths[k]?'':' disabled')+'><i style="background:'+(ams&&k<4?'none':lineCols[k])+'"></i>'+name+'</span><b>'+(report.lengths[k]/1000).toLocaleString('vi',{maximumFractionDigits:1})+' m</b></label>').join('')+
 '</div><label class="field"><span>Chỉ hiện lớp đang chọn</span><input type="checkbox" id="alone" '+(alone?'checked':'')+'></label>'
}
function bindLayers(){
 const again=()=>{const y=$('panel').scrollTop;reportPanel();icons();$('panel').scrollTop=y;seek(cursor,layerNum)}
 $('kind').onclick=()=>{visual.layers='kind';again()};$('mat').onclick=()=>{visual.layers='ams';again()}
 all('[data-kind]').forEach(e=>e.onchange=()=>{shown[+e.dataset.kind]=e.checked;seek(cursor,layerNum)})
 $('alone').onchange=e=>{alone=e.target.checked;seek(cursor,layerNum)}
}
function jump(n){layerNum=n;mode?show(true):layers(n)}
function toLayer(n){pauseFilm();n=Math.max(1,Math.min(report.count,Math.round(n)||1));seek(report.offsets[n],n)}
// Switch the stage to the 3D paths. The camera stays when only the tab changes.
function fitPaths(){
 box=extent.clone().translate(pathMesh.position);modelSize=box.getSize(new T.Vector3())
 look();cam.zoom=.88;cam.updateProjectionMatrix();draw()
}
function enter(asFilm,asLive=false){
 const fresh=!review||liveOn
 pauseFilm();mode=false;review=true;film=asFilm;liveOn=asLive;layerId++;pathMesh.visible=true
 pathMesh.position.copy(layoutBoard.origin);bed.position.copy(layoutBoard.origin)
 $('stage').className='ready movie'+(film?'':' layers')+(asLive?' live':'')
 for(const [id,on] of [['model',asLive],['preview',!film&&!asLive],['movie',film]])$(id).classList.toggle('on',on)
 $('tower').innerHTML='';$('bed').classList.remove('on')
 layoutBoard.hide();bed.visible=true
 return ()=>{if(asLive)return buttons();reportPanel();icons();if(fresh)fitPaths()}
}
async function layers(n,asLive=false){
 if(!report||stale)return slice()
 if(!pathMesh)await task('Đang dựng đường in 3D…',async()=>prepareFilm(await invoke('paths')))
 if(!pathMesh)return
 const ready=enter(false,asLive),r=report
 $('tower').innerHTML='<input id="number" type="number" min="1" max="'+r.count+'" aria-label="Lớp"><div id="range" role="slider" aria-label="Lớp" aria-orientation="vertical" aria-valuemin="1" aria-valuemax="'+r.count+'"><i></i></div><b id="z"></b>'
 $('slider').innerHTML='<div class="row"><button id="play" class="primary">▲ In lên</button><button id="undoPrint">▼ Lùi xuống</button><input type="range" id="move" min="0" max="'+packed.length/8+'" aria-label="Tiến độ in"><strong id="lineInfo"></strong><select id="rate" aria-label="Tốc độ">'+[.1,.5,1,2,5].map(v=>'<option value="'+v+'" '+(v===rate?'selected':'')+'>'+String(v).replace('.',',')+'×</option>').join('')+'</select></div>'
 $('number').onchange=e=>toLayer(+e.target.value)
 // WebKitGTK misplaces the thumb of a vertical range input, hence a drawn one.
 const track=$('range'),slide=e=>{const b=track.getBoundingClientRect();toLayer(1+(r.count-1)*Math.min(1,Math.max(0,(b.bottom-6-e.clientY)/(b.height-12))))}
 track.onpointerdown=e=>{track.setPointerCapture(e.pointerId);slide(e)}
 track.onpointermove=e=>{if(track.hasPointerCapture(e.pointerId))slide(e)}
 $('tower').onwheel=e=>{e.preventDefault();toLayer(layerNum-Math.sign(e.deltaY))}
 $('move').oninput=e=>{pauseFilm();seek(+e.target.value)}
 $('play').onclick=()=>playFilm(1);$('undoPrint').onclick=()=>playFilm(-1);$('rate').onchange=e=>rate=+e.target.value
 $('hint').textContent='Phím cách để in / dừng · ↑ ↓ Từng lớp · ← → Từng đoạn'
 ready();toLayer(n??r.count)
}
async function movie(autoplay=false){
if(!report||stale){await slice();if(!report)return}
if(!pathMesh)await task('Đang dựng đường in 3D…',async()=>prepareFilm(await invoke('paths')))
if(!pathMesh)return
if(supportView==='contact'&&!report.contacts)supportView='all';if(supportView==='support'&&!report.support){notice('Không có giá đỡ','Không tìm thấy đường giá đỡ trong mẫu này. Hãy kiểm tra góc ngưỡng hoặc thử giá thẳng.');supportView='all'}
const ready=enter(true)
$('slider').innerHTML='<div class="row"><button id="play" class="primary">▶ Phát</button><button id="rewind">↺</button><input type="range" id="progress" min="0" max="'+packed.length/8+'"><strong id="percent"></strong><select id="rate"><option value=".1">0,1×</option><option value=".5">0,5×</option><option value="1">1×</option><option value="2">2×</option><option value="5">5×</option></select></div><div class="row"><b>Lớp</b><input type="number" id="number" min="1" max="'+report.count+'"><input type="range" id="range" min="1" max="'+report.count+'"><b id="z"></b><small id="lineInfo"></small></div>'
$('play').onclick=()=>playFilm();$('rewind').onclick=()=>{pauseFilm();seek(0)}
$('rate').value=rate;$('rate').onchange=e=>rate=+e.target.value
$('progress').oninput=e=>{pauseFilm();seek(+e.target.value)}
$('range').oninput=$('number').onchange=e=>{pauseFilm();let n=Math.min(report.count,Math.max(1,Math.round(+e.target.value)));seek(report.offsets[n],n)}
$('hint').textContent='Phím cách để phát / dừng · ↑ ↓ Đổi lớp';ready();seek(packed.length/8,report.count)
if(autoplay)playFilm()
}

const lineCols=['#4fc3a9','#5b9de6','#ab8be6','#9fb4c6','#f5993d','#ee6a8a']
function drawLayer(){
if(!lines||!mode)return
let el=$('layer'),w=el.clientWidth,h=el.clientHeight,dpr=Math.min(devicePixelRatio,2)
el.width=w*dpr;el.height=h*dpr
let c=el.getContext('2d');c.scale(dpr,dpr)
let x1=Infinity,y1=Infinity,x2=-Infinity,y2=-Infinity,visible=0
for(let i=0;i<lines.length;i+=6){if(only&&lines[i+4]<4)continue
visible++;x1=Math.min(x1,lines[i],lines[i+2]);x2=Math.max(x2,lines[i],lines[i+2]);y1=Math.min(y1,lines[i+1],lines[i+3]);y2=Math.max(y2,lines[i+1],lines[i+3])}
if($('layerInfo'))$('layerInfo').textContent='Lớp '+layerNum+' · '+visible.toLocaleString('vi')+' đoạn hiển thị'
if(!visible){
c.textAlign='center';c.font='16px Ubuntu';c.fillStyle='#ffffff'
c.fillText(only?'Lớp này không có giá đỡ. Bỏ chọn “Chỉ giá đỡ”.':'Lớp trống. Chọn lớp khác hoặc kiểm tra tiết diện.',w/2,h/2-50);return}
const scale=Math.max(1,Math.min((w-110)/Math.max(x2-x1,3),(h-230)/Math.max(y2-y1,3)))*zoom
let center={x:(x1+x2)/2,y:(y1+y2)/2}
c.translate(w/2+pan[0],h/2-52+pan[1]);c.scale(scale,-scale);c.translate(-center.x,-center.y)
c.lineCap='round';c.lineWidth=Math.max(1.5/scale,num('line_width')*.93)
const paths=Array.from({length:10},()=>new Path2D())
for(let i=0;i<lines.length;i+=6){
let k=lines[i+4];if(only&&k<4)continue
let path=paths[ams&&k<4?6+lines[i+5]:k]
path.moveTo(lines[i],lines[i+1]);path.lineTo(lines[i+2],lines[i+3])}
paths.forEach((p,i)=>{c.strokeStyle=i<6?['#57d8bb','#6bacff','#bf97ff','#a3bacc','#ffaa49','#f87398'][i]:colors[i-6];if(i>=6){c.shadowColor='#ccddf9';c.shadowBlur=3}c.stroke(p)})}
async function getLayer(n){
if(!report)return
layerNum=Math.max(1,Math.min(report.count,Math.round(n)))
$('range').value=$('number').value=layerNum;$('z').textContent='Z '+report.z[layerNum-1].toFixed(2)+' mm'
let id=++layerId
const buf=await invoke('layer',{index:layerNum-1})
if(id!==layerId||!report||!mode)return
lines=new Float32Array(buf instanceof ArrayBuffer?buf:Uint8Array.from(buf).buffer)
drawLayer()}
// Back from any path view to the model on its plate.
function leave(){
clearTimeout(timer);timer=0;chip();hidePaths();mode=false
$('stage').classList.remove('sliced');$('model').classList.add('on');$('preview').classList.remove('on')
$('hint').textContent='Kéo để xoay góc nhìn · Chuột phải để dịch · Cuộn để thu phóng'
if(stale){report=null;stale=false;clearFilm()}
bed.visible=false;layoutBoard.show();buttons();resize()
}
function hidePaths(){
pauseFilm();review=liveOn=false;layerId++;if(pathMesh){pathMesh.visible=false;nozzle.visible=false}
bed.position.set(0,0,0)
$('movie').classList.remove('on');$('stage').classList.remove('movie','layers','live');$('tower').innerHTML=''
}
function show(v){
if(!v){leave();switchTab(tab);return}
hidePaths();layoutBoard.hide()
mode=v;$('stage').classList.toggle('sliced',v);$('model').classList.toggle('on',!v);$('preview').classList.toggle('on',v)
$('hint').textContent='↑ ↓ Đổi lớp · Cuộn để phóng to · F vừa khung'
reportPanel();icons();let r=report;pan=[0,0];zoom=1;only=false
$('slider').innerHTML='<div class="row"><b>Lớp</b><input id="number" type="number" min="1" max="'+r.count+'"><span>/ '+r.count+'</span><input type="range" id="range" min="1" max="'+r.count+'"><b id="z"></b></div><div class="row"><label class="row"><input type="checkbox" id="ams">Màu AMS</label><label class="row"><input type="checkbox" id="only">Chỉ giá đỡ</label><div class="grow"></div><small>Giá đỡ '+(r.support/1000).toFixed(1)+' m</small></div><div class="legend"></div>'
const legend=()=>{$('slider').querySelector('.legend').innerHTML=(ams?['Khe 1','Khe 2','Khe 3','Khe 4','Giá đỡ','Tiếp xúc']:['Ngoài','Trong','Ruột','Mặt đặc','Giá đỡ','Tiếp xúc']).map((s,i)=>'<span><i style="background:'+(ams&&i<4?colors[i]:lineCols[i])+'"></i>'+s+'</span>').join('')}
$('ams').checked=ams;$('only').checked=only;legend()
$('ams').onchange=e=>{ams=e.target.checked;legend();drawLayer()};$('only').onchange=e=>{only=e.target.checked;drawLayer()}
$('range').oninput=e=>getLayer(+e.target.value);$('number').onchange=e=>getLayer(+e.target.value)
getLayer(layerNum)}
function slice(){
if(!info)return
if(mode||review)leave()
return task('Đang cắt lớp…',async()=>{
if(running)await running
if(!report||stale){clearBoardReport();report=await cut();stale=false}
zoom=1;pan=[0,0];layerNum=Math.max(1,Math.round(report.count/2))
// Plates too large for the graphics card still open as flat layers.
let solid=true
try{if(!pathMesh)prepareFilm(await invoke('paths'))}catch(e){console.error(e);clearFilm();solid=false}
if(solid)await layers();else show(true)
status(report.estimate[0].toFixed(1)+' g · '+report.count+' lớp · '+report.ms+' ms · '+report.changes+' lần đổi khe'+(report.warning?' · '+report.warning:' · Sẵn sàng in'))
})}
function output(machine){
$('popup').close();task('Ghi G-code…',async()=>{let p=await invoke('export',{machine,number:report.plate??null});if(p)status('Đã xuất '+p)})}
$('export').onclick=()=>{
const r=report,p=$('popup')
p.innerHTML='<h2>Xuất G-code'+(r.plate?' · PEI '+r.plate:'')+'</h2><p>'+r.count+' lớp · '+r.changes+' lần đổi khe · '+(r.total/1000).toFixed(1)+' m đường in</p><div class="note">Ước tính '+r.estimate[0].toFixed(1)+' g nhựa, trong đó '+r.estimate[1].toFixed(1)+' g xả khi đổi màu. Chi phí '+r.estimate[2].toFixed(2)+' theo đơn vị của hồ sơ nhựa.</div><div class="note warn">'+(r.warning?esc(r.warning):'Bản thử nghiệm chưa được xác minh trên máy thật. Chỉ dùng cho A1 đầu 0,4 mm, PLA 1,75 mm, bàn PEI nhám. Kiểm tra G-code và thứ tự khe AMS Lite trước khi in. Không tự gửi lệnh đến máy.')+'</div>'+r.slots.map((on,i)=>on?'<div class="row" style="margin:8px 0"><i class="swatch" style="background:'+colors[i]+'"></i>Khe '+(i+1)+' · '+esc(cfg.filament_type?.[i]||cfg.filament_type?.[0])+' · '+esc(cfg.nozzle_temperature?.[i]||cfg.nozzle_temperature?.[0])+' °C</div>':'').join('')+(r.issues.length?'<button id="issue">Đến lớp '+r.issues[0]+' có cảnh báo</button>':'')+'<hr><div class="row"><button id="close">Đóng</button><button id="sim">Mô phỏng</button><button id="a1" class="primary" '+(r.warning?'disabled':'')+'>Xuất A1</button></div>'
p.showModal();$('close').onclick=()=>p.close();$('sim').onclick=()=>output(false);$('a1').onclick=()=>output(true);if($('issue'))$('issue').onclick=()=>{p.close();jump(r.issues[0])}}
$('save').onclick=()=>saveBoard()
$('print').onclick=()=>device.send(report,colors,cfg,info.name.replace(/\.(3mf|stl|obj|glb)$/i,'')+(report.plate>1?'-PEI'+report.plate:''))
$('open').onclick=$('browse').onclick=()=>openFile()
const back=()=>wantLive()?switchTab(6):show(false)
$('model').onclick=back;$('preview').onclick=()=>review&&!film&&!liveOn||mode?0:layers(review?layerNum:undefined);$('movie').onclick=()=>{supportView='all';movie()};$('slice').onclick=slice
$('fit').onclick=()=>{if(onBoard()&&!mode&&!review)layoutBoard.focus();else if(mode){zoom=1;pan=[0,0];drawLayer()}else if(review)fitPaths();else look()}
function zoomBy(n){if(mode){zoom=Math.max(.25,Math.min(30,zoom*n));drawLayer()}else if(cam){cam.zoom=Math.max(.2,Math.min(40,cam.zoom*n));cam.updateProjectionMatrix();draw()}}
$('plus').onclick=()=>zoomBy(1.25);$('minus').onclick=()=>zoomBy(.8)
$('bed').onclick=()=>{const on=$('bed').classList.toggle('on');if(onBoard()&&!mode&&!review)layoutBoard.showBeds(!on);else bed.visible=!on;draw()}
all('#angles button').forEach(b=>b.onclick=()=>look(b.id))
let drag
$('layer').onwheel=e=>{e.preventDefault();zoomBy(Math.exp(-e.deltaY*.002))}
$('layer').onpointerdown=e=>{drag=[e.clientX-pan[0],e.clientY-pan[1]];$('layer').setPointerCapture(e.pointerId)}
$('layer').onpointermove=e=>{if(drag){pan=[e.clientX-drag[0],e.clientY-drag[1]];drawLayer()}}
$('layer').onpointerup=()=>drag=null
document.onkeydown=e=>{if(busy||document.querySelector('dialog[open]'))return
if(e.ctrlKey&&e.key==='o'){e.preventDefault();openFile();return}
if(e.ctrlKey&&e.key==='s'&&info){e.preventDefault();$('save').click();return}
if(/INPUT|TEXTAREA|SELECT/.test(e.target.tagName))return
if(onBoard()&&!mode&&!review&&tab!==7&&layoutBoard.key(e)){e.preventDefault();return}
if(e.key==='0'||e.code==='KeyF'&&(mode||review))$('fit').click()
if(e.key==='Escape'&&(mode||review))return back()
if(e.code==='Space'&&review){e.preventDefault();playFilm()}if(e.key==='Enter'&&(e.ctrlKey||e.metaKey)&&onBoard()&&!$('slice').disabled&&!/BUTTON|SUMMARY/.test(e.target.tagName))report&&!stale?$('print').click():slice()
if(review&&!film&&/^Arrow(Left|Right)$/.test(e.key)){e.preventDefault();pauseFilm();return seek(Math.min(report.offsets[layerNum],Math.max(report.offsets[layerNum-1],cursor+(e.key==='ArrowRight'?1:-1))),layerNum)}
if(review&&['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key)){pauseFilm();let n=Math.max(1,Math.min(report.count,layerNum+(['ArrowRight','ArrowUp'].includes(e.key)?1:-1)));seek(report.offsets[n],n)}
if(mode&&['ArrowRight','ArrowUp','ArrowLeft','ArrowDown'].includes(e.key))getLayer(layerNum+(['ArrowRight','ArrowUp'].includes(e.key)?1:-1))}
async function start(){
all('.needs').forEach(e=>e.disabled=true)
$('rail').innerHTML=rail.map(id=>'<button data-tab="'+id+'" title="'+tabs[id][2]+'">'+icon(tabs[id][0])+tabs[id][1]+'</button>').join('')
all('#rail [data-tab]').forEach(b=>b.onclick=()=>switchTab(+b.dataset.tab))
$('tools3d').innerHTML=tools.map(([id,ic,name,key])=>'<button class="needs" disabled data-tool="'+id+'" title="'+name+' ('+key+')">'+icon(ic)+'<span>'+name+'</span></button>').join('')+'<hr><div><button disabled id="undo" title="Hoàn tác (Ctrl + Z)">'+icon('undo-2')+'Hoàn tác</button><button disabled id="redo" title="Làm lại (Ctrl + Y)">'+icon('redo-2')+'Làm lại</button></div>'
all('#tools3d [data-tool]').forEach(b=>b.onclick=()=>{if(!layoutBoard)return;if(tab!==6)switchTab(6);layoutBoard.setTool(b.dataset.tool)})
$('undo').onclick=()=>layoutBoard.undo();$('redo').onclick=()=>layoutBoard.redo()
$('library').onclick=$('browseLibrary').onclick=openLibrary
icons();boot=await invoke('startup');cfg=boot.default;used=new Set(boot.used.split(' '));await device.init();switchTab(6);status('Sẵn sàng · Nhân tính toán Blood')
let win=window.__TAURI__.window.getCurrentWindow()
win.onDragDropEvent(e=>{if(e.payload.type==='drop'){if(layoutBoard){if(mode||review)show(false);if(tab!==6)switchTab(6);layoutBoard.add(e.payload.paths)}else openFile(e.payload.paths[0])}})
win.onCloseRequested(e=>{e.preventDefault();if(busy)return;if(!dirty&&!layoutBoard?.modified)return win.destroy();if(!$('popup').open)notice('Đóng dự án?','Bạn còn các thay đổi chưa lưu.','Bỏ thay đổi',()=>{dirty=false;win.destroy()})})
if(boot.path){
 await openFile(boot.path)
 if(!layoutBoard)return
 if(['--split','--split3'].includes(boot.mode)){await splitObject(layoutBoard.selected);$('analyze').click()}
 if(boot.mode==='--preview')await slice()
 if(boot.mode==='--movie'||boot.mode==='--play')movie(boot.mode==='--play')
}}
const device=printer({state,studio:async()=>{
 if(!layoutBoard?.values().length)throw 'Mở một mô hình trước.'
 await invoke('open_studio',{name:info.name.replace(/\.(3mf|stl|obj|glb)$/i,''),edit:state(),objects:layoutBoard.values()});return true
},thumbnail,invoke,task,notice,status,esc,icon,icons,open:()=>switchTab(7),shown:()=>tab===7&&!mode&&!review})
start()
