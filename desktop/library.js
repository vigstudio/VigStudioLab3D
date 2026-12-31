import catalog from './catalog.json'
const norm=s=>s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g,'').replaceAll('đ','d')
export async function library({invoke,hasModel,choose}){
 const dialog=document.createElement('dialog')
 dialog.className='catalog'
 dialog.innerHTML='<header><div><h2>Thư viện mẫu in</h2><small>STL · Kích thước theo mm</small></div><div class="grow"></div><button class="dismiss">Đóng</button></header><div class="row filters"><input type="search" placeholder="Tìm theo tên mẫu hoặc nguồn…" autofocus><select><option value="">Mọi nguồn</option><option>NASA</option><option>Prusa</option><option>RainnWorks</option></select><label><input type="checkbox"> Đã tải</label><small></small></div><section></section><p>Prusa là phụ tùng máy Prusa. Xem trang nguồn trước khi chỉnh sửa hoặc chia sẻ mẫu.</p>'
 document.body.append(dialog);dialog.onclose=()=>dialog.remove();dialog.showModal()
 const $=q=>dialog.querySelector(q)
 $('.dismiss').onclick=()=>dialog.close()
 const files=new Set(await invoke('downloaded'))
 function draw(){
  const query=norm($('[type=search]').value),src=$('select').value
  const shown=catalog.filter(e=>(!src||src===e.source)&&(!$('[type=checkbox]').checked||files.has(e.id))&&norm(e.title+' '+e.source).includes(query))
  $('.filters small').textContent=shown.length+' mẫu'
  $('section').innerHTML=shown.map(e=>'<article data-id="'+e.id+'"><img src="models/'+e.id+'.png" alt=""><b>'+e.title+'</b><small>'+e.size.map(v=>+v.toFixed(1)).join(' × ')+' mm'+(Math.max(...e.size)<10||Math.max(...e.size)>250?' (cần đổi cỡ)':'')+' · '+(e.bytes/1e6).toFixed(2)+' MB</small><button class="inline src">'+e.source+' ↗ · '+e.license+'</button><div class="row"><button class="primary use">'+(files.has(e.id)?'':'Tải & ')+(hasModel?'Thêm vào PEI':'Mở mẫu')+'</button>'+(hasModel?'<button class="openOne" title="Mở thành dự án riêng">Mở</button>':'')+'</div></article>').join('')||'<p>Không tìm thấy mẫu. Thử bỏ bộ lọc.</p>'
  for(const card of dialog.querySelectorAll('[data-id]')){
   const id=card.dataset.id
   card.querySelector('.src').onclick=()=>invoke('library_file',{id,source:true})
   async function take(add){
    if(dialog.dataset.busy)return
    dialog.dataset.busy='1'
    const b=card.querySelector('.use'),old=b.textContent
    b.textContent='Đang đọc…'
    try{
     const path=await invoke('library_file',{id,source:false})
     if(!dialog.open)return
     dialog.close();await choose(path,add)
    }catch(err){$('p').textContent=String(err);b.textContent=old;delete dialog.dataset.busy}
   }
   card.querySelector('.use').onclick=()=>take(hasModel)
   if(hasModel)card.querySelector('.openOne').onclick=()=>take(false)
  }
 }
 $('.filters').oninput=draw;draw()
}
