import assert from 'node:assert/strict'
import {match,minutes,view} from './printer.js'
const v=view({status:'online',print:{gcode_state:'RUNNING',mc_percent:'41',print_error:50348044,nozzle_temper:219.6,lights_report:[{node:'chamber_light',mode:'on'}],ams:{tray_now:'2',ams:[{tray:[{id:'0'},{id:'2',tray_type:'PLA',tray_color:'FF0000FF',remain:80}]}]}}})
assert.deepEqual([v.online,v.busy,v.percent,v.code,v.light,v.active],[true,true,41,'0300-400C',true,2])
assert.deepEqual(v.trays,[null,null,{type:'PLA',color:'#FF0000',left:80},null])
assert.equal(view({status:'none'}).busy,true)
assert.equal(view({status:'online',print:{gcode_state:'IDLE'}}).busy,false)
const t=[{type:'PETG',color:'#ff0000'},{type:'PLA',color:'#ee1111'},{type:'PLA',color:'#ffffff'},null]
assert.deepEqual(match(['#ff0000','#fefefe','#000000','#123456'],['PLA','PLA','PLA','PLA'],[true,true,false,false],t),[1,2,-1,-1])
assert.equal(minutes(135),'2 giờ 15 phút')
