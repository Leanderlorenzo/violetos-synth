import {pulseStep} from './synth-voice.js'

// Last tram. Bm – G – D – A. The little three-note pickup returns
// with a higher answer and comes home to B on the repeat.
export const phrase=32*pulseStep
export const bed={key:2,mode:3,voice:4,color:1,space:23,tone:47,reverb:31}
export const pad={key:2,mode:0,voice:7,color:1,space:63,tone:63,reverb:49}
export const solo={key:2,mode:0,voice:6,color:0}
const changes=[5,3,0,4],chord=phrase/4
const event=(i,at,gate,layer,color)=>{
 const {key,voice,mode}=[bed,pad,solo][layer]
 return {i,at,gate,layer,key,voice,mode,color}
}
export const rhythm=()=>changes.map((i,n)=>event(i,chord*n,chord,0,1))
// Positions and durations in sixteenths. Leave the first downbeat open.
const melody=[
 [1.05,5,1.25],[3,6,.86],[4,0,3.32],                 // B C# D
 [8.08,5,2.45],[11,4,.84],[12,3,3.46],               // B A G
 [16.06,4,1.36],[18,5,1.56],[20,0,3.33],
 [24,1,2.68],[27.1,0,.83],[28,6,2.02],[31,4,.85],
 [32.04,5,.87],[33.24,6,.56],[34,0,1.42],[35.84,2,2.2],[38.58,0,.79],
 [40.08,1,2.42],[43,0,.72],[44,5,2.21],[46.65,3,1.02],
 [48,4,1.62],[50.08,5,1.26],[52,0,3.3],
 [56,6,2.6],[59,4,.72],[60,5,3.6]
]
export function harmony(){
 const notes=[]
 for(let n=0;n<3;n++){
  const at=n*phrase
  for(const e of rhythm())notes.push({...e,at:e.at+at})
  changes.forEach((i,k)=>notes.push(event(i,at+k*chord,chord-.095,1,1)))
 }
 for(const [pos,i,duration] of melody)notes.push(event(i,phrase+pos*pulseStep,duration*pulseStep,2,0))
 return notes
}
const ease=value=>{const u=Math.min(1,Math.max(0,value));return u*u*(3-2*u)}

// All pressed poses and the synth sequencer reference the same downbeat.
// A finger approaches the next key in the air and lets the other lanes hold.
export function recital(panel,ac,origin,finish){
 const root=panel.closest('.os-screen'),glass=root.getBoundingClientRect()
 const moves=[[],[],[],[]],controls=[]
 const key=(lane,at,gate,selector)=>{
  const button=panel.querySelector(selector),r=button.getBoundingClientRect()
  const x=(r.left+r.width*.5-glass.left)*360/glass.width
  // The track strip has a fixed slot so all targets hold their position.
  const y=(r.top+r.height*(button.hasAttribute('data-note')?.5:.54)-glass.top)*800/glass.height
  moves[lane].push({at,gate,x,y,button})
  if(button.matches('.sy-bank button,[data-voicing]'))controls.push({at,gate,button})
 }
 const press=(id,t,gate)=>key([0,1,2,3,0,2,3][id],t,gate,'[data-note="'+id+'"]')
 key(0,-.32,.13,'[data-loop]')
 for(const n of rhythm())press(n.i,n.at,n.gate-.14)
 key(0,phrase,.14,'[data-loop]')
 key(2,phrase+.81,.17,'[data-preset]')
 key(3,phrase+1.49,.16,'[data-mode]')
 key(2,phrase+2.38,.65,'[data-n="1"] i')
 key(3,phrase+3.42,.72,'[data-n="2"] i')
 key(1,phrase+4.65,.21,'[data-voicing="1"]')
 const parts=harmony()
 for(const n of parts)if(n.layer===1&&n.at<phrase)press(n.i,phrase*2+n.at,n.gate-.06)
 key(2,phrase*3-.46,.18,'[data-preset]')
 for(const n of parts)if(n.layer===2)press(n.i,phrase*2+n.at,n.gate-.045)
 const rest=Array.from({length:4},(_,i)=>({x:51+i*86,y:603+i%2*18}))
 function pose(lane,i,now,rise){
  let a=rest[i],b
  for(const note of lane){
   if(note.at>now){b=note;break}
   a=note
  }
  const elapsed=now-a.at,until=b?b.at-now:10
  const lift=a===rest[i]?1:ease((elapsed-a.gate+.035)/.14)
  const approach=1-ease(until/.135)
  const from=a===rest[i]?1:ease((elapsed-a.gate)/.36)
  // Short melodic intervals leave only a fraction of a beat to move.
  const flight=a===rest[i]?.48:Math.max(.09,Math.min(.48,b?b.at-a.at-a.gate:.48))
  const to=1-ease(until/flight)
  const travel=(axis)=>a[axis]+(rest[i][axis]-a[axis]-(axis==='y'?rise*.82:0))*from
  const dest=axis=>b?travel(axis)+(b[axis]-travel(axis))*to:travel(axis)
  const off=lift*(1-approach)
  const sway=Math.sin(now*7.225+i*.91)
  const rolling=a.button?.matches('[data-n] i')?Math.sin(Math.PI*ease(elapsed/a.gate)):0
  return {x:dest('x')+off*3*sway+rolling*10,y:dest('y')-off*(12+5*sway)-rolling*13,
   z:.026+off*(.39+.07*sway)+.17*Math.sin(Math.PI*to),hit:off<.07}
 }
 const send=data=>parent.postMessage({type:'violet:recital',...data},'*')
 let frame,stopped=false
 function stop(){
  if(stopped)return
  stopped=true;cancelAnimationFrame(frame)
  for(const {button} of controls)button.classList.remove('pressed')
  send({done:true})
 }
 function tick(){
  if(stopped)return
  const t=ac.currentTime-origin,elapsed=t+1.51,end=phrase*5
  if(document.hidden||!panel.isConnected||root.dataset.workshop||ac.state!=='running')return finish(false)
  if(t>end+1.19)return finish(true)
  const down=new Set(controls.filter(k=>t>=k.at&&t<k.at+k.gate).map(k=>k.button))
  for(const {button} of controls)button.classList.toggle('pressed',down.has(button))
  // Carry the folded knuckles with the wrist while changing patches.
  // This leaves some extension in both telescoping links at the voicing switch.
  const u=t-phrase
  const rise=(96*ease((u-1.48)/.76)+72*ease((u-3.93)/.57))*(1-ease((u-5.32)/1.02))
  send({ms:elapsed*1000,t:Math.max(0,Math.min(1,elapsed/1.15,(end+1.19-t)/1.19)),layout:{rise,piano:moves.map((lane,i)=>pose(lane,i,t,rise))}})
  frame=requestAnimationFrame(tick)
 }
 frame=requestAnimationFrame(tick)
 return stop
}
