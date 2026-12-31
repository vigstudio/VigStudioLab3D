import * as T from 'three'
// Pins on the model: a click holds a spot, a drag bends the model towards the mouse.
// The engine solves in short turns, so the model keeps settling while the mouse rests.
const HOLD=0x2f7fd1,MOVE=0xf0841c
export function poseTool({root,draw,invoke,changed,fail}){
 const state={mode:'drag',reach:.4,size:0,base:true}
 const group=new T.Group(),ball=new T.SphereGeometry(1,20,12),node=new T.Object3D()
 root.add(group,node)
 let o=null,original=null,faces=null,pins=[],picked=null,past=[],session=0,busy=false,again=false,start=null,idle=[]
 const sleep=()=>{idle.splice(0).forEach(f=>f())}
 const copy=()=>pins.map(p=>({...p,to:p.to.clone(),now:p.now.clone(),turn:p.turn?.clone()??null}))
 const dirty=()=>pins.some(p=>p.moved)
 function mark(){
  while(group.children.length>pins.length)group.remove(group.children.at(-1))
  while(group.children.length<pins.length){
   const m=new T.Mesh(ball,new T.MeshBasicMaterial({depthTest:false,transparent:true}));m.renderOrder=6;group.add(m)
  }
  const unit=o?Math.max(...o.size.toArray())*.012:1
  pins.forEach((p,i)=>{
   const m=group.children[i],on=p===picked
   m.position.copy(o.node.localToWorld(p.to.clone())).sub(root.position)
   m.scale.setScalar(unit*(on?1.5:1));m.material.color.set(p.moved?MOVE:HOLD);m.material.opacity=on?1:.8
  })
  if(picked&&!start)node.position.copy(group.children[pins.indexOf(picked)].position)
  draw()
 }
 function shape(v){
  const g=o.node.geometry,p=g.attributes.position.array,n=g.attributes.normal.array
  for(let f=0,k=0;f<faces.length;f+=3,k+=9){
   for(let c=0;c<3;c++){const s=faces[f+c]*3;p[k+c*3]=v[s];p[k+c*3+1]=v[s+1];p[k+c*3+2]=v[s+2]}
   const ax=p[k+3]-p[k],ay=p[k+4]-p[k+1],az=p[k+5]-p[k+2],bx=p[k+6]-p[k],by=p[k+7]-p[k+1],bz=p[k+8]-p[k+2]
   const x=ay*bz-az*by,y=az*bx-ax*bz,z=ax*by-ay*bx,l=Math.hypot(x,y,z)||1
   for(let c=k;c<k+9;c+=3){n[c]=x/l;n[c+1]=y/l;n[c+2]=z/l}
  }
  g.attributes.position.needsUpdate=g.attributes.normal.needsUpdate=true;g.boundingSphere=g.boundingBox=null
 }
 const buffer=raw=>raw instanceof ArrayBuffer?raw:Uint8Array.from(raw).buffer
 const rules=()=>({reach:state.reach==null?null:state.reach*Math.max(...o.size.toArray()),base:state.base})
 const message=()=>pins.map(p=>({at:p.at.toArray(),to:p.to.toArray(),turn:p.turn?.toArray()??null,moved:p.moved,size:p.size}))
 async function solve(){
  if(busy){again=true;return}
  busy=true;const own=session
  try{
   do{
    again=false
    const sent=pins,raw=buffer(await invoke('pose_move',{pins:message(),rules:rules()}))
    if(own!==session)break
    const [rest,count]=new Uint32Array(raw,0,2),q=new Float32Array(raw,8,count*4)
    if(sent===pins)pins.forEach((p,i)=>{if(i<count)p.now.fromArray(q,i*4)})
    shape(new Float32Array(raw,8+count*16));draw()
    if(!rest)again=true
   }while(again&&own===session)
  }catch(e){if(own===session)fail(e)}
  busy=false
  if(again&&o&&own!==session)solve();else sleep()
 }
 // Put the untouched geometry back.
 function drop(){
  if(!o)return
  session++;const g=o.node.geometry;o.node.geometry=original;if(g!==original)g.dispose()
  o=original=faces=picked=start=null;pins=[];past=[];again=false;mark();invoke('pose_end').catch?.(()=>{})
 }
 async function open(target){
  if(o===target)return true
  drop()
  const own=++session,raw=buffer(await invoke('pose_begin',{index:target.index,rotation:target.rotation}))
  if(own!==session)return false
  const [nv,ni]=new Uint32Array(raw,0,2)
  o=target;faces=new Uint32Array(raw,8+nv*12,ni);original=o.node.geometry
  const g=new T.BufferGeometry()
  for(const [k,a] of Object.entries(original.attributes))g.setAttribute(k,a.clone())
  o.node.geometry=g
  return true
 }
 const save=()=>{past.push(copy());if(past.length>50)past.shift()}
 function edited(){mark();solve();changed()}
 return {state,node,open,drop,dirty,mark,solve,
  get object(){return o},get pins(){return pins},get picked(){return picked},get undoable(){return past.length>0},
  // The pin under the mouse, if any.
  hit(ray){
   const h=ray.intersectObjects(group.children,false)[0];return h?pins[group.children.indexOf(h.object)]:null
  },
  pick(p){picked=p;mark()},
  // A new pin on face `face` at world point `point`, traced back to the untouched model.
  add(point,face){
   save()
   const at=o.node.worldToLocal(point.clone()),corner=a=>[0,1,2].map(c=>new T.Vector3().fromArray(a,face*9+c*3))
   const w=T.Triangle.getBarycoord(at,...corner(o.node.geometry.attributes.position.array),new T.Vector3())??new T.Vector3(1,0,0)
   const src=corner(original.attributes.position.array),rest=new T.Vector3()
   src.forEach((v,i)=>rest.addScaledVector(v,w.getComponent(i)))
   const bent=rest.distanceTo(at)>.05
   // On a bent spot the pin holds the place it has now.
   picked={at:rest,to:bent?at:rest.clone(),turn:null,now:new T.Quaternion(),moved:bent,size:state.size}
   pins=[...pins,picked];mark();return picked
  },
  begin(){save();pins=copy();picked=pins[past.at(-1).findIndex((_,i)=>past.at(-1)[i].at===picked.at)]??pins.at(-1);return picked},
  move(point){picked.to=o.node.worldToLocal(point.clone());picked.moved=true;mark();solve()},
  place:()=>o.node.localToWorld(picked.to.clone()),
  edited,
  // Turning with the ring starts from the way the pin already leans.
  hold(){this.begin();picked.turn=picked.turn??picked.now.clone();node.quaternion.identity();node.updateMatrixWorld();start=picked.turn.clone()},
  follow(){
   const world=o.node.quaternion,by=world.clone().invert().multiply(node.quaternion).multiply(world)
   picked.turn=by.multiply(start).normalize();picked.moved=true;mark();solve()
  },
  letGo(){start=null;node.quaternion.identity();edited()},
  remove(){if(!picked)return;save();pins=pins.filter(p=>p!==picked);picked=pins.at(-1)??null;edited()},
  undo(){pins=past.pop();picked=pins.at(-1)??null;edited()},
  resize(v){state.size=v;if(picked){picked.size=v;solve()}},
  settled:()=>busy?new Promise(r=>idle.push(r)):Promise.resolve(),
  dispose(){drop();ball.dispose();group.children.forEach(m=>m.material.dispose());root.remove(group,node)}
 }
}
