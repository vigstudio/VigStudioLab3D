import * as T from 'three'
import assert from 'node:assert/strict'
import {workspace} from './workspace.js'
const ids=new Map(),handlers={},buttons={}
const element=id=>{if(!ids.has(id))ids.set(id,{});return ids.get(id)}
global.document={getElementById:element,querySelectorAll(selector){
 const k=selector.slice(6,-1)
 return buttons[k]=[0,1,2,3].map(v=>({dataset:{[k]:v},classList:{toggle(){}}}))
},createElement:()=>({getContext:()=>({scale(){},translate(){},fillRect(){},fillText(){}})})}
const canvas={addEventListener(name,fn){handlers[name]=fn},getBoundingClientRect:()=>({left:0,top:0,width:600,height:300}),setPointerCapture(){}}
const cam=new T.OrthographicCamera(0,600,300,0,.1,2000)
cam.position.z=800;cam.updateMatrixWorld()
const scene=new T.Scene(),bed=new T.Group()
bed.add(new T.Mesh(new T.BoxGeometry(256,256,3),new T.MeshBasicMaterial()))
const cube=new T.BoxGeometry(52,20,10)
const buf=new ArrayBuffer(8+cube.attributes.position.array.byteLength+cube.index.count*4+cube.index.count/3)
new Uint32Array(buf,0,2).set([cube.attributes.position.count,cube.index.count])
new Float32Array(buf,8,cube.attributes.position.count*3).set(cube.attributes.position.array)
new Uint32Array(buf,8+cube.attributes.position.array.byteLength,cube.index.count).set(cube.index.array)
const paint=new Uint8Array(buf,8+cube.attributes.position.array.byteLength+cube.index.count*4)
let answer=[],health=null,calls=[]
let stale=0
const noop=()=>{}
const w=workspace({scene,cam,bed,canvas,ctrl:{},draw:noop,colors:()=>['#ffffff','#aaaaaa','#333333','#000000'],invoke:async(name,args)=>{calls.push([name,args]);return name==='check_object'?health:name==='fill_region'?new Uint32Array([0,1]).buffer:buf.slice(0)},notice:assert.fail,status:noop,esc:s=>s,ask:async()=>answer,frame:noop,invalidate:()=>stale++,save:noop,cut:noop,enabled:()=>true,task:(_,f)=>f()})
await w.load(['A'],true)
assert.deepEqual(w.values()[0].center,[128,128])
buttons.ams[2].onclick();buttons.turn[1].onclick()
const event=(type,x)=>handlers[type]({type,clientX:x,clientY:172,pointerId:1,button:0,stopImmediatePropagation:noop})
event('pointerdown',128);event('pointermove',424);event('pointerup',424)
assert.equal(w.number,2)
assert.deepEqual(w.values(),[{index:0,slot:2,rotation:[0,90,0],center:[128,128]}])
await w.load(['B'])
assert.equal(w.values().length,2)
const orig=w.values()[1].center
assert.notDeepEqual(orig,[128,128])
buttons.bed[0].onclick();assert.equal(w.values().length,0)
buttons.bed[1].onclick();assert.equal(w.values().length,2)
// Undo and redo must drop the sliced result, or an old plate could be printed.
const before=stale;await w.undo();assert.ok(stale>before)
const same=stale;buttons.bed[1].onclick();assert.equal(stale,same)
buttons.bed[0].onclick();assert.equal(stale,same+1);buttons.bed[1].onclick()
const later=stale;await w.redo();assert.ok(stale>later)
await w.replace(w.selected,['C','D'])
assert.equal(new Set(w.values().map(v=>v.index)).size,w.values().length)
// Sorting by colour. Painted objects stay together unless the user merges slivers.
const plates=()=>{const out=[];for(let n=0;n<buttons.bed.length;n++){try{buttons.bed[n].onclick()}catch{break}
 if(w.number===n+1&&w.values().length)out.push(w.values())}return out}
