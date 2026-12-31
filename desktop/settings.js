// Field types and allowed values from BambuStudio src/libslic3r/PrintConfig.cpp.
// Keep the project's storage type and array shape when editing a leaf.
import schema from './settings.json'
const vi={
  auto:'Tự động',default:'Mặc định',none:'Không',enabled:'Bật',disabled:'Tắt',partial:'Một phần',limited:'Giới hạn',
  nearest:'Gần nhất',aligned:'Thẳng hàng',back:'Phía sau',random:'Ngẫu nhiên',external:'Mặt ngoài',all:'Tất cả',allwalls:'Mọi thành',
  top:'Mặt trên',topmost:'Mặt cao nhất',solid:'Toàn bộ mặt đặc','no ironing':'Tắt là phẳng',
  'by layer':'Theo lớp','by object':'Theo vật thể','inner wall/outer wall':'Trong rồi ngoài','outer wall/inner wall':'Ngoài rồi trong','inner-outer-inner wall':'Trong, ngoài, trong',
  'not apply':'Không áp dụng','all top':'Mọi mặt trên',classic:'Cổ điển',grid:'Lưới',honeycomb:'Tổ ong',concentric:'Đồng tâm',
  'zig-zag':'Dích dắc',line:'Đường thẳng',monotonic:'Đơn điệu',monotonicline:'Đường đơn điệu',cubic:'Lập phương',triangles:'Tam giác',adaptivecubic:'Lập phương thích ứng',
  auto_brim:'Tự động',brim_ears:'Tai chống cong',outer_only:'Chỉ bên ngoài',inner_only:'Chỉ bên trong',outer_and_inner:'Cả hai phía',no_brim:'Không dùng vành',
  left:'Trái',right:'Phải',both:'Hai bên',undefine:'Chưa chọn',low:'Thấp',medium:'Vừa',high:'Cao',regular:'Thông thường',close_holes:'Lấp lỗ',
  uniform_cooling:'Làm mát đều',consistent_surface:'Đồng đều bề mặt','normal lift':'Nâng thẳng','slope lift':'Nâng nghiêng','spiral lift':'Nâng xoắn','auto lift':'Nâng tự động',
  'textured pei plate':'Tấm PEI nhám','high temp plate':'Tấm nhiệt cao','cool plate':'Tấm nhiệt thấp','engineering plate':'Tấm kỹ thuật'
}
function node(parent,tag,text,cls){
  const e=document.createElement(tag)
  if(cls)e.className=cls
  if(text!=null)e.textContent=text
  parent.append(e)
  return e
}
function rowLabel(k,n,len){
  if(k==='flush_volumes_matrix' && Number.isInteger(Math.sqrt(len)))return (1+Math.floor(n/Math.sqrt(len)))+' → '+(1+n%Math.sqrt(len))
  if(k.startsWith('machine_max_')&&len===2)return n?'Êm':'Chuẩn'
  if(len<=4 && /filament|temperature|_temp|fan_|_speed|colour/.test(k))return 'Khe '+(n+1)
  return 'Mục '+(n+1)
}
export function editSetting(parent,k,value,meta,commit,label=''){
  if(value!==null&&typeof value==='object'){
    const items=Object.entries(value)
    if(!items.length){node(parent,'small','Chưa có mục');return}
    const box=items.length>4?node(parent,'details'):parent
    if(box!==parent)node(box,'summary',items.length+' giá trị')
    for(const [index,v] of items){
      editSetting(box,k,v,meta,x=>{value[index]=x;commit(value)},Array.isArray(value)?rowLabel(k,+index,items.length):index)
    }
    return
  }
  const row=node(parent,'div',null,'settingRow')
  if(label)node(row,'small',label)
  const def=schema[k]||{}, type=def.type||'', original=String(value??'')
  const update=x=>commit(typeof value==='number'?Number(x):typeof value==='boolean'?x==='1':x)
  const input=(kind,v)=>{
    const e=node(row,'input');e.type=kind;e.value=v;e.setAttribute('aria-label',meta.name+' '+label);return e
  }
  const select=(pairs,v)=>{
    const e=node(row,'select');e.setAttribute('aria-label',meta.name+' '+label)
    const opts=new Map(pairs)
    if(!opts.has(v))opts.set(v,v==='nil'?'Theo cấu hình':v||'Chưa chọn')
    for(const [key,name] of opts)node(e,'option',name).value=key
    e.value=v;return e
  }
  const choices=meta.choices||def.values?.map(x=>[x,vi[x.toLowerCase()]||x])
  if(value==null){node(row,'small','Không có trong dự án');return}
  if(choices){const e=select(choices,original);e.onchange=()=>update(e.value);return}
  if(type.startsWith('Bool')||typeof value==='boolean'){
    if(original==='nil'||k.startsWith('filament_')){
      const e=select([['nil','Theo cấu hình'],['1','Bật'],['0','Tắt']],original);e.onchange=()=>update(e.value)
    }else{
      const e=input('checkbox','1');e.checked=original==='1'||value===true
      const state=node(row,'span',e.checked?'Bật':'Tắt')
      e.onchange=()=>{state.textContent=e.checked?'Bật':'Tắt';update(e.checked?'1':'0')}
    }
    return
  }
  const point=original.match(/^(-?[\d.]+)(x|,)(-?[\d.]+)$/)
  if(point&&type.startsWith('Point')){
    node(row,'small','X');const x=input('number',point[1]);node(row,'small','Y');const y=input('number',point[3])
    x.step=y.step='any';x.required=y.required=true
    x.onchange=y.onchange=()=>{if(x.reportValidity()&&y.reportValidity())update(x.value+point[2]+y.value)}
    return
  }
  if(/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(original)||(!original&&k.endsWith('_colour'))){
    const e=input('color',original.slice(0,7)||'#ffffff');e.onchange=()=>update(e.value+original.slice(7));return
  }
  if(/^(Float|Int|Percent)/.test(type)||typeof value==='number'||/^-?\d+(\.\d+)?%?$/.test(original)&&!type){
    const inherit=original==='nil',e=input('number',inherit?'':parseFloat(original))
    const [min,max,step]=meta.bounds||[def.min,def.max,type.startsWith('Int')?1:'any']
    if(min!=null)e.min=min
    if(max!=null)e.max=max
    e.step=step;e.required=true
    let last=e.value, suffix=original.endsWith('%')?'%':''
    const save=()=>{if(!e.reportValidity()){e.value=last;return}last=e.value;update(last+suffix)}
    e.onchange=save
    if(type.includes('OrPercent')){
      const unit=select([['',def.unit?.split(' ')[0]||'mm'],['%','%']],suffix)
      unit.onchange=()=>{suffix=unit.value;if(e.value)save()}
    }else node(row,'small',suffix||meta.unit||({layers:'lớp','money/kg':'giá/kg'}[def.unit]||def.unit||''))
    if(inherit||k.startsWith('filament_')&&/retract|wipe|z_hop|overhang/.test(k)){
      const own=select([['0','Kế thừa'],['1','Tự đặt']],inherit?'0':'1')
      e.disabled=inherit
      own.onchange=()=>{e.disabled=own.value==='0';if(e.disabled)update('nil');else if(e.value)save();else e.focus()}
    }
    return
  }
  if(/gcode|post_process/.test(k)||original.length>80||original.includes('\n')){
    const wrap=node(row,'details');node(wrap,'summary','Xem nội dung văn bản')
    const e=node(wrap,'textarea');e.rows=5;e.value=original;e.onchange=()=>update(e.value)
  }else{const e=input('text',original);e.onchange=()=>update(e.value)}
}
