import * as T from 'three'
import {pack,byColour} from './plates.js'
import {shapeTool,kinds} from './shape.js'
import {poseTool} from './pose.js'

const deg=T.MathUtils.radToDeg,rad=T.MathUtils.degToRad,round=(v,n=2)=>+v.toFixed(n)
export const tools=[['select','mouse-pointer-2','Chọn / Dời','V'],['rotate','rotate-3d','Xoay','R'],['scale','maximize','Đổi cỡ','S'],['face','arrow-down-to-line','Đặt mặt','F'],['shape','shapes','Đắp / Khoét','E'],['paint','palette','Tô màu','P'],['pose','person-standing','Chỉnh dáng','D']]
export function workspace({scene,cam,bed,canvas,ctrl,draw,colors,invoke,task,notice,status,esc,icon=()=>'',frame,invalidate,split,editPalette,enabled,shown=()=>true,library,gizmo,risk=()=>null,ask=async()=>[],plates=2}){
 const $=id=>document.getElementById(id)
 const root=new T.Group(), items=[], beds=[], outline=new T.Box3Helper(new T.Box3(),0xf0841c)
 scene.add(root);root.add(outline)
 let active=0,selected=null,count=plates,grab,serial=0,visible=true,modified=false
 let tool='select',linked=true,bedsOn=true,handles=null,pivot=null,start=null,slot=0,radius=2,bucket=false,fold=60,stroke=null,lastPaint=0
 const alive=new AbortController(), events={capture:true,signal:alive.signal}
 const objects=()=>items.filter(o=>o.plate===active)
 const origin=n=>new T.Vector3(296*(n%Math.ceil(Math.sqrt(count))),-310*Math.floor(n/Math.ceil(Math.sqrt(count))),0)
 const values=()=>objects().map(({index,center,rotation,slot})=>({index,center,rotation,slot}))
 const shape=shapeTool({root,draw})
 const pose=poseTool({root,draw,invoke,changed:()=>{attach();panel()},fail:e=>{pose.drop();panel();notice('Không chỉnh dáng được',esc(String(e?.message??e)))}})
 const ring=new T.Mesh(new T.SphereGeometry(1,20,12),new T.MeshBasicMaterial({transparent:true,opacity:.35,depthWrite:false}))
 ring.visible=false;root.add(ring)
 function measure(o){
  o.node.position.set(0,0,0)
  o.node.rotation.set(...o.rotation.map(T.MathUtils.degToRad),'ZYX')
  const b=new T.Box3().setFromObject(o.node,true)
  o.size=b.getSize(new T.Vector3())
  o.shift=b.getCenter(new T.Vector3()).negate();o.shift.z=-b.min.z
 }
 function place(o){
  o.node.position.copy(origin(o.plate)).add(o.shift)
  o.node.position.x+=o.center[0];o.node.position.y+=o.center[1]
  o.node.matrixAutoUpdate=true;o.node.updateMatrixWorld()
 }
 function tint(o){
  const mat=o.node.material,limit=risk()
  mat.vertexColors=o.slot==null||limit!=null
  if(mat.vertexColors){
   const attr=o.node.geometry.attributes.color,n=o.node.geometry.attributes.normal.array,v=o.node.geometry.attributes.position.array
   const rgb=colors().map(c=>new T.Color(c).toArray().map(v=>Math.round(Math.max(.018,v)*255)))
   const up=new T.Vector3(0,0,1).applyQuaternion(o.node.quaternion.clone().invert())
   for(let i=0;i<o.paint.length;i++){
    let c=rgb[o.slot??o.paint[i]]||rgb[0];const k=i*9
    // Orange marks faces that may need support at the chosen angle.
    if(limit!=null&&n[k]*up.x+n[k+1]*up.y+n[k+2]*up.z<limit&&v[k]*up.x+v[k+1]*up.y+v[k+2]*up.z+o.shift.z>.15)c=[255,54,10]
    for(let q=k;q<k+9;q+=3){attr.array[q]=c[0];attr.array[q+1]=c[1];attr.array[q+2]=c[2]}
   }
   attr.needsUpdate=true;mat.color.set(0xffffff)
  }else mat.color.set(colors()[o.slot])
  mat.needsUpdate=true
 }
 const rect=o=>[0,0,o.size.x,o.size.y]
 function arrange(group){
  const packed=pack(group.map((_,i)=>i),group.map(rect))
  if(!packed)return false
  for(const {index,x,y} of packed){
   const o=group[index];o.center=[x+o.size.x/2,y+o.size.y/2]
  }
  return true
 }
 // Share of the surface per AMS slot. Painting and editing bump the version.
 function shares(o){
  if(o.slot!=null)return [0,1,2,3].map(i=>+(i===o.slot))
  if(o.mix?.paint===o.paint&&o.mix.version===o.version)return o.mix.part
  const v=o.node.geometry.attributes.position.array,part=[0,0,0,0]
  for(let i=0;i<o.paint.length;i++){
   const k=i*9,a=v[k+3]-v[k],b=v[k+4]-v[k+1],c=v[k+5]-v[k+2],d=v[k+6]-v[k],e=v[k+7]-v[k+1],f=v[k+8]-v[k+2]
   part[o.paint[i]]+=Math.hypot(b*f-c*e,c*d-a*f,a*e-b*d)
  }
  const all=part.reduce((a,b)=>a+b)||1
  o.mix={paint:o.paint,version:o.version,part:part.map(p=>p/all)}
  return o.mix.part
 }
 const slotsOf=o=>[0,1,2,3].filter(i=>shares(o)[i]>0)
 const chips=list=>list.map(i=>'<i class="chip" style="background:'+colors()[i]+'" title="Khe '+(i+1)+'"></i>').join('')
 async function sortByColour(){
  // Cutting leaves slivers of the neighbour's colour. Small painted details look the
  // same, so the user decides which ones to give up.
  const main=o=>shares(o).indexOf(Math.max(...shares(o)))
  const extra=o=>1-Math.max(...shares(o))
  const minor=items.filter(o=>slotsOf(o).length>1&&extra(o)<=.25).sort((a,b)=>extra(a)-extra(b))
  let merge=[]
  if(minor.length){
   const rest=o=>slotsOf(o).filter(i=>i!==main(o))
   merge=await ask('Xếp theo màu','Các mảnh này có một màu chính và ít màu khác. Chọn mảnh muốn in hẳn bằng màu chính để không phải đổi nhựa. Mảnh không chọn giữ nguyên màu đã tô.',
    minor.map(o=>chips([main(o)])+esc(o.name)+'<small>bỏ '+(100*extra(o)).toLocaleString('vi',{maximumSignificantDigits:2})+'% '+chips(rest(o))+'</small>'),'Xếp theo màu')
   if(!merge)return
  }
  const goal=items.map(o=>merge.includes(minor.indexOf(o))?main(o):o.slot)
  const sets=items.map((o,i)=>goal[i]!=null?[goal[i]]:slotsOf(o))
  const plan=byColour(sets,items.map(rect))
  if(!plan)return notice('Không xếp được','Có vật thể lớn hơn khổ 256 × 256 mm. Hãy đổi cỡ hoặc tách mẫu.')
  items.forEach((o,i)=>{if(o.slot!==goal[i]){o.slot=goal[i];tint(o)}})
  plan.forEach((p,n)=>p.spots.forEach(({index,x,y})=>{
   const o=items[index];o.plate=n;o.center=[x+o.size.x/2,y+o.size.y/2]
  }))
  items.sort((a,b)=>a.plate-b.plate)
  count=plan.length;active=0;selected=objects()[0];shape.clear();refresh(true)
  const single=plan.filter(p=>p.slots.length===1).length
  status(plan.length+' tấm · '+single+' tấm một màu'+(plan.length>single?' · '+(plan.length-single)+' tấm nhiều màu':'')+' · Ctrl + Z để hoàn tác')
 }
 function fits(o,n,xy){
  return xy.every((v,i)=>v>=o.size.getComponent(i)/2-.0001&&v<=256-o.size.getComponent(i)/2+.0001)&&
   items.every(p=>p===o||p.plate!==n||xy.some((v,i)=>Math.abs(v-p.center[i])>=(o.size.getComponent(i)+p.size.getComponent(i))/2+5.999))
 }
 function transfer(o,n,xy){
  if(!fits(o,n,xy)){
   status('Không đủ chỗ. Đặt trong tấm và cách vật khác ít nhất 6 mm.');place(o);return false
  }
  o.center=xy;o.plate=n;active=n;selected=o;return true
 }
 function fitOn(o,n){
  if(fits(o,n,[128,128])){o.center=[128,128];o.plate=n;return true}
  const peers=items.filter(p=>p!==o&&p.plate===n)
  const candidates=i=>[o.size.getComponent(i)/2+4,...peers.map(p=>p.center[i]+(p.size.getComponent(i)+o.size.getComponent(i))/2+8)]
  for(const x of candidates(0))for(const y of candidates(1)){
   if(fits(o,n,[x,y])){o.center=[x,y];o.plate=n;return true}
  }
  return false
 }
 function decode(data){
  const buf=data instanceof ArrayBuffer?data:Uint8Array.from(data).buffer
  const [nv,ni]=new Uint32Array(buf,0,2)
  const g=new T.BufferGeometry()
  g.setAttribute('position',new T.BufferAttribute(new Float32Array(buf,8,nv*3),3))
  g.setIndex(new T.BufferAttribute(new Uint32Array(buf,8+nv*12,ni),1))
  const flat=g.toNonIndexed();g.dispose();flat.computeVertexNormals()
  flat.setAttribute('color',new T.BufferAttribute(new Uint8Array(ni*3),3,true))
  return {flat,paint:new Uint8Array(buf,8+nv*12+ni*4,ni/3)}
 }
 // Undo keeps placement here and geometry as numbered versions in the engine.
 const shot=()=>({count,active,items:items.map(o=>({o,center:o.center,rotation:o.rotation,slot:o.slot,plate:o.plate,version:o.version,health:o.health}))})
 let past=[],future=[],now=shot()
 function record(){past.push(now);if(past.length>30)past.shift();future=[];now=shot()}
 function travel(from,to){
  if(!from.length)return
  return task('Đang khôi phục…',async()=>{
   const goal=from.at(-1),fresh=[]
   for(const s of goal.items)if(s.version!==s.o.version)fresh.push([s.o,decode(await invoke('use_version',{index:s.o.index,version:s.version}))])
   from.pop();to.push(now)
   for(const [o,data] of fresh)adopt(o,data)
   for(const o of items)o.node.visible=false
   items.length=0
   for(const {o,...rest} of goal.items){
    const turned=o.rotation!==rest.rotation
    Object.assign(o,rest);o.node.visible=true;items.push(o)
    if(turned||fresh.some(f=>f[0]===o))measure(o)
    tint(o)
   }
   count=goal.count;active=goal.active;now=goal;modified=true
   selected=items.includes(selected)?selected:objects()[0]
   // The sliced result belongs to the layout that was just left.
   shape.clear();invalidate();refresh(false,false);status('Đã khôi phục · Cắt lại để cập nhật đường in')
  })
 }
 const undo=()=>pose.undoable?pose.undo():travel(past,future),redo=()=>pose.dirty()?undefined:travel(future,past)
 function adopt(o,{flat,paint}){o.node.geometry.dispose();o.node.geometry=flat;o.paint=paint}
 // The engine bakes the rotation into an edited mesh, so the object starts at zero again.
 function apply(o,op){
  return task('Đang chỉnh sửa hình học…',async()=>{
   adopt(o,decode(await invoke('edit_object',{op})))
   o.rotation=[0,0,0]
   if(op.kind!==3)o.health=null
   settle(o,'Đã chỉnh trên bản sao')
  })
 }
 function settle(o,done){
  o.version=++o.last;measure(o);tint(o)
  if(!fits(o,o.plate,o.center)&&!fitOn(o,o.plate))status('Vật thể mới không vừa tấm này. Hãy đổi cỡ hoặc tách mẫu.')
  else status(done+' · Ctrl + Z để hoàn tác')
  selected=o;refresh()
 }
 function applyPose(){
  const o=pose.object
  if(!o||!pose.dirty())return pose.drop()
  return task('Đang giữ dáng mới…',async()=>{
   await pose.settled()
   const data=decode(await invoke('pose_apply',{index:o.index}))
   pose.drop();adopt(o,data);settle(o,'Đã đổi dáng')
  })
 }
 const amount=(v,n=2)=>v.toLocaleString('vi',{maximumSignificantDigits:n})
 // Above this share of made-up surface, closing holes is mostly guesswork.
 const guessed=h=>h.invented>.02
 function mend(o,rebuild=false){
  return task(rebuild?'Đang dựng lại khối…':'Đang vá lưới…',async()=>{
   const h=o.health
   adopt(o,decode(await invoke('mend_object',{index:o.index,rebuild})))
   o.health=await invoke('check_object',{index:o.index})??(!rebuild&&guessed(h)?{...h,closed:true}:null)
   settle(o,rebuild?'Đã dựng lại thành khối kín':'Đã vá lưới'+(h.holes?' · bít '+h.holes+' lỗ':'')+(h.turned?' · lật '+h.turned+' mặt':''))
  })
 }
 function rebuild(o){
  const step=Math.max(...o.size.toArray())/o.health.steps,mm=n=>amount(step*n)+' mm'
  notice('Dựng lại khối?','Bọc một lớp vỏ kín quanh mẫu. Chi tiết nhỏ hơn '+mm(1)+' sẽ mất, mặt ngoài dày thêm '+mm(.6)+', khoang rỗng bên trong bị lấp. Khe hẹp hơn '+mm(5)+' sẽ dính lại, kể cả khe của khớp cử động.','Dựng lại',()=>mend(o,true))
 }
 function healthNote(o){
  const h=o.health;if(!h)return ''
  const again='<button id="rebuildObj">Dựng lại khối…</button>'
  if(h.closed)return '<div class="note warn">Lưới đã kín, nhưng '+amount(100*h.invented)+'% bề mặt là phần máy tự thêm. Xem lớp trước khi in; nếu thiếu khối, hãy dựng lại.</div><div class="row">'+again+'</div>'
  const found=[[h.holes,'lỗ hở'],[!h.holes&&h.joined,'đỉnh chưa nối'],[h.turned,'mặt ngược'],[h.inverted,'khối lộn trong ra ngoài'],[h.crowded,'cạnh chung quá hai mặt']].filter(f=>f[0]).map(f=>f[0].toLocaleString('vi')+' '+f[1])
  return '<div class="note warn">Lưới có lỗi'+(found.length?': '+found.join(', '):'')+'. Lớp in có thể thiếu nét, và chưa tách hay đắp khoét được.</div><div class="row">'+(h.empty?'':'<button id="mendObj" class="primary">Vá lưới</button>')+(guessed(h)?again:'')+'</div>'
 }
 const resizeTo=(o,percent)=>apply(o,{index:o.index,rotation:o.rotation,kind:3,size:percent})
 // Some library files use other units. Offer a printable size instead of a speck.
 function checkSize(tiny=false){
  const o=selected;if(!o)return
  const longest=Math.max(...o.size.toArray())
  if(longest>=10&&(tiny||longest<=250))return
  const goal=longest<10?80:200
  notice('Đổi cỡ để in?','Cạnh dài nhất của mẫu là '+longest.toLocaleString('vi',{maximumFractionDigits:2})+' mm. Tệp có thể dùng đơn vị khác. Đổi thành '+goal+' mm và giữ nguyên tỉ lệ?','Đổi thành '+goal+' mm',()=>resizeTo(o,Array(3).fill(100*goal/longest)))
 }
 async function load(names,initial=false,like=null,fresh=initial){
  for(const name of names){
   const index=serial++
   const {flat,paint}=decode(await invoke('object_geometry',{index}))
   const node=new T.Mesh(flat,new T.MeshStandardMaterial({roughness:.72,metalness:.03,side:T.DoubleSide}))
   const o={index,node,name,paint,rotation:like?.rotation??[0,0,0],center:[128,128],slot:like?.slot??null,plate:active,version:0,last:0}
   measure(o);tint(o)
   if(!fitOn(o,active)){
    const empty=Array.from({length:count},(_,i)=>i).find(n=>fitOn(o,n))
    o.plate=empty??count++;active=o.plate
    status('Không đủ chỗ, đã chuyển sang PEI '+(active+1)+'.')
   }
   // Files from elsewhere may have holes. Pieces made here never do.
   o.health=fresh?await invoke('check_object',{index}):like?.health??null
   items.push(o);root.add(node);selected=o
  }
  if(initial){for(let n=0;n<count;n++)arrange(items.filter(o=>o.plate===n));active=0;selected=objects()[0];now=shot()}
  if(names.length)refresh(true,!initial)
 }
 function add(paths=null){
  return task('Thêm mô hình vào bố trí…',async()=>load(await invoke('append_models',{paths,palette:colors().map(c=>[1,3,5].map(i=>parseInt(c.slice(i,i+2),16)))}),false,null,true))
 }
 function duplicate(){
  const o=selected;if(!o)return
  return task('Đang nhân bản…',async()=>{await invoke('duplicate_object',{index:o.index});await load([o.name],false,o)})
 }
 const magnetTrial=(magnet,name)=>task('Thêm miếng thử…',async()=>{await invoke('magnet_trial',{magnet});await load([name]);status('Lỗ 1–5 khía rộng hơn nam châm 0,05 · 0,1 · 0,15 · 0,2 · 0,3 mm. Chọn lỗ vừa khít rồi nhập vào bảng Tách mẫu.')})
 function remove(){
  if(!selected)return
  selected.node.visible=false;items.splice(items.indexOf(selected),1);selected=objects()[0];refresh()
 }
 // Swap an object for its split pieces, spread over as many plates as needed.
 async function replace(o,names){
  o.node.visible=false;items.splice(items.indexOf(o),1);active=o.plate
  const first=past.length;await load(names)
  past.splice(first+1)
  // Centre every plate so supports have room around the pieces.
  for(let n=0;n<count;n++)arrange(items.filter(p=>p.plate===n))
  now=shot();refresh(true,false)
 }
 function disposeBed(b){
  root.remove(b);b.children[0].material.dispose()
  for(const t of b.children.slice(bed.children.length)){t.material.map.dispose();t.material.dispose();t.geometry.dispose()}
 }
 function makeBed(n){
  const b=bed.clone();b.visible=true;b.children[0].material=b.children[0].material.clone()
  // Align tick marks to the physical 0..256 mm grid. Labels stay outside the print area.
  function strip(yAxis){
   const el=document.createElement('canvas');el.width=1792;el.height=144
   const ctx=el.getContext('2d')
   ctx.scale(6,6);ctx.translate(19,0)
   ctx.fillStyle='#3a434b';ctx.font='600 9px sans-serif';ctx.textAlign='center'
   for(let i=0;i<=256;i+=8){
    ctx.fillRect(i-.3,0,.6,i%32===0?5:2)
    if(i%64===0)ctx.fillText(String(i),i,16)
   }
   const map=new T.CanvasTexture(el);map.colorSpace=T.SRGBColorSpace
   const t=new T.Mesh(new T.PlaneGeometry(el.width/6,24),new T.MeshBasicMaterial({map,transparent:true,side:T.DoubleSide,depthWrite:false}))
   if(yAxis){t.rotation.z=Math.PI/2;t.position.set(268,el.width/12-19,0)}
   else t.position.set(el.width/12-19,-12,0)
   b.add(t)
  }
  strip(false);strip(true)
  const el=document.createElement('canvas');el.width=1024;el.height=80
  const ctx=el.getContext('2d')
  ctx.fillStyle='#3a434b';ctx.font='600 44px sans-serif';ctx.fillText('PEI  '+String(n+1).padStart(2,'0'),0,58)
  ctx.font='40px sans-serif';ctx.textAlign='right';ctx.fillText('256 × 256 mm',1020,58)
  const map=new T.CanvasTexture(el);map.colorSpace=T.SRGBColorSpace
  const text=new T.Mesh(new T.PlaneGeometry(256,20),new T.MeshBasicMaterial({map,transparent:true,side:T.DoubleSide,depthWrite:false}))
  text.position.set(128,270,0);b.add(text)
  root.add(b);return b
 }
 let sliced=0
 function highlight(){
  // A sliced result belongs to one plate. Never offer to print it for another.
  if(active!==sliced){sliced=active;invalidate()}
  outline.visible=!!selected
  if(selected){
   const a=origin(selected.plate).add(new T.Vector3(...selected.center,0))
   a.z=selected.size.z/2
   outline.box.setFromCenterAndSize(a,selected.size.clone().addScalar(.6))
  }
  beds.forEach((b,n)=>b.children[0].material.color.set(n===active?0x4a5158:0x7f8890))
  draw()
 }
 function refresh(fit=false,changed=true){
  if(changed){modified=true;record();invalidate()}
  while(beds.length>count)disposeBed(beds.pop())
  while(beds.length<count)beds.push(makeBed(beds.length))
  beds.forEach((b,n)=>{b.position.copy(origin(n));b.visible=bedsOn})
  items.forEach(place);highlight();attach();panel()
  if(fit)overview()
 }
 function overview(){
  const b=new T.Box3()
  beds.forEach((_,n)=>{b.expandByPoint(origin(n).add(new T.Vector3(-8,-16,0)));b.expandByPoint(origin(n).add(new T.Vector3(270,276,0)))})
  b.max.z=Math.max(1,...items.map(o=>o.size.z));frame(b)
 }
 function focus(){
  if(!selected)return overview()
  const c=origin(selected.plate).add(new T.Vector3(...selected.center,selected.size.z/2))
  frame(new T.Box3().setFromCenterAndSize(c,selected.size.clone().addScalar(12).max(new T.Vector3(130,130,10))),true)
 }
 // One set of handles serves rotation, size and the shape being placed.
 function attach(){
  if(!gizmo)return
  if(!handles){
   handles=gizmo();pivot=new T.Object3D();root.add(pivot);scene.add(handles.getHelper())
   handles.setSize(1.15)
   handles.addEventListener('dragging-changed',e=>{ctrl.enabled=!e.value;e.value?hold():letGo()})
   handles.addEventListener('objectChange',follow)
  }
  handles.detach()
  if(!enabled()||!visible)return
  if(tool==='pose'){if(pose.state.mode==='turn'&&pose.picked){pose.mark();handles.setMode('rotate');handles.setSpace('world');handles.setRotationSnap(null);handles.attach(pose.node)}}
  else if(tool==='shape'&&shape.node.visible){handles.setMode(shape.mode||'translate');handles.setSpace('local');handles.setRotationSnap(rad(5));handles.attach(shape.node)}
  else if(selected&&(tool==='rotate'||tool==='scale')){
   pivot.position.copy(origin(selected.plate)).add(new T.Vector3(...selected.center,tool==='rotate'?selected.size.z/2:0))
   pivot.quaternion.identity();pivot.scale.set(1,1,1)
   handles.setMode(tool);handles.setSpace('world');handles.setRotationSnap(rad(5));handles.attach(pivot)
  }
 }
 function hold(){
  if(handles.object===pose.node)return pose.hold()
  if(handles.object!==pivot)return
  pivot.updateMatrixWorld();selected.node.updateMatrixWorld()
  start={inverse:pivot.matrixWorld.clone().invert(),node:selected.node.matrixWorld.clone(),q:selected.node.quaternion.clone()}
 }
 function follow(){
  if(handles.object===pose.node)return pose.follow()
  if(handles.object!==pivot){draw();return}
  if(!start)return
  if(tool==='scale'&&linked){
   const s=pivot.scale.toArray(),f=s.reduce((a,b)=>Math.abs(b-1)>Math.abs(a-1)?b:a,1)
   pivot.scale.setScalar(Math.max(.02,f))
  }
  pivot.updateMatrixWorld()
  const m=selected.node;m.matrixAutoUpdate=false
  m.matrix.copy(pivot.matrixWorld).multiply(start.inverse).multiply(start.node);m.matrixWorldNeedsUpdate=true
  outline.visible=false
  $('stats').textContent=tool==='scale'?selected.size.toArray().map((v,i)=>(v*pivot.scale.getComponent(i)).toFixed(1)).join(' × ')+' mm':'Xoay '+deg(pivot.quaternion.angleTo(new T.Quaternion())).toFixed(0)+'°'
  draw()
 }
 function letGo(){
  if(handles.object===pose.node)return pose.letGo()
  if(handles.object!==pivot){shape.absorb();attach();panel();return}
  const o=selected,s=start;start=null;o.node.matrixAutoUpdate=true
  if(tool==='rotate')turn(o,pivot.quaternion.clone().multiply(s.q))
  else{const f=pivot.scale.toArray();place(o);if(f.some(v=>Math.abs(v-1)>.001))resizeTo(o,f.map(v=>v*100));else refresh(false,false)}
 }
 function turn(o,q){
  const e=new T.Euler().setFromQuaternion(q,'ZYX');rotate(o,[e.x,e.y,e.z].map(v=>round(deg(v),3)))
 }
 function rotate(o,angles){
  const old=o.rotation;o.rotation=angles;measure(o)
  if(!fits(o,o.plate,o.center)&&!fitOn(o,o.plate)){o.rotation=old;measure(o);notice('Không đủ chỗ','Chuyển vật thể sang tấm trống trước khi xoay.');return refresh(false,false)}
  tint(o);refresh()
 }
 function commitShape(){
  const o=selected
  if(!o||!shape.node.visible)return status('Bấm vào mặt mẫu để đặt khối trước.')
  const to=new T.Matrix4().makeTranslation(new T.Vector3(128,128,0).sub(origin(o.plate)).sub(new T.Vector3(...o.center,0)))
  const op=shape.operation(o.index,o.rotation,to)
  return apply(o,op).then(()=>{if(o.rotation.every(v=>v===0)&&op.index===o.index&&o.version===o.last){shape.clear();attach();panel()}})
 }
 function setTool(name){
  if(name===tool&&name!=='select')name='select'
  if(tool==='pose'&&name!=='pose')applyPose()
  tool=name;ring.visible=false
  if(name!=='shape')shape.clear();else shape.rebuild()
  if(!selected&&name!=='select')selected=objects()[0]
  // Start with a colour that will show up on this object.
  if(name==='paint'&&selected&&slot===(selected.slot??selected.paint[0]))slot=(slot+1)%4
  document.querySelectorAll('[data-tool]').forEach(b=>b.classList.toggle('on',b.dataset.tool===tool))
  $('hint').textContent={select:'Kéo mẫu để dời · Kéo nền để xoay góc nhìn · Chuột phải để dịch',rotate:'Kéo vòng màu để xoay từng 5°',face:'Bấm vào mặt muốn đặt xuống bàn',scale:'Kéo ô vuông để đổi cỡ',shape:'Bấm mặt mẫu để đặt khối · Enter áp dụng · Esc bỏ',paint:'Kéo trên mẫu để tô · Shift + kéo để xoay góc nhìn',pose:'Kéo một chỗ để uốn · Bấm để ghim giữ · Enter áp dụng · Esc bỏ'}[tool]
  attach();panel();draw()
 }
 function step(e){
  if(!selected)return
  const p=selected.center.slice(),d=e.shiftKey?10:1
  p[/Left|Right/.test(e.key)?0:1]+=/Left|Down/.test(e.key)?-d:d
  if(transfer(selected,active,p))refresh()
 }
 function key(e){
  if(!enabled())return false
  // Vietnamese input methods can swallow e.key, so letters use the physical key.
  const k=/^Key/.test(e.code)?e.code[3].toLowerCase():e.key.toLowerCase(),ctrl=e.ctrlKey||e.metaKey
  if(ctrl&&k==='z'){e.shiftKey?redo():undo();return true}
  if(ctrl&&k==='y'){redo();return true}
  if(ctrl&&k==='d'){duplicate();return true}
  if(ctrl)return false
  if(tool==='shape'&&k==='enter'&&shape.node.visible){commitShape();return true}
  if(tool==='pose'){
   if(k==='enter'){applyPose();return true}
   if(k==='escape'&&pose.pins.length){pose.drop();attach();panel();return true}
   if((k==='delete'||k==='backspace')&&pose.pins.length){pose.remove();return true}
  }
  if(k==='escape'){if(tool==='shape'&&shape.node.visible){shape.clear();attach();panel()}else setTool('select');return true}
  if(k==='delete'||k==='backspace'){remove();return true}
  if(k.startsWith('arrow')){step(e);return true}
  const t=tools.find(t=>t[3].toLowerCase()===k);if(t){setTool(t[0]);return true}
  return false
 }
 const num=(name,value,attrs='')=>'<label>'+name+'<input type="number" step="any" value="'+value+'" '+attrs+'></label>'
 function shapePanel(){
  const s=shape.state,free=s.kind===2
  return '<div class="seg" id="opKind"><button data-cut="0" class="'+(s.cut?'':'on')+'">'+icon('plus')+'Đắp thêm</button><button data-cut="1" class="'+(s.cut?'on':'')+'">'+icon('minus')+'Khoét bỏ</button></div>'+
   '<div class="shapes">'+kinds.map(([id,ic,name])=>'<button data-shape="'+id+'" class="'+(s.kind===id?'picked':'')+'">'+icon(ic)+name+'</button>').join('')+'</div>'+
   (shape.node.visible?'<div class="seg" id="ghostMode">'+[['translate','Dời'],['rotate','Xoay'],['scale','Cỡ']].map(([id,n])=>'<button data-ghost="'+id+'" class="'+((shape.mode||'translate')===id?'on':'')+'">'+n+'</button>').join('')+'</div>':
    '<div class="note">'+(free?'Giữ chuột và vẽ một vòng kín ngay trên mặt mẫu. Thả chuột để tạo khối.':'Bấm vào mặt mẫu để đặt khối. Kéo để trượt theo bề mặt.')+'</div>')+
   '<div class="row coords">'+(free?'':num('Rộng',s.size[0],'data-dim="0" min="0.2"')+num('Dài',s.size[1],'data-dim="1" min="0.2"'))+num(s.cut?'Sâu':'Cao',s.size[2],'data-dim="2" min="0.2"')+'</div>'+
   (s.cut?'<button id="through">Khoét xuyên suốt</button>':'')+
   '<div class="row"><button class="primary" id="applyShape" '+(shape.node.visible?'':'disabled')+'>Áp dụng</button><button id="dropShape">Bỏ</button></div>'
 }
 const reachText=()=>pose.state.reach==null?'cả mẫu':amount(100*pose.state.reach)+'%'
 function posePanel(s){
  const p=pose.state,big=Math.max(...s.size.toArray());if(!p.size||p.size>big*.3)p.size=round(big*.08,1)
  return '<div class="seg">'+[['drag','Kéo','Kéo ghim để uốn'],['turn','Xoay','Xoay phần quanh ghim đang chọn']].map(([id,t,h])=>'<button class="'+(p.mode===id?'on':'')+'" data-bend="'+id+'" title="'+h+'">'+t+'</button>').join('')+'</div>'+
   '<div class="note">'+(p.mode==='turn'?(pose.picked?'Kéo vòng màu để xoay phần quanh ghim.':'Bấm vào mẫu để chọn chỗ cần xoay.'):'Kéo tay, đầu hoặc đuôi sang tư thế mới. Bấm một cái để ghim giữ chỗ không muốn động.')+'</div>'+
   '<label class="field"><span>Vùng uốn</span><input type="range" id="reach" min="5" max="100" step="5" value="'+(p.reach==null?100:p.reach*100)+'"><b id="reachText">'+reachText()+'</b></label>'+
   '<label class="field"><span>Cỡ ghim</span><input type="range" id="gripSize" min="'+round(big*.01,1)+'" max="'+round(big*.3,1)+'" step=".1" value="'+(pose.picked?.size??p.size)+'"><b id="gripText">'+round(pose.picked?.size??p.size,1)+' mm</b></label>'+
   '<label class="field"><span>Giữ yên phần chạm bàn</span><input type="checkbox" id="keepBase" '+(p.base?'checked':'')+'></label>'+
   '<div class="row"><button class="primary" id="applyPose" '+(pose.dirty()?'':'disabled')+'>Áp dụng</button><button id="dropPin" '+(pose.picked?'':'disabled')+'>Gỡ ghim</button><button id="dropPose" '+(pose.pins.length?'':'disabled')+'>Bỏ dáng</button></div>'
 }
 const foldText=()=>fold==null?'không':fold+'°'
 function paintPanel(){
  return '<div class="row ams">'+colors().map((c,i)=>'<button class="'+(slot===i?'picked':'')+'" data-brush="'+i+'"><i style="background:'+c+'"></i>'+(i+1)+'</button>').join('')+'</div>'+
   '<div class="seg">'+[['Cọ','Tô theo nét kéo'],['Đổ màu','Bấm một lần để tô cả vùng']].map(([t,h],i)=>'<button class="'+(+bucket===i?'on':'')+'" data-bucket="'+i+'" title="'+h+'">'+t+'</button>').join('')+'</div>'+
   (bucket?'<label class="field"><span>Nếp gấp</span><input type="range" id="foldSize" min="5" max="95" step="5" value="'+(fold??95)+'"><b id="foldText">'+foldText()+'</b></label><div class="note">Bấm vào một vùng. Màu lan tới nếp gấp sắc hơn góc này hoặc tới viền màu khác. Nếu lan quá rộng, giảm góc hoặc dùng cọ vẽ kín viền rồi đổ màu bên trong.</div>'
    :'<label class="field"><span>Cỡ cọ</span><input type="range" id="brushSize" min=".2" max="20" step=".2" value="'+radius+'"><b id="brushText">'+radius+' mm</b></label>')+
   '<button id="fillAll">Tô cả vật thể bằng khe '+(slot+1)+'</button>'
 }
 function objectPanel(s){
  const list=Array.from({length:count},(_,i)=>i),cell=(key,i,v,extra='')=>'<input type="number" step="any" aria-label="'+key+' '+'XYZ'[i]+'" value="'+v+'" data-'+key+'="'+i+'" '+extra+'>'
  return '<div class="grid"><span></span><em>X</em><em>Y</em><em>Z</em><span></span>'+
   '<span>Vị trí</span>'+s.center.map((v,i)=>cell('pos',i,round(v))).join('')+'<input type="number" value="0" disabled aria-label="Z luôn chạm bàn"><small>mm</small>'+
   '<span>Góc xoay</span>'+s.rotation.map((v,i)=>cell('rot',i,round(v,1))).join('')+'<small>°</small>'+
   '<span>Kích thước</span>'+s.size.toArray().map((v,i)=>cell('size',i,round(v),'min="0.1"')).join('')+'<small>mm</small>'+
   '<span>Xoay 90°</span>'+[0,1,2].map(i=>'<button data-turn="'+i+'">+'+'XYZ'[i]+'</button>').join('')+'<small></small></div>'+
   '<div class="lines"><span></span><label class="row"><input type="checkbox" id="linked" '+(linked?'checked':'')+'>Khóa tỉ lệ khi đổi kích thước</label>'+
   '<span>Khe nhựa</span><div class="row ams">'+colors().map((c,i)=>'<button class="'+(s.slot===i?'picked':'')+'" data-ams="'+i+'"><i style="background:'+c+'"></i>'+(i+1)+'</button>').join('')+'<button data-ams="-1" title="Theo màu đã tô" class="'+(s.slot==null?'picked':'')+'">Đã tô</button></div>'+
   '<span>Tấm in</span><div class="row"><select id="transfer" aria-label="Chuyển tấm">'+list.map(n=>'<option value="'+n+'" '+(n===active?'selected':'')+'>PEI '+(n+1)+'</option>').join('')+'</select><button id="centerObj">Căn giữa</button><button id="unrotate">Góc về 0</button></div></div>'+
   '<div class="row actions"><button id="copyObj" title="Ctrl + D">Nhân bản</button><button id="splitObj">Tách mẫu…</button><button id="removeObj" title="Delete">Xóa</button></div>'
 }
 const edits=['shape','paint','pose']
 function panel(){
  const group=objects(),s=selected
  const invalid=group.some(o=>!fits(o,active,o.center)||o.size.z>256.001)
  if(pose.object&&pose.object!==s)pose.drop()
  if(!enabled())return
  $('slice').disabled=$('save').disabled=invalid||!group.length||pose.dirty()
  $('undo').disabled=!past.length&&!pose.undoable;$('redo').disabled=!future.length
  $('stats').textContent=s?s.size.toArray().map(v=>v.toFixed(1)).join(' × ')+' mm':'PEI '+(active+1)+' · trống'
  if(!shown())return
  const list=Array.from({length:count},(_,i)=>i),title=tools.find(t=>t[0]===tool)
  $('panel').innerHTML='<div id="layout"><div id="plateTabs">'+list.map(n=>'<button data-bed="'+n+'" class="'+(n===active?'on':'')+'">PEI '+(n+1)+' <small>('+items.filter(o=>o.plate===n).length+')</small>'+chips([0,1,2,3].filter(i=>items.some(o=>o.plate===n&&slotsOf(o).includes(i))))+'</button>').join('')+'<button id="addBed" title="Thêm tấm">+</button>'+(count>1&&!group.length?'<button id="dropBed">Xóa tấm</button>':'')+(group.length>1?'<button id="arrange">Tự xếp</button>':'')+'</div>'+
   (items.length?'<div class="table">'+items.map(o=>'<button class="object '+(o===s?'picked':'')+'" data-object="'+o.index+'" title="'+esc(o.name)+'">'+chips(slotsOf(o))+'<span>'+esc(o.name)+'</span><small>'+(o.health&&!o.health.closed?'lưới lỗi · ':'')+'PEI '+(o.plate+1)+'</small></button>').join('')+'</div>':'')+
   '<div class="row"><button id="addModel">Thêm tệp…</button><button id="openLibrary">Thư viện…</button>'+(items.length>1&&new Set(items.flatMap(slotsOf)).size>1?'<button id="sortColour" title="Mỗi tấm một màu nhựa, vật nhiều màu gom riêng">Xếp theo màu</button>':'')+'</div>'+
   (invalid?'<div class="note warn">Vượt khổ A1 hoặc quá sát nhau. Đổi cỡ, dời hoặc tách mẫu.</div>':'')+
   (s?healthNote(s):'')+
   (s?'<h3>'+(edits.includes(tool)?title[2]:'Thuộc tính')+'<span class="grow"></span>'+(edits.includes(tool)?'<button class="inline" data-go="select">Xong</button>':'')+'</h3>'+(tool==='shape'?shapePanel():tool==='paint'?paintPanel():tool==='pose'?posePanel(s):objectPanel(s)):'<div class="note">Tấm trống. Thêm tệp hoặc kéo vật thể từ tấm khác sang.</div>')+
   '<h3>Màu nhựa trong AMS</h3><div class="row">'+colors().map((c,i)=>'<input type="color" aria-label="Khe '+(i+1)+'" title="Khe '+(i+1)+'" data-swatch="'+i+'" value="'+c+'">').join('')+'</div></div>'
  icon.draw?.()
  const bind=(key,fn,event='onclick')=>document.querySelectorAll('[data-'+key+']').forEach(el=>el[event]=()=>fn(+el.dataset[key],el.value,el))
  const on=(id,fn)=>{const el=$(id);if(el)el.onclick=fn}
  on('addModel',()=>add());on('openLibrary',library)
  on('arrange',()=>{if(!arrange(group))return notice('Không đủ chỗ','Hãy chuyển bớt vật thể sang tấm khác.');refresh()})
  on('sortColour',sortByColour)
  on('addBed',()=>{active=count++;selected=null;refresh(true)})
  on('dropBed',()=>{items.forEach(o=>{if(o.plate>active)o.plate--});count--;active=Math.min(active,count-1);selected=objects()[0];refresh(true)})
  bind('bed',choose)
  bind('object',i=>{selected=items.find(o=>o.index===i);active=selected.plate;shape.clear();refresh(false,false)})
  bind('swatch',(i,c)=>{editPalette(i,c);items.forEach(tint);refresh()},'onchange')
  if(!s)return
  bind('go',(_,__,el)=>setTool(el.dataset.go))
  on('mendObj',()=>mend(s));on('rebuildObj',()=>rebuild(s))
  on('copyObj',duplicate);on('splitObj',()=>split(s));on('removeObj',remove)
  on('centerObj',()=>{if(transfer(s,active,[128,128]))refresh();else notice('Không thể căn giữa','Có vật khác ở tâm. Hãy chuyển vật đó hoặc tự xếp cả tấm.')})
  bind('ams',i=>{s.slot=i===-1?null:i;tint(s);refresh()})
  bind('pos',(i,v)=>{const p=s.center.slice();p[i]=+v;refresh(false,transfer(s,active,p))},'onchange')
  bind('size',(i,v)=>{
   const f=100*v/s.size.getComponent(i);if(!(f>0))return panel()
   resizeTo(s,linked?[f,f,f]:[0,1,2].map(k=>k===i?f:100))
  },'onchange')
  bind('rot',(i,v)=>rotate(s,s.rotation.map((a,j)=>j===i?+v%360:a)),'onchange')
  bind('turn',i=>rotate(s,s.rotation.map((a,j)=>j===i?(a+90)%360:a)))
  on('unrotate',()=>rotate(s,[0,0,0]))
  const link=$('linked');if(link)link.onchange=()=>{linked=link.checked}
  const move=$('transfer');if(move)move.onchange=e=>{const n=+e.target.value;if(fitOn(s,n)){active=n;refresh()}else{notice('Không đủ chỗ','Tấm này đã đầy.');refresh(false,false)}}
  // Shape tool
  bind('cut',i=>{shape.state.cut=!!i;if(i&&shape.state.size[2]<1)shape.state.size[2]=1;shape.rebuild();attach();panel()})
  bind('shape',i=>{shape.state.kind=i;if(i===2||!shape.state.points.length)shape.state.points=[];if(i===2)shape.clear();shape.rebuild();attach();panel()})
  bind('ghost',(_,__,el)=>{shape.mode=el.dataset.ghost;attach();panel()})
  bind('dim',(i,v)=>{if(+v>=.2)shape.state.size[i]=+v;shape.rebuild();attach();panel()},'onchange')
  on('through',()=>{shape.state.size[2]=Math.ceil(s.size.length());shape.rebuild();attach();panel()})
  on('applyShape',commitShape);on('dropShape',()=>{shape.clear();attach();panel()})
  // Pose
  bind('bend',(_,__,el)=>{pose.state.mode=el.dataset.bend;attach();panel()})
  const reach=$('reach');if(reach)reach.oninput=()=>{pose.state.reach=+reach.value>=100?null:reach.value/100;$('reachText').textContent=reachText();if(pose.dirty())pose.solve()}
  const grip=$('gripSize');if(grip)grip.oninput=()=>{pose.resize(+grip.value);$('gripText').textContent=round(+grip.value,1)+' mm'}
  const base=$('keepBase');if(base)base.onchange=()=>{pose.state.base=base.checked;if(pose.dirty())pose.solve()}
  on('applyPose',applyPose);on('dropPin',()=>pose.remove());on('dropPose',()=>{pose.drop();attach();panel()})
  // Brush
  bind('brush',i=>{slot=i;panel()})
  const size=$('brushSize');if(size)size.oninput=()=>{radius=+size.value;$('brushText').textContent=radius+' mm'}
  bind('bucket',i=>{bucket=!!i;ring.visible=false;panel();draw()})
  const bend=$('foldSize');if(bend)bend.oninput=()=>{fold=+bend.value>90?null:+bend.value;$('foldText').textContent=foldText()}
  on('fillAll',()=>{s.slot=slot;tint(s);refresh()})
 }
 function choose(n){active=n;selected=objects()[0];shape.clear();refresh(false,false)}
 const ray=new T.Raycaster(),plane=new T.Plane(new T.Vector3(0,0,1),0)
 function aim(e){
  const b=canvas.getBoundingClientRect()
  ray.setFromCamera(new T.Vector2((e.clientX-b.left)/b.width*2-1,1-(e.clientY-b.top)/b.height*2),cam)
 }
 function intersect(e){aim(e);return ray.ray.intersectPlane(plane,new T.Vector3())}
 function touch(e){
  aim(e)
  const hit=ray.intersectObjects(items.map(o=>o.node),false)[0];if(!hit)return null
  const normal=hit.face.normal.clone().transformDirection(hit.object.matrixWorld)
  if(normal.dot(ray.ray.direction)>0)normal.negate()
  return {o:items.find(t=>t.node===hit.object),point:hit.point,face:hit.faceIndex,normal}
 }
 function under(p){
  return beds.findIndex((b,n)=>{const v=p.clone().sub(origin(n));return v.x>=0&&v.y>=0&&v.x<=256&&v.y<=256})
 }
 function brush(e){
  if(bucket)return
  const h=touch(e);ring.visible=!!h
  if(h){ring.position.copy(h.point);ring.scale.setScalar(radius);ring.material.color.set(colors()[slot])}
  if(h&&stroke&&h.o===stroke.o){
   const o=h.o,p=o.node.worldToLocal(h.point.clone()),v=o.node.geometry.attributes.position.array,n=o.node.geometry.attributes.normal.array
   const dir=ray.ray.direction.clone().applyQuaternion(o.node.quaternion.clone().invert()),attr=o.node.geometry.attributes.color
   const c=new T.Color(colors()[slot]).toArray().map(v=>Math.round(Math.max(.018,v)*255)),rr=radius*radius
   for(let i=0;i<o.paint.length;i++){
    if(o.paint[i]===slot)continue
    const k=i*9
    if(i!==h.face){
     const x=(v[k]+v[k+3]+v[k+6])/3-p.x;if(Math.abs(x)>radius)continue
     const y=(v[k+1]+v[k+4]+v[k+7])/3-p.y,z=(v[k+2]+v[k+5]+v[k+8])/3-p.z
     // Stay on the visible side: no painting through thin walls.
     if(x*x+y*y+z*z>rr||n[k]*dir.x+n[k+1]*dir.y+n[k+2]*dir.z>=0||Math.abs(x*dir.x+y*dir.y+z*dir.z)>radius*.55)continue
    }
    o.paint[i]=slot;stroke.faces.set(i,slot)
    for(let q=k;q<k+9;q+=3){attr.array[q]=c[0];attr.array[q+1]=c[1];attr.array[q+2]=c[2]}
   }
   attr.needsUpdate=true
  }
  draw()
 }
 // Drag the picked pin in the plane that faces the viewer.
 function slide(g,e){
  if(!g.ready){g.last={clientX:e.clientX,clientY:e.clientY};return}
  if(pose.state.mode==='turn'||!g.moving&&Math.hypot(e.clientX-g.x,e.clientY-g.y)<4)return
  if(!g.moving){
   if(g.old)pose.begin()
   g.moving=true;g.plane=new T.Plane().setFromNormalAndCoplanarPoint(g.view,pose.place())
   aim({clientX:g.x,clientY:g.y});g.offset=pose.place().sub(ray.ray.intersectPlane(g.plane,new T.Vector3())??pose.place())
  }
  aim(e);const p=ray.ray.intersectPlane(g.plane,new T.Vector3())
  if(p)pose.move(p.add(g.offset))
 }
 canvas.addEventListener('pointerdown',e=>{
  if(!visible||!enabled()||e.button||handles?.axis)return
  if(e.shiftKey)return
  const own=()=>{e.stopImmediatePropagation();canvas.setPointerCapture(e.pointerId);ctrl.enabled=false}
  if(tool==='paint'||tool==='shape'||tool==='face'){
   const h=touch(e);if(!h)return
   own();if(selected!==h.o){selected=h.o;active=h.o.plate;highlight()}
   if(tool==='paint'&&bucket)grab={id:e.pointerId,mode:'fill',hit:h}
   else if(tool==='paint'){
    let base=null
    if(h.o.slot!=null){base=h.o.slot;h.o.paint.fill(base);h.o.slot=null;tint(h.o)}
    stroke={o:h.o,faces:new Map(),base};grab={id:e.pointerId,mode:tool};brush(e)
   }else if(tool==='face')grab={id:e.pointerId,mode:tool,normal:h.normal}
   else{grab={id:e.pointerId,mode:tool};shape.state.kind===2?shape.begin(h.point,h.normal):shape.place(h.point,h.normal)}
   return
  }
  if(tool==='pose'){
   aim(e)
   const old=pose.object&&pose.hit(ray),h=old?null:touch(e);if(!old&&!h)return
   if(h&&pose.dirty()&&h.o!==pose.object)return status('Áp dụng hoặc bỏ dáng hiện tại trước khi sang mẫu khác.')
   own();grab={id:e.pointerId,mode:tool,old,hit:h,x:e.clientX,y:e.clientY,view:ray.ray.direction.clone(),ready:false}
   const own_=grab
   if(old){pose.pick(old);grab.ready=true;return}
   if(selected!==h.o){selected=h.o;active=h.o.plate;highlight()}
   pose.open(h.o).then(ok=>{
    if(!ok)return
    if(!pose.state.size)pose.state.size=round(Math.max(...h.o.size.toArray())*.08,1)
    pose.add(h.point,h.face);own_.ready=true
    if(own_.last)slide(own_,own_.last)
    if(own_.done){attach();panel()}
   }).catch(err=>notice('Không chỉnh dáng được',esc(String(err?.message??err))))
   return
  }
  const p=intersect(e);if(!p)return
  const o=touch(e)?.o
  if(!o)return
  own();selected=o;active=o.plate
  grab={o,id:e.pointerId,delta:origin(o.plate).add(new T.Vector3(...o.center,0)).sub(p)}
  highlight()
 },events)
 canvas.addEventListener('pointermove',e=>{
  if(visible&&enabled()){
   const p=intersect(e),n=p?under(p):-1,v=n>=0?p.sub(origin(n)):null
   $('cursor').textContent=v?'X '+v.x.toFixed(1)+'  Y '+v.y.toFixed(1):''
  }
  if(!grab&&tool==='paint'&&visible&&enabled()&&performance.now()-lastPaint>25){lastPaint=performance.now();brush(e);return}
  if(!grab||grab.id!==e.pointerId)return
  if(grab.mode==='paint')return brush(e)
  if(grab.mode==='shape'){
   if(shape.state.kind===2){aim(e);shape.sketch(ray.ray)}
   else{const h=touch(e);if(h?.o===selected)shape.place(h.point,h.normal)}
   return
  }
  if(grab.mode==='pose')return slide(grab,e)
  if(grab.mode)return
  const p=intersect(e);if(!p)return
  const {o,delta}=grab;const q=p.add(delta)
  o.node.position.copy(q).add(o.shift)
  const n=under(q),v=n>=0?q.clone().sub(origin(n)):null
  outline.box.setFromCenterAndSize(new T.Vector3(q.x,q.y,o.size.z/2),o.size)
  outline.material.color.set(n>=0&&fits(o,n,[v.x,v.y])?0xf0841c:0xd92c1c)
  draw()
 },events)
 function pour(o,face){
  return task('Đang đổ màu…',async()=>{
   const raw=await invoke('fill_region',{index:o.index,base:o.slot,face,slot,fold})
   const faces=new Uint32Array(raw instanceof ArrayBuffer?raw:Uint8Array.from(raw).buffer)
   if(!faces.length)return status('Vùng này đã dùng khe '+(slot+1)+'.')
   if(o.slot!=null){o.paint.fill(o.slot);o.slot=null}
   for(const f of faces)o.paint[f]=slot
   o.version=++o.last;tint(o);refresh()
   status('Đã đổ khe '+(slot+1)+' cho '+amount(100*faces.length/o.paint.length)+'% số mặt · Ctrl + Z để hoàn tác')
  })
 }
 async function release(e){
  if(!grab||grab.id!==e.pointerId)return
  const last=grab,{o,delta,mode,normal,hit}=grab;grab=null;ctrl.enabled=true
  if(mode==='pose'){last.done=true;if(last.ready){attach();panel()}return}
  if(mode==='fill')return e.type==='pointerup'?pour(hit.o,hit.face):undefined
  if(mode==='paint'){
   const s=stroke;stroke=null
   if(!s.faces.size&&s.base==null)return
   return task('Lưu nét tô…',async()=>{
    await invoke('paint_object',{index:s.o.index,base:s.base,faces:[...s.faces]})
    s.o.version=++s.o.last;refresh()
   })
  }
  if(mode==='shape'){
   if(shape.state.kind===2&&!shape.finish())status('Nét quá ngắn. Giữ chuột và vẽ một vòng.')
   attach();panel();return
  }
  if(mode==='face'){
   if(e.type!=='pointerup')return
   const q=new T.Quaternion().setFromUnitVectors(normal,new T.Vector3(0,0,-1))
   turn(selected,q.multiply(selected.node.quaternion));setTool('select');return
  }
  outline.material.color.set(0xf0841c)
  const q=intersect(e)?.add(delta),n=q?under(q):-1
  let changed=false
  if(n>=0&&e.type==='pointerup'){
    const v=q.sub(origin(n))
    if(n!==o.plate||Math.hypot(v.x-o.center[0],v.y-o.center[1])>.05)changed=transfer(o,n,[v.x,v.y])
  }
  refresh(false,changed)
 }
 for(const type of ['pointerup','pointercancel','lostpointercapture'])canvas.addEventListener(type,release,events)
 return {sortByColour,load,add,magnetTrial,replace,values,checkSize,setTool,key,undo,redo,focus,overview,get number(){return active+1},get origin(){return origin(active)},get modified(){return modified},get selected(){return selected},
  nodes:()=>objects().map(o=>o.node),tallest:()=>Math.max(1,...objects().map(o=>o.size.z)),
  saved(){modified=false},panel,showBeds(v){bedsOn=v;beds.forEach(b=>b.visible=v);draw()},tint(){items.forEach(tint);draw()},
  hide(){if(pose.dirty())status('Đã bỏ dáng chưa áp dụng.');pose.drop();visible=false;root.visible=false;ctrl.enabled=true;grab=null;attach()},
  show(fit=true){visible=true;root.visible=true;items.forEach(tint);refresh(fit,false)},
  dispose(){
   alive.abort();ctrl.enabled=true;beds.forEach(disposeBed)
   const all=new Set(items);for(const s of [...past,...future,now])for(const {o} of s.items)all.add(o)
   for(const o of all){o.node.geometry.dispose();o.node.material.dispose()}
   if(handles){handles.detach();scene.remove(handles.getHelper());handles.dispose()}
   pose.dispose();shape.dispose();outline.dispose();scene.remove(root)
  }
 }
}
