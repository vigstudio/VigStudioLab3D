import {pack,byColour} from './plates.js'
import assert from 'node:assert/strict'
for(let n=1;n<=7;n++){
 for(let width of [20,65,104,180,245]){
 const rects=Array.from({length:n},(_,i)=>[4,3,width+4,60+i])
 const ids=rects.map((_,i)=>i),packed=pack(ids,rects)
 // Too many large parts simply do not fit on one plate.
 if(packed){
 assert.deepEqual(packed.map(p=>p.index).sort(),ids)
 const boxes=[]
 for(const {x,y,index} of packed){
 const [a,b,c,d]=rects[index].map((v,i)=>v+(i%2?y:x))
 assert.ok(a>=0&&b>=0&&c<=256&&d<=256)
 for(const [l,k,r,t] of boxes)assert.ok(a>=r+8||c+8<=l||b>=t+8||d+8<=k)
 boxes.push([a,b,c,d])
 }
 }
 }
}
assert.equal(pack([0,1],[[0,0,200,200],[0,0,200,200]]),null)

// Many small parts must still fill one plate.
const small=Array.from({length:40},()=>[0,0,25,20])
assert.equal(pack(small.map((_,i)=>i),small)?.length,40)
// Every single colour gets its own plates, multi-colour pieces share theirs.
const sets=[[2],[0],[0,3],[2],[1,2],[0]],flat=sets.map(()=>[0,0,60,60])
assert.deepEqual(byColour(sets,flat).map(p=>[p.slots,p.ids]),[[[0],[1,5]],[[2],[0,3]],[[0,1,2,3],[2,4]]])
// A full colour runs over to another plate, nothing is lost, no two pieces touch.
const many=Array.from({length:9},(_,i)=>[0,0,100+i,110]),over=byColour(many.map((_,i)=>[i%2]),many)
assert.deepEqual(over.flatMap(p=>p.ids).sort(),many.map((_,i)=>i))
assert.ok(over.length>=3&&over.every(p=>p.slots.length===1))
for(const p of over)for(const a of p.spots)for(const b of p.spots)if(a!==b)assert.ok(Math.abs(a.x-b.x)>=108||Math.abs(a.y-b.y)>=118)
assert.equal(byColour([[0]],[[0,0,300,10]]),null)
