import {instrumentAudio,selectPlayback} from './instrument-audio.js'
// Seven scale degrees, voiced in a narrow register above a separate bass.
// Every pad owns its releases. Timing and repeated notes use the audio clock.
const keys=['C','D♭','D','E♭','E','F','F♯','G','A♭','A','B♭','B']
const labels=['','m','m','','','m','dim'],scale=[0,2,4,5,7,9,11]
import {presets,modes,colors,pulse,expand,voicing,effects,soundNote} from './synth-voice.js'
import {instrumentScreen} from './synth-screen.js'
import {recital,phrase,rhythm,harmony,bed,pad as lead,solo} from './synth-stage.js'
const cap=(n,a,b)=>Math.max(a,Math.min(b,n))
const defaults={key:0,voice:0,mode:0,tone:55,space:35,reverb:35,color:0}
const within=(n,max)=>Number.isInteger(n)&&n>=0&&n<=max
export function instrument(raw){
 const result={...defaults}
 for(const [k,max] of Object.entries({key:11,voice:presets.length-1,mode:modes.length-1,tone:100,space:100,reverb:150,color:2})){
  if(within(raw?.[k],max))result[k]=raw[k]
 }
 return result
}
const maxTracks=16,maxLayers=4,maxNotes=160
export function readTracks(stored){
 if(!Array.isArray(stored))return []
 return stored.slice(0,maxTracks).flatMap(track=>{
  const {name,events,length}=track||{}
  if(typeof name!=='string'||!Array.isArray(events)||!events.length||events.length>maxLayers*maxNotes||!Number.isFinite(length)||length<.06||length>24)return []
  const notes=[],counts=[0,0,0,0]
  for(const e of events){
   if(!e||!within(e.i,6)||!within(e.voice,presets.length-1)||!within(e.key,11)||!within(e.mode,modes.length-1)||!within(e.color??0,2)||!Number.isFinite(e.at)||!Number.isFinite(e.gate)||e.at<0||e.at>=length||e.gate<=0||e.gate>24)return []
   const {i,key,voice,mode,at,gate}=e
   const layer=e.layer??0
   if(!within(layer,maxLayers-1)||++counts[layer]>maxNotes)return []
   notes.push({i,key,voice,mode,at,gate,layer,color:e.color??0})
  }
  const size=counts.filter(Boolean).length
  if(counts.slice(0,size).includes(0))return []
  const muted=Array.from({length:size},(_,i)=>track.muted?.[i]===true)
  return [{name:name.slice(0,32),events:notes,length,muted,sound:instrument(track.sound)}]
 })
}
export function synth(host,os){
 let {key,voice,mode,tone,space,reverb,color}=instrument(os.settings.instrument)
 const sound=()=>({key,voice,mode,tone,space,reverb,color})
 const save=()=>os.set('instrument',sound())
 let tracks=readTracks(os.settings.synthTracks),current=null
 const $=s=>host.querySelector(s)
 const name=(i,patch={key,color,voice,mode})=>{
  if(patch.voice===solo.voice&&patch.mode!==3)return keys[(patch.key+scale[i])%12]
  const suffix=patch.color?['maj','m','m','maj','','m','ø'][i]+(patch.color===1?'7':'9'):labels[i]
  return keys[(patch.key+scale[i])%12]+suffix
 }
 const glyph=path=>'<svg aria-hidden="true" viewBox="0 0 30 30"><path d="'+path+'"/></svg>'
 host.innerHTML=`<section class="vsyn"><header>
 <button data-new>New</button><span>Synth</span>
 <div><button data-tracks aria-label="Saved tracks" title="Saved tracks">${glyph('M3 9V6Q3 4 5 4H12L15 8H25Q27 8 27 10V23Q27 25 25 25H5Q3 25 3 23V9M3 12H27')}</button>
 <button data-save>Save</button></div></header>
 <div class="sy-head"><div class="sy-voicing" role="group" aria-label="Chord voicing">
 ${colors.map((_,i)=>'<button data-voicing="'+i+'"><svg aria-hidden="true" viewBox="0 0 30 26"></svg><span></span></button>').join('')}</div>
 <div class="sy-glass"><output></output><canvas width="504" height="162" aria-hidden="true"></canvas><small></small><button data-hear hidden>${glyph('M4 12H9L16 6V24L9 18H4Z M20 11Q24 15 20 19 M24 7Q31 15 24 23')}Tap for sound</button></div></div>
 <div class="sy-dials">${['Tone','Space','Reverb'].map((label,i)=>'<button data-n="'+i+'" role="slider" aria-label="'+label+'" aria-valuemin="0" aria-valuemax="'+(i===2?150:100)+'"><i></i><span>'+label+'</span></button>').join('')}</div>
 <div class="sy-layers" role="group" aria-label="Loop layers" hidden></div>
 <div class="sy-bank">
 <button data-loop aria-label="Record loop">${glyph('M22 9H10a7 7 0 0 0-7 7M18 4l5 5-5 5M8 22h12a7 7 0 0 0 7-7M12 17l-5 5 5 5')}</button>
 <button data-key aria-label="Change key">${glyph('M16 18a6 6 0 1 1-12 0 6 6 0 0 1 12 0M14 14L24 4M22 6L26 10M19 9L22 12')}</button>
 <button data-preset aria-label="Change sound">${glyph('M3 15h4C11 15 8 5 13 5S15 25 20 25 21 15 25 15h2')}</button>
 <button data-mode aria-label="Change playing style">${glyph('M4 21h5M12 15h5M20 9h5M4 17h5M12 11h5M20 5h5')}</button>
 </div><div class="sy-keys">${[4,5,6,0,1,2,3].map(i=>'<button data-note="'+i+'"></button>').join('')}</div>
 <dialog class="sy-library" aria-labelledby="sy-title">
  <header><h2 id="sy-title"></h2><button aria-label="Close" data-close>×</button></header>
  <div data-content></div>
 </dialog></section>`
 const panel=$('.vsyn'),knobs=[...panel.querySelectorAll('[data-n]')],loop=$('[data-loop]'),canvas=$('.sy-glass canvas')
 const strip=$('.sy-layers'),pads=[...panel.querySelectorAll('[data-note]')],displayText=$('output')
 const active=new Map(),held=new Set(),channels=[]
 const drawScreen=instrumentScreen(canvas)
 const voices=[...panel.querySelectorAll('[data-voicing]')]
 const melodic=()=>voice===solo.voice&&mode!==3
 const choices=()=>melodic()?['Solo','5th','Oct']:colors
 let ac,fx,meter,buffer,visible,frame,drag,shown=0,timer,tail=0
 let performanceTake=null
 function paint(text){
  for(const b of pads){
   const text=name(+b.dataset.note)
   if(b.textContent!==text)b.textContent=text
  }
  const names=choices()
  voices.forEach((b,i)=>{
   if(b.textContent!==names[i]){
    b.querySelector('span').textContent=names[i]
    const pitches=melodic()?[[12],[7,18],[3,22]][i]:[[8,13,18],[5,10,15,20],[3,8,13,18,23]][i]
    b.querySelector('svg').innerHTML=pitches.map((y,j)=>'<path d="M'+(10+j%2*5)+' '+y+'h9"/>').join('')
   }
   b.setAttribute('aria-pressed',String(i===color))
  })
  $('.sy-voicing').setAttribute('aria-label',melodic()?'Lead interval':'Chord voicing')
  $('.sy-voicing').style.setProperty('--step',color)
  $('[data-mode]').title=modes[mode]
  $('output').textContent=text||name(shown)
  $('small').textContent=presets[voice]+' · '+(melodic()&&!mode?'Lead':modes[mode])
  knobs.forEach((knob,i)=>{
   const value=[tone,space,reverb][i]
   knob.style.setProperty('--turn',(-138+value*276/(i===2?150:100))+'deg')
   knob.setAttribute('aria-valuenow',value)
  })
 }
 function scopeLabel(){
  const text=performanceTake?'':overdub!==null?(takeCount?'Layer '+(overdub+1)+' · Rec':'Play a chord'):transport==='armed'?'Play a chord':transport==='record'?'Rec · '+(ac.currentTime-origin).toFixed(1)+'s':''
  if(text&&displayText.textContent!==text)displayText.textContent=text
  if(transport==='play'||performanceTake&&transport==='record'){
   const pos=Math.max(0,ac.currentTime-origin)%length
   loop.style.setProperty('--cycle',100*pos/length+'%')
   let on=0,last=null
   for(const e of events){
    if(!muted[e.layer]&&(pos-e.at+length)%length<e.gate){on|=1<<e.i;last=e}
   }
   for(const k of pads)k.classList.toggle('playing',!!(on&(1<<k.dataset.note)))
   if(!text&&!active.size&&last&&!drag&&!performanceTake&&displayText.textContent!==name(last.i,last))displayText.textContent=name(last.i,last)
  }
 }
 function scope(){
  if(!visible)return
  scopeLabel()
  if(meter)meter.getFloatTimeDomainData(buffer)
  drawScreen(buffer,meter)
  if(ac?.state==='running'&&(performanceTake||active.size||transport==='play'||transport==='record'||ac.currentTime<tail))frame=requestAnimationFrame(scope)
 }
 function ambience(){fx?.set(tone,space,reverb)}
 function refreshScope(){
  cancelAnimationFrame(frame)
  if(visible)frame=requestAnimationFrame(scope)
 }
 function start(){
  selectPlayback()
  const output=instrumentAudio()
  if(!output)return
  if(ac!==output||!fx){
   ac=output
   channels.length=0
   ac.addEventListener('statechange',refreshScope)
   fx=effects(ac)
   meter=ac.createAnalyser()
   meter.fftSize=ac.sampleRate>64000?4096:2048
   meter.minDecibels=-84;meter.maxDecibels=-8;meter.smoothingTimeConstant=.34
   buffer=new Float32Array(meter.fftSize)
   fx.master.connect(meter).connect(ac.destination)
   ambience()
  }
  tail=ac.currentTime+7
  refreshScope()
 }
 function note(pad,pitch,j,t,short=false){
  soundNote(ac,pad.layer==null?fx.input:channels[pad.layer],pad,pitch,j,t,tone,short)
 }
 function pattern(){
  for(const p of active.values()){
   if(p.next===undefined)continue
   if(p.next<ac.currentTime-.15)p.start+=ac.currentTime-p.next
   while(p.next<ac.currentTime+.08){
    const step=pulse(p,p.n++)
    note(p,step.pitch,step.j,p.start+step.at,true)
    p.next=p.start+pulse(p,p.n).at
   }
  }
 }
 function release(id){
  const p=active.get(id)
  if(!p)return
  active.delete(id)
  tail=ac.currentTime+7
  if(p.event){
   p.event.gate=cap(ac.currentTime-p.began,.001,transport==='record'?24:length)
   if(overdub!==null)prepare()
  }
  if(![...active.values()].some(v=>v.i===p.i))p.b.classList.remove('pressed')
  for(const stop of p.releases)stop(ac.currentTime)
  if(!active.size){
   clearInterval(timer);timer=null
   if(transport==='record'&&(finishing||events.length===maxNotes)&&!committing)commit()
   else if(takeCount===maxNotes)finishLayer()
  }
 }
 function hit(id,i){
  if(active.get(id)?.i===i)return
  release(id);start();if(!ac)return
  demonstrated=true;hear.hidden=true
  const b=$('[data-note="'+i+'"]'),p={i,b,voice,key,mode,color,releases:new Set(),n:0}
  if(transport==='armed'){origin=ac.currentTime;state('record');auto=setTimeout(commit,24000)}
  if((transport==='record'&&events.length<maxNotes)||(overdub!==null&&takeCount<maxNotes)){
   p.began=ac.currentTime
   const at=Math.max(0,p.began-origin)
   p.event={at:overdub===null?at:at%length,i,voice,key,mode,color,gate:null,layer:overdub??0}
   if(overdub!==null&&++takeCount===1)renderLayers()
   events.push(p.event);saveButton.disabled=false
  }
  active.set(id,p);shown=i;paint();b.classList.add('pressed')
  if(mode>=2){p.start=p.next=ac.currentTime+.003;pattern();timer??=setInterval(pattern,28)}
  else voicing(p).forEach((pitch,j)=>note(p,pitch,j,ac.currentTime+.004+j*(mode===1?.047:.006)))
 }
 function hush(){for(const id of active.keys())release(id);held.clear();drag=null}
 // Record key gestures against the audio clock, not wall time. The loop
 // owns its voices. Live keys can play alongside them without cutting tails.
 let committing=false,finishing=false,transport='idle',events=[],queue=[],origin=0,length=0,turn=0,auto,clock,cursor=0
 const sounding=new Set()
 let deleting=false,overdub=null,takeCount=0,muted=[],dirty=false,horizon=0
 function mix(){
  if(!fx)return
  while(channels.length<muted.length){
   const channel=ac.createGain()
   channel.connect(fx.input)
   channels.push(channel)
  }
  channels.forEach((node,i)=>node.gain.setTargetAtTime(muted[i]===false?1:0,ac.currentTime,.009))
 }
 function eraseLayer(i){
  deleting=false
  if(muted.length===1){pause(true);return}
  // Leave the master clock running and release notes on the old buses.
  for(const p of sounding)if(p.layer>=i){
   for(const stop of p.releases)stop(ac.currentTime)
   sounding.delete(p)
  }
  events=events.filter(e=>e.layer!==i).map(e=>e.layer>i?{...e,layer:e.layer-1}:e)
  muted.splice(i,1)
  dirty=true;mix();prepare();renderLayers();paint()
 }
 function renderLayers(){
  strip.hidden=!queue.length
  strip.replaceChildren()
  if(strip.hidden){deleting=false;return}
  strip.toggleAttribute('data-erasing',deleting)
  const control=(label,title,fn)=>{
   const b=document.createElement('button')
   b.textContent=label;b.onclick=fn;b.title=title;b.setAttribute('aria-label',title)
   strip.append(b)
   return b
  }
  muted.forEach((off,i)=>{
   const recording=overdub===i
   const label=deleting?'Delete layer ':recording?'Recording layer ':off?'Unmute layer ':'Mute layer '
   const b=control((deleting?'× ':'')+(i+1),label+(i+1),()=>{
    if(deleting)return eraseLayer(i)
    muted[i]=!muted[i];dirty=true;mix();renderLayers()
   })
   b.dataset.layer=i;b.setAttribute('aria-pressed',String(!off))
   if(recording)b.disabled=true
  })
  if(overdub!==null){
   const finish=control('',takeCount?'Finish layer':'Cancel layer',finishLayer)
   finish.dataset.finish=''
   finish.innerHTML=glyph(takeCount?'M5 15L12 22L25 8':'M7 7L23 23M7 23L23 7')
  }else{
   if(muted.length<maxLayers){
    const add=control('','Record another layer',addLayer)
    add.dataset.add=''
    if(deleting){add.disabled=true;add.style.visibility='hidden'}
    add.innerHTML=glyph('M15 6V24M6 15H24')
   }
   const bin=control('',deleting?'Cancel deletion':'Delete a layer',()=>{
    deleting=!deleting;renderLayers()
   })
   bin.dataset.trash=''
   bin.innerHTML=glyph(deleting?'M6 15L12 21L24 8':'M5 8H25M12 5H18M8 9L10 25H20L22 9M13 13L14 21M17 13V21')
  }
 }
 function addLayer(){
  if(overdub!==null||muted.length>=maxLayers)return
  hush()
  if(transport!=='play')play()
  overdub=muted.length;takeCount=0
  muted.push(false);mix();renderLayers();paint('Play a chord')
 }
 function finishLayer(){
  if(overdub===null)return
  const hasNotes=takeCount>0
  takeCount=0
  hush()
  if(!hasNotes)muted.pop()
  else dirty=true
  overdub=null
  mix();renderLayers();paint()
 }
 function combine(track){
  // Fit saved takes to the first phrase without changing their pitches.
  const base=muted.length,ratio=length/track.length
  if(base+track.muted.length>maxLayers)return
  for(const e of track.events)events.push({...e,at:Math.min(length-1e-8,e.at*ratio),gate:Math.min(length,e.gate*ratio),layer:base+e.layer})
  muted.push(...track.muted)
  dirty=true;close();prepare()
  if(transport==='play'){mix();renderLayers()}
  else play()
 }
 function state(next){
  transport=loop.dataset.state=next
  renderLayers()
  const symbol={play:'M8 8H22V22H8Z',armed:'M7 7L23 23M7 23L23 7',paused:'M9 5L25 15L9 25Z',record:'M15 6A9 9 0 1 0 15 24A9 9 0 1 0 15 6Z'}
  loop.innerHTML=glyph(symbol[next]||'M22 9H10a7 7 0 0 0-7 7M18 4l5 5-5 5M8 22h12a7 7 0 0 0 7-7M12 17l-5 5 5 5')
  loop.setAttribute('aria-label',({idle:'Record loop',armed:'Cancel recording',record:'Finish and loop',play:'Stop loop',paused:'Play loop'})[next])
  saveButton.disabled=!events.length
  loop.title=loop.getAttribute('aria-label')
  loop.style.removeProperty('--cycle')
  paint(next==='paused'?'Paused':undefined)
  if(next==='paused'&&current)$('small').textContent=current.name
 }
 function pause(clear=false){
  finishLayer()
  deleting=false
  finishing=false;clearInterval(clock);clearTimeout(auto)
  if(ac)tail=ac.currentTime+7
  for(const pad of sounding)for(const stop of pad.releases)stop(ac.currentTime)
  sounding.clear()
  for(const b of panel.querySelectorAll('.playing'))b.classList.remove('playing')
  if(clear){queue=[];events=[];muted=[];current=null;dirty=false}
  state(queue.length?'paused':'idle')
 }
 function schedule(){
  if(performanceTake)advanceTake()
  if(transport!=='play'&&(!performanceTake||performanceTake.step===7))return
  const now=ac.currentTime,until=now+.095
  for(const p of sounding)if(p.end<now)sounding.delete(p)
  if(turn<now-length)seek(now)
  horizon=until
  while(turn+queue[cursor].at<until){
   const event=queue[cursor],t=turn+event.at
   if(!muted[event.layer]&&t>=now-.05){
    const pad={...event,releases:new Set(),end:t+event.gate}
    note(pad,event.pitch,event.j,Math.max(t,now),event.short)
    if(!event.short||event.mode===3)for(const stop of pad.releases)stop(pad.end)
    sounding.add(pad)
   }
   if(++cursor===queue.length){cursor=0;turn+=length}
  }
 }
 function play(){
  clearInterval(clock);cursor=0;start();mix();state('play');turn=origin=ac.currentTime+.004
  schedule();clock=setInterval(schedule,32)
 }
 function commit(autoplay=true){
  clearTimeout(auto)
  finishing=false
  if(!events.length)return pause(true)
  committing=true;hush();committing=false
  // Only trim outside the performance. Overlapping notes can end in
  // any order, and a rest between two chords belongs to the player.
  const first=events[0].at
  const end=Math.min(24,ac.currentTime-origin,Math.max(...events.map(e=>e.gate==null?Infinity:e.at+e.gate)))
  // Bound the retrigger rate for zero-length taps on a suspended clock.
  length=Math.max(.06,end-first)
  for(const e of events){
   e.at-=first
   e.gate=cap(e.gate??length-e.at,.001,length-e.at)
  }
  muted=[false];dirty=true
  events=events.filter(e=>e.at<length)
  prepare()
  if(autoplay)play()
  else pause()
 }
 // Resume at the end of the scheduled audio window. A new layer never
 // restarts the clock or doubles up a downbeat that's already in flight.
 function seek(time){
  turn=origin+Math.max(0,Math.floor((time-origin)/length))*length
  cursor=queue.findIndex(e=>turn+e.at>=time)
  if(cursor<0){cursor=0;turn+=length}
 }
 function prepare(){
  queue=[]
  for(const e of events){
   if(e.gate===null)continue
   queue.push(...expand(e))
  }
  for(const e of queue)e.at%=length
  queue.sort((a,b)=>a.at-b.at)
  if(transport==='play')seek(horizon)
 }
 const sheet=$('.sy-library'),content=$('[data-content]'),saveButton=$('[data-save]')
 const close=()=>sheet.close()
 $('[data-close]').onclick=close
 sheet.onclick=e=>{if(e.target===sheet&&e.clientY<sheet.getBoundingClientRect().top)close()}
 function settle(){
  finishing=false;hush()
  if(transport==='record')commit(false)
  else pause()
 }
 function display(title){
  $('#sy-title').textContent=title
  content.replaceChildren()
  if(!sheet.open)sheet.showModal()
 }
 function action(label,fn,cls=''){
  const b=document.createElement('button')
  b.className=cls;b.type='button';b.textContent=label;b.onclick=fn
  content.append(b)
  return b
 }
 function confirmChange(fn){
  if(!events.length||current&&!dirty&&Object.keys(sound()).every(k=>current.sound[k]===sound()[k]))return fn()
  display('Save this track?')
  action('Save track',()=>saveTrack(fn),'sy-primary')
  action('Discard changes',fn)
 }
 function saveTrack(after){
  display('Save track')
  const form=document.createElement('div')
  form.className='sy-name'
  form.innerHTML='<input aria-label="Track name" placeholder="Track name" autocomplete="off" maxlength="32" enterkeyhint="done" required><button class="sy-primary">Save track</button>'
  const input=form.firstChild
  let number=1
  const suggested=()=>'Track '+String(number).padStart(2,'0')
  while(tracks.some(t=>t.name===suggested()))number++
  input.value=current?.name||suggested()
  content.append(form)
  const status=document.createElement('p')
  status.setAttribute('role','status')
  form.insertBefore(status,form.lastChild)
  const check=()=>{
   const name=input.value.trim()
   const replace=current&&name===current.name
   status.textContent=!name?'Give the track a name.':!replace&&tracks.some(t=>t.name===name)?'This name is already taken.':!replace&&tracks.length>=maxTracks?'Library full. Remove a saved track first.':''
   form.lastChild.disabled=!!status.textContent
   form.lastChild.textContent=replace?'Save changes':'Save track'
  }
  input.oninput=check;check();input.focus({preventScroll:true});input.select()
  input.onkeydown=e=>{
   if(e.key==='Enter'&&!e.isComposing){e.preventDefault();form.lastChild.click()}
  }
  form.lastChild.onclick=()=>{
   check()
   if(form.lastChild.disabled)return
   const name=input.value.trim()
   const track={name,sound:sound(),events:events.map(e=>({...e})),length,muted:muted.slice()}
   tracks=[track,...tracks.filter(t=>t.name!==name)]
   os.set('synthTracks',tracks);current=track;dirty=false
   close();paint('Saved');$('small').textContent=name
   after?.()
  }
 }
 function loadTrack(track){
  close();pause(true)
  current=track;muted=track.muted.slice();events=track.events.map(e=>({...e}));length=track.length
  ;({key,voice,mode,tone,space,reverb,color}=track.sound)
  save();ambience();prepare();play()
 }
 function library(){
  display('Saved tracks')
  if(!tracks.length){
   const hint=document.createElement('p')
   hint.textContent='Tap New, play a few chords, then tap Save.'
   content.append(hint)
  }
  for(const track of tracks){
   const row=document.createElement('div')
   const b=action('',()=>confirmChange(()=>loadTrack(track)),'sy-track')
   const title=document.createElement('span'),line=document.createElement('small')
   title.textContent=track.name
   line.textContent=(track.muted.length>1?track.muted.length+' layers':presets[track.sound.voice])+' · '+track.length.toFixed(1)+' s'
   b.append(title,line)
   const remove=action('×',()=>{
    display('Remove track?')
    const label=document.createElement('p');label.textContent=track.name;content.append(label)
    action('Remove',()=>{
     tracks=tracks.filter(t=>t!==track)
     if(current===track)current=null
     os.set('synthTracks',tracks);library()
    },'sy-primary')
    action('Cancel',library)
   },'sy-remove')
   remove.setAttribute('aria-label','Remove '+track.name)
   row.append(b)
   if(muted.length&&muted.length+track.muted.length<=maxLayers){
    const add=action('+ Layer',()=>combine(track),'sy-stack')
    add.setAttribute('aria-label','Layer '+track.name+' over this loop')
    row.append(add)
   }
   row.append(remove);content.append(row)
  }
 }
 $('[data-new]').onclick=()=>{
  settle()
  confirmChange(()=>{close();pause(true);start();state('armed')})
 }
 $('[data-tracks]').onclick=()=>{
  if(transport==='play'){finishLayer();hush()}
  else settle()
  library()
 }
 saveButton.onclick=()=>{settle();if(events.length)saveTrack()}
 loop.onclick=()=>{
  if(transport==='idle'){start();state('armed')}
  else if(transport==='record'){
   if(active.size){finishing=true;loop.setAttribute('aria-label','Release keys to loop')}
   else commit()
  }
  else if(transport==='play')pause()
  else if(transport==='paused')play()
  else pause(true)
 }
 function dial(b,value){
  const index=+b.dataset.n,v=cap(5*Math.round(value/5),0,+b.getAttribute('aria-valuemax'))
  if([tone,space,reverb][index]===v)return
  if(!index)tone=v
  if(index===1)space=v
  if(index===2)reverb=v
  ambience()
  paint(b.getAttribute('aria-label')+' '+v)
 }
 for(const [sel,fn] of [['[data-key]',()=>key=(key+7)%12],['[data-preset]',()=>{voice=(voice+1)%presets.length;if(voice===solo.voice)color=0}],['[data-mode]',()=>mode=(mode+1)%modes.length]]){
  $(sel).onclick=()=>{hush();fn();shown=0;paint();save()}
 }
 function changeColor(n){
  color=(n+colors.length)%colors.length
  // Revoice held keys too. These are real changes in the recorded track.
  const struck=Array.from(active,([id,p])=>[id,p.i])
  for(const [id,i] of struck){release(id);hit(id,i)}
  if(!struck.length)paint(choices()[color])
  save()
 }
 for(const [i,b] of voices.entries())b.onclick=()=>{if(color!==i)changeColor(i)}
 $('.sy-voicing').onkeydown=e=>{
  if(!['ArrowUp','ArrowDown','ArrowLeft','ArrowRight'].includes(e.key))return
  e.preventDefault()
  changeColor(color+(/Up|Left/.test(e.key)?-1:1))
  voices[color].focus({preventScroll:true})
 }
 panel.onpointerdown=e=>{
  const b=e.target.closest('button')
  if(!b||(!b.hasAttribute('data-note')&&!b.hasAttribute('data-n')))return
  if(e.isTrusted)b.setPointerCapture(e.pointerId)
  if(b.hasAttribute('data-n'))drag={b,id:e.pointerId,y:e.clientY,start:+b.getAttribute('aria-valuenow')}
  else hit(e.pointerId,+b.dataset.note)
 }
 panel.onpointermove=e=>{
  if(drag?.id===e.pointerId)dial(drag.b,drag.start+(drag.y-e.clientY)*.88)
  else if(active.has(e.pointerId)){
   const b=document.elementFromPoint(e.clientX,e.clientY)?.closest('[data-note]')
   if(b)hit(e.pointerId,+b.dataset.note)
  }
 }
 panel.onpointerup=panel.onpointercancel=panel.onlostpointercapture=e=>{
  if(drag?.id===e.pointerId){drag=null;paint();save()}
  release(e.pointerId)
 }
 $('.sy-keys').onclick=e=>{
  const b=e.target.closest('button')
  if(e.detail||!b)return
  const id=Symbol();hit(id,+b.dataset.note);setTimeout(()=>release(id),480)
 }
 for(const b of knobs)b.onkeydown=e=>{
  if(!e.key.startsWith('Arrow')&&!['Home','End'].includes(e.key))return
  e.preventDefault()
  dial(b,e.key==='Home'?0:e.key==='End'?+b.getAttribute('aria-valuemax'):+b.getAttribute('aria-valuenow')+(/Up|Right/.test(e.key)?5:-5))
  save()
 }
 function keyboard(e){
  if(sheet.open||!visible||e.ctrlKey||e.altKey||e.metaKey||!/^[1-7]$/.test(e.key))return
  e.preventDefault()
  if(e.type==='keyup'){held.delete(e.key);release(e.key)}
  else if(!held.has(e.key)){held.add(e.key);hit(e.key,+e.key-1)}
 }
 // A guest performance uses the same events, effects, muting and timeline
 // as a saved loop. It may only borrow an empty instrument. Never replace
 // a user's recording or write guest presets into their preferences.
 const hear=$('[data-hear]')
 let demonstrated=false
 const controls=['pointerdown','keydown','wheel','touchstart']
 function advanceTake(){
  const take=performanceTake
  const t=ac.currentTime-take.start
  if(t>=0&&take.step===0){
   take.step=1;state('record');strip.hidden=true;saveButton.disabled=true
  }
  if(t>=phrase&&take.step===1){
   take.step=2;state('play');dirty=true
  }
  if(t>=phrase+.81&&take.step===2){
   take.step=3;voice=lead.voice;paint(presets[voice])
  }
  if(t>=phrase+1.49&&take.step===3){
   take.step=4;mode=lead.mode;paint(modes[mode])
  }
  if(take.step===4){
   const u=t-phrase
   const turn=(a,b,time)=>Math.round(a+(b-a)*cap(time/.62,0,1))
   if(u>=2.38&&u<3.42)dial(knobs[1],turn(bed.space,lead.space,u-2.38))
   if(u>=3.42)dial(knobs[2],turn(bed.reverb,lead.reverb,u-3.42))
   if(u>=4.72){
    take.step=5
    ;({color,tone,space,reverb}=lead)
    ambience();paint(colors[color])
   }
  }
  // Enlarge the looping backing to three passes of four chords.
  // Seek just past the audio already sent so the join has a single attack.
  if(t>=2*phrase-.25&&take.step===5){
   take.step=6
   origin=take.start+2*phrase
   events=harmony().filter(e=>e.layer<2);length=3*phrase
   muted.push(false);mix();prepare();renderLayers()
   strip.querySelector('[data-layer="1"]').disabled=true
  }
  if(t>=3*phrase-.46&&take.step===6&&!take.melody){
   take.melody=true
   ;({voice,color}=solo)
   events.push(...harmony().filter(e=>e.layer===2))
   muted.push(false);mix();prepare();renderLayers()
   paint(presets[voice])
  }
  if(t>=phrase*5-.14&&take.step===6){
   take.step=7
   clearInterval(clock)
   pause()
   paint()
  }
  let next=null
  if(t>=0&&t<phrase)next=events.find(e=>e.at<=t&&t<e.at+e.gate)
  if(t>=2*phrase&&take.step===6)next=events.find(e=>e.layer===(take.melody?2:1)&&e.at<=t-2*phrase&&t-2*phrase<e.at+e.gate)
  if(next!==take.note){
   take.note=next
   for(const b of pads)b.toggleAttribute('data-live',next?.i===+b.dataset.note)
   if(next){color=next.color;shown=next.i;paint()}
  }
 }
 function finishTake(complete=false,keep=false){
  const take=performanceTake
  if(!take)return
  if(take.step===7)complete=true
  performanceTake=null;take.stop()
  delete panel.dataset.recital
  for(const b of pads)b.removeAttribute('data-live')
  if(complete)return
  if(keep&&take.step>=2){
   const second=strip.querySelector('[data-layer="1"]')
   if(second)second.disabled=false
   paint();return
  }
  pause(true)
  ;({key,voice,mode,tone,space,reverb,color}=take.before)
  // Stop even the long reverb return before the user's first new attack.
  meter?.disconnect()
  fx.dispose();fx=null;meter=null;buffer=null
  channels.length=0
  shown=0;paint()
 }
 function cancelStage(e){
  if(e?.target?.closest?.('[data-hear]'))return
  if(e?.isTrusted&&e.type==='keydown')parent.postMessage('violet:input','*')
  hear.hidden=true
  ac?.removeEventListener('statechange',resumeGuest)
  const keep=!!e?.target?.closest?.('[data-save],[data-loop],.sy-layers')
  finishTake(false,keep)
 }
 function resumeGuest(){if(ac?.state==='running'&&!hear.hidden)panel.perform()}
 // A tap here is a trusted gesture inside the phone. Preview the current
 // chord without starting a recording or adding anything to a loop.
 hear.onclick=()=>{
  start()
  if(!ac)return
  const preview=()=>{
   if(!visible||hear.hidden||ac.state!=='running')return
   demonstrated=true;hear.hidden=true
   const pad={i:0,key,mode,voice,color,releases:new Set()}
   const t=ac.currentTime+.012
   voicing(pad).forEach((pitch,j)=>note(pad,pitch,j,t+j*.042))
   for(const stop of pad.releases)stop(t+.74)
  }
  if(ac.state==='running')preview()
  else ac.resume().then(preview).catch(()=>{})
 }
 panel.occupied=()=>active.size||held.size||drag||sheet.open||overdub!==null||['play','armed','record'].includes(transport)
 panel.perform=()=>{
  if(!visible||performanceTake||transport!=='idle'||active.size||held.size||drag||sheet.open||document.hidden||host.hidden||matchMedia('(prefers-reduced-motion: reduce)').matches)return
  start()
  if(!ac)return
  if(ac.state!=='running'){
   hear.hidden=false;ac.addEventListener('statechange',resumeGuest)
   return
  }
  demonstrated=true;hear.hidden=true;ac.removeEventListener('statechange',resumeGuest)
  const before=sound()
  ;({key,mode,voice,color,space,tone,reverb}=bed)
  shown=0;ambience()
  panel.dataset.recital='playing'
  state('armed')
  paint('Twin saw')
  events=rhythm();length=phrase;muted=[false];mix()
  origin=turn=ac.currentTime+1.51;cursor=0;prepare()
  performanceTake={before,start:origin,step:0,stop:recital(panel,ac,origin,finishTake)}
  schedule();clock=setInterval(schedule,26)
 }
 function stageMessage(e){
  if(e.source!==parent)return
  const d=e.data
  if(d?.idleStop||d?.cueVisible===false||d?.launch||d?.film||d?.mail==='start'||d==='violet:home'||d?.robot==='begin')cancelStage()
 }
 function openStage(){
  for(const input of controls)window.addEventListener(input,cancelStage,{capture:true,passive:true})
  window.addEventListener('message',stageMessage)
  document.addEventListener('visibilitychange',cancelStage)
  parent.postMessage({synthOpen:true},'*')
 }
 function closeStage(){
  cancelStage()
  for(const input of controls)window.removeEventListener(input,cancelStage,true)
  window.removeEventListener('message',stageMessage)
  document.removeEventListener('visibilitychange',cancelStage)
  parent.postMessage({synthOpen:false},'*')
 }
 state('idle')
 return {onOpen(){
  openStage()
  hear.hidden=demonstrated
  visible=true;scope();addEventListener('keydown',keyboard);addEventListener('keyup',keyboard);addEventListener('blur',hush)
 },onClose(){
  visible=false;closeStage();sheet.close();settle();cancelAnimationFrame(frame)
  ac?.removeEventListener('statechange',refreshScope);meter?.disconnect();fx?.dispose();fx=null;meter=null;buffer=null;channels.length=0
  removeEventListener('keydown',keyboard);removeEventListener('keyup',keyboard);removeEventListener('blur',hush)
 }}
}

