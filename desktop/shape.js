import * as T from 'three'
// Shapes are placed straight on the model: click a face, drag, adjust, Enter.
export const kinds=[[0,'box','Hộp'],[1,'cylinder','Trụ'],[4,'circle','Cầu'],[5,'cone','Nón'],[2,'pencil','Vẽ tay']]
const Z=new T.Vector3(0,0,1)
// Keep one side level so boxes do not spin while sliding over the model.
export function facing(n){
 const up=Math.abs(n.z)<.95?Z:new T.Vector3(0,1,0)
 const x=up.clone().cross(n).normalize(),y=n.clone().cross(x)
 return new T.Quaternion().setFromRotationMatrix(new T.Matrix4().makeBasis(x,y,n))
}
export function shapeTool({root,draw}){
 const material=new T.MeshStandardMaterial({transparent:true,opacity:.62,roughness:.6,side:T.DoubleSide,depthWrite:false})
 const state={kind:0,cut:false,size:[12,12,4],points:[],anchor:null}
 const node=new T.Mesh(new T.BufferGeometry(),material)
 const trail=new T.Line(new T.BufferGeometry(),new T.LineBasicMaterial({color:0xe2452c,depthTest:false}))
 trail.frustumCulled=false;trail.renderOrder=5
 node.visible=trail.visible=false;root.add(node,trail)
 // Cuts start 1 mm above the face so a curved surface is opened cleanly.
 const height=()=>state.size[2]+(state.cut&&state.kind!==4?1:0)
 const offset=()=>state.kind===4?0:state.cut?.5-state.size[2]/2:state.size[2]/2-Math.min(.6,state.size[2]/2)
 function solid(){
  const [w,d]=state.size,h=height()
  if(state.kind===0)return new T.BoxGeometry(w,d,h)
  if(state.kind===4)return new T.SphereGeometry(1,40,24).scale(w/2,d/2,h/2)
  if(state.kind===2){
   if(state.points.length<3)return new T.BufferGeometry()
   return new T.ExtrudeGeometry(new T.Shape(state.points.map(p=>new T.Vector2(...p))),{depth:h,bevelEnabled:false}).translate(0,0,-h/2)
  }
  const top=state.kind===5&&!state.cut?0:1,low=state.kind===5&&state.cut?0:1
  return new T.CylinderGeometry(top,low,h,64).rotateX(Math.PI/2).scale(w/2,d/2,1)
 }
 function rebuild(){
  node.geometry.dispose();node.geometry=solid();node.scale.set(1,1,1)
  material.color.set(state.cut?0xe0402a:0x3b86cf);material.depthTest=!state.cut
  node.visible=!!state.anchor&&(state.kind!==2||state.points.length>2)
  if(state.anchor)node.position.copy(state.anchor).add(Z.clone().applyQuaternion(node.quaternion).multiplyScalar(offset()))
  draw()
 }
 return {state,node,rebuild,
  clear(){state.anchor=null;state.points=[];trail.visible=false;rebuild()},
  place(point,normal){state.anchor=point.clone();node.quaternion.copy(facing(normal));rebuild()},
  // Drawing happens on the plane of the first touched face.
  begin(point,normal){
   state.anchor=point.clone();node.quaternion.copy(facing(normal));state.points=[[0,0]]
   this.plane=new T.Plane().setFromNormalAndCoplanarPoint(normal,point);trail.visible=true;rebuild()
  },
  sketch(ray){
   const hit=ray.intersectPlane(this.plane,new T.Vector3());if(!hit)return
   const q=hit.sub(state.anchor).applyQuaternion(node.quaternion.clone().invert())
   const last=state.points.at(-1)
   if(state.points.length<1024&&Math.hypot(q.x-last[0],q.y-last[1])>.15)state.points.push([q.x,q.y])
   const lift=Z.clone().applyQuaternion(node.quaternion).multiplyScalar(.3)
   trail.geometry.dispose()
   trail.geometry=new T.BufferGeometry().setFromPoints(state.points.map(p=>new T.Vector3(...p,0).applyQuaternion(node.quaternion).add(state.anchor).add(lift)))
   draw()
  },
  finish(){trail.visible=false;
   // A few fast mouse samples are enough as long as they enclose some area.
   const a=state.points,ok=a.length>2&&Math.abs(a.reduce((s,p,i)=>{const q=a[(i+1)%a.length];return s+p[0]*q[1]-q[0]*p[1]},0))>2;if(!ok){state.anchor=null;state.points=[]}rebuild();return ok},
  // Handles change the node; fold their scale back into millimetres.
  absorb(){
   const s=node.scale
   if(state.kind===2)state.points=state.points.map(p=>[p[0]*s.x,p[1]*s.y])
   state.size=state.size.map((v,i)=>Math.max(.2,+(v*Math.abs(s.getComponent(i))).toFixed(2)))
   const keep=offset()
   state.anchor=node.position.clone().sub(Z.clone().applyQuaternion(node.quaternion).multiplyScalar(keep))
   rebuild()
  },
  // `to` maps world coordinates to the pose used by the engine.
  operation(index,rotation,to){
   node.updateMatrixWorld()
   const e=new T.Matrix4().multiplyMatrices(to,node.matrixWorld).elements
   return {index,rotation,kind:state.kind,cut:state.cut,size:[state.size[0],state.size[1],height()],matrix:[0,1,2,4,5,6,8,9,10,12,13,14].map(i=>e[i]),points:state.kind===2?state.points:[]}
  },
  dispose(){node.geometry.dispose();material.dispose();trail.geometry.dispose();trail.material.dispose()}
 }
}