buttons.bed[0].onclick()
paint.fill(1);await w.load(['One','One more']);paint[0]=3;await w.load(['Sliver'])
const total=plates().flat().length
await w.sortByColour()
let sorted=plates()
assert.equal(sorted.flat().length,total)
const index=Math.max(...sorted.flat().map(v=>v.index)),home=i=>sorted.findIndex(p=>p.some(v=>v.index===i))
assert.equal(home(index-1),home(index-2));assert.notEqual(home(index),home(index-1))
assert.equal(sorted.flat().find(v=>v.index===index).slot,null)
await w.undo();assert.equal(plates().flat().length,total)
w.dispose()
// Broken files are reported, mended as a new version, and undone with the report.
health={open:9,holes:3,turned:2,inverted:0,crowded:0,joined:0,invented:.09,steps:224}
await w.load(['Hở'],false,null,true)
const text=()=>element('panel').innerHTML
assert.match(text(),/3 lỗ hở, 2 mặt ngược/);assert.match(text(),/lưới lỗi/)
health=null;calls=[];await element('mendObj').onclick()
assert.deepEqual(calls.map(c=>c[0]),['mend_object','check_object']);assert.equal(calls[0][1].rebuild,false)
assert.match(text(),/9% bề mặt/);assert.doesNotMatch(text(),/lưới lỗi/);assert.doesNotMatch(text(),/id="mendObj"/)
await w.undo();assert.match(text(),/3 lỗ hở/)
assert.equal(calls.at(-1)[0],'use_version');assert.equal(calls.at(-1)[1].version,0)
await w.redo();assert.match(text(),/9% bề mặt/)
// Copies of a piece carry its report without another check.
calls=[];await element('copyObj').onclick();assert.ok(!calls.some(c=>c[0]==='check_object'))
// One click fills a region with the chosen filament, as one step to undo.
const solo=workspace({scene:new T.Scene(),cam,bed,canvas,ctrl:{},draw:noop,colors:()=>['#ffffff','#aaaaaa','#333333','#000000'],invoke:async(name,args)=>{calls.push([name,args]);return name==='fill_region'?new Uint32Array([0,1]).buffer:name==='check_object'?null:name==='append_models'?['x']:buf.slice(0)},notice:assert.fail,status:noop,esc:s=>s,frame:noop,invalidate:noop,enabled:()=>true,plates:1,task:(_,f)=>f()})
await solo.load(['C'],true);solo.setTool('paint');buttons.bucket[1].onclick();buttons.brush[2].onclick()
calls=[];event('pointerdown',128);event('pointerup',128);await new Promise(r=>setTimeout(r))
const fill=calls.find(c=>c[0]==='fill_region')[1]
assert.equal(fill.slot,2);assert.equal(fill.fold,60);assert.ok(!calls.some(c=>c[0]==='paint_object'))
assert.deepEqual([...solo.selected.paint.slice(0,3)],[2,2,1]);assert.equal(solo.selected.version,1)
await solo.undo();assert.equal(solo.selected.version,0)
calls=[];await solo.add(['x.glb']);assert.deepEqual(calls[0][1].palette[1],[170,170,170])
// Posing: a click holds a spot, a drag bends the preview, and only Apply makes a version.
const flat=cube.toNonIndexed().attributes.position.array,corners=flat.length/3
const outline=()=>{const b=new ArrayBuffer(8+flat.byteLength+corners*4);new Uint32Array(b,0,2).set([corners,corners]);new Float32Array(b,8,flat.length).set(flat);new Uint32Array(b,8+flat.byteLength).set(Array.from({length:corners},(_,i)=>i));return b}
let rounds=0
const bent=pins=>{const b=new ArrayBuffer(8+pins.length*16+flat.byteLength);new Uint32Array(b,0,2).set([+(++rounds%3===0),pins.length]);pins.forEach((_,i)=>new Float32Array(b,8+i*16,4).set([0,0,0,1]));new Float32Array(b,8+pins.length*16).set(flat.map(v=>v+1));return b}
const bend=workspace({scene:new T.Scene(),cam,bed,canvas,ctrl:{},draw:noop,colors:()=>['#ffffff','#aaaaaa','#333333','#000000'],invoke:async(name,args)=>{calls.push([name,args]);return name==='pose_begin'?outline():name==='pose_move'?bent(args.pins):name==='check_object'?null:buf.slice(0)},notice:assert.fail,status:noop,esc:s=>s,frame:noop,invalidate:noop,enabled:()=>true,plates:1,task:(_,f)=>f()})
const wait=()=>new Promise(r=>setTimeout(r,20)),names=()=>calls.map(c=>c[0])
await bend.load(['D'],true);bend.setTool('pose');calls=[]
const firm=bend.selected.node.geometry
event('pointerdown',120);event('pointerup',120);await wait()
assert.deepEqual(names(),['pose_begin']);assert.match(text(),/id="applyPose" disabled/)
event('pointerdown',140);event('pointermove',141);event('pointermove',170);event('pointerup',170);await wait()
let sent=calls.filter(c=>c[0]==='pose_move').at(-1)[1]
assert.equal(sent.pins.length,2);assert.deepEqual(sent.pins.map(p=>p.moved),[false,true])
assert.ok(sent.pins[1].to[0]-sent.pins[1].at[0]>28);assert.equal(sent.rules.base,true);assert.equal(Math.round(sent.rules.reach),21)
assert.ok(rounds>=3&&rounds%3===0);assert.equal(element('slice').disabled,true)
assert.equal(bend.selected.node.geometry.attributes.position.array[0],flat[0]+1);assert.equal(bend.selected.version,0)
// Undo walks back through the pins first, then Esc restores the untouched model.
await bend.undo();assert.equal(element('slice').disabled,false)
await bend.redo();await wait()
bend.key({key:'Escape',code:'Escape'});assert.equal(bend.selected.node.geometry,firm);assert.equal(firm.attributes.position.array[0],flat[0])
event('pointerdown',140);await wait();event('pointermove',170);event('pointerup',170);await wait()
calls=[];bend.setTool('select');await wait()
assert.ok(names().includes('pose_apply'));assert.equal(bend.selected.version,1);assert.equal(element('slice').disabled,false)
await bend.undo();assert.equal(bend.selected.version,0)
