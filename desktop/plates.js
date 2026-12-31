// Rectangles include the support envelope from each part's sliced pose.
// Try different row breaks and prefer a compact area to limit slicer memory.
export function pack(ids,rects){
 if(!ids.length)return []
 const sizes=ids.map(index=>{
  const [l,b,r,t]=rects[index]
  return {index,w:r-l,h:t-b,cx:(l+r)/2,cy:(b+t)/2}
 })
 const gap=8
 let best=null,score=Infinity
 function keep(items,width,height){
  const cost=width*height+.2*(width**2+height**2)
  if(Math.max(width,height)>(ids.length===1?256:246)||cost>=score)return
  score=cost
  best=items.map(p=>({...p,x:p.x+(256-width)/2,y:p.y+(256-height)/2}))
 }
 for(const key of ['w','h']){
  sizes.sort((a,b)=>b[key]-a[key])
  for(let mask=0;mask<Math.min(4096,2**(ids.length-1));mask++){
   let x=0,y=0,width=0,row=0,items=[]
   for(const [i,s] of sizes.entries()){
    if(i&&(mask&(1<<(i-1)))){y+=row+gap;x=row=0}
    items.push({index:s.index,x:x+s.w/2-s.cx,y:y+s.h/2-s.cy})
    width=Math.max(width,x+s.w);row=Math.max(row,s.h);x+=s.w+gap
   }
   keep(items,width,y+row)
  }
  // The masks above only move the first 12 breaks. Fill rows to a set width as well.
  if(ids.length>13)for(let limit=40;limit<=246;limit+=4){
   let x=0,y=0,width=0,row=0,items=[]
   for(const s of sizes){
    if(x&&x+s.w>limit){y+=row+gap;x=row=0}
    items.push({index:s.index,x:x+s.w/2-s.cx,y:y+s.h/2-s.cy})
    width=Math.max(width,x+s.w);row=Math.max(row,s.h);x+=s.w+gap
   }
   keep(items,width,y+row)
  }
 }
 return best
}
// One plate or more per colour, then the pieces that need several colours together:
// a filament change on a layer serves every piece on the plate.
// `slots[i]` lists the AMS slots of piece i. Null when a piece fits no plate.
export function byColour(slots,rects){
 const groups=new Map()
 slots.forEach((s,i)=>{
  const key=s.length===1?s[0]:Infinity
  groups.set(key,[...groups.get(key)||[],i])
 })
 const area=i=>(rects[i][2]-rects[i][0])*(rects[i][3]-rects[i][1])
 const plates=[]
 for(const key of [...groups.keys()].sort((a,b)=>a-b)){
  const own=[]
  for(const i of groups.get(key).sort((a,b)=>area(b)-area(a))){
   let done=false
   for(const p of own){
    const spots=pack([...p.ids,i],rects)
    if(spots){p.ids.push(i);p.spots=spots;done=true;break}
   }
   if(done)continue
   const spots=pack([i],rects)
   if(!spots)return null
   own.push({ids:[i],spots})
  }
  for(const p of own)plates.push({...p,slots:[...new Set(p.ids.flatMap(i=>slots[i]))].sort()})
 }
 return plates
}
