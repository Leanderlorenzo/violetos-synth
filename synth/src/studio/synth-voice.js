// Recorded events keep their original degrees, not transposed note names.
// For the pulse, a long root and two short upbeats make one beat at 69 BPM.
export const presets=['Soft keys','Strings','Harp','Organ','Twin saw','Bloom','Tines','Brass']
export const modes=['Chord','Strum','Arp','Pulse']
export const colors=['Triad','7th','9th']
export const pulseStep=15/69
const scale=[0,2,4,5,7,9,11]
const chords=[[-12,0,4,7,12],[-10,2,5,9,14],[-8,-1,4,7,11],[-7,0,5,9,12],[-17,-1,2,7,11],[-15,0,4,9,12],[-13,-1,2,5,11]]
const pitch=i=>scale[i%7]+12*Math.floor(i/7)-12
export function voicing({i,color=0,voice}){
 // Fold the seven pads into one singing register, G4–F♯5 in D.
 if(voice===6){
  const root=scale[i]+(i<3?12:0)
  return color?[root,root+(color===1?7:12)]:[root]
 }
 if(!color&&voice<4)return chords[i]
 // Keep common tones in reach as the bass moves from C to E.
 if(voice===5&&i===2&&!color)return [-5,-1,4]
 const shape=color===2?[0,2,4,6,8]:color===1?[0,2,4,6]:[0,2,4]
 return shape.map(degree=>pitch(i+degree))
}
export function pulse(event,n){
 if(event.mode===3){
  const k=n%3
  const step=event.color===2?[0,4,8]:event.color===1?[0,4,6]:[0,2,4]
  return {pitch:pitch(event.i+step[k]),j:k,short:true,
   at:(4*Math.floor(n/3)+[0,2,3][k])*pulseStep,gate:(k===0?2:1)*pulseStep}
 }
 const notes=voicing(event),j=[0,2,3,4,1,2,4,3][n%8]%notes.length
 return {pitch:notes[j],j,short:true,at:n*.1875,gate:.1875}
}
export function expand(event){
 const notes=[]
 if(event.mode>=2){
  for(let n=0;;n++){
   const step=pulse(event,n)
   if(step.at>=event.gate-.00001)break
   notes.push({...event,...step,at:event.at+step.at,gate:Math.min(step.gate,event.gate-step.at)})
  }
 }else voicing(event).forEach((pitch,j)=>{
  const offset=j*(event.mode===1?.047:.006)
  if(offset<event.gate)notes.push({...event,j,pitch,at:event.at+offset,gate:event.gate-offset})
 })
 return notes
}

// An independent, modulated stereo pair gives Space a moving stereo image
// even when the hall is completely off. The direct path stays centered.
const rooms=new WeakMap()
function room(ac){
 if(rooms.has(ac))return rooms.get(ac)
 const rate=ac.sampleRate,ir=ac.createBuffer(2,Math.ceil(rate*6.8),rate)
 let seed=2543
 for(let ch=0;ch<2;ch++){
  const data=ir.getChannelData(ch)
  let dark=0,light=0
  for(let i=Math.floor(rate*.029);i<data.length;i++){
   seed=(Math.imul(seed,1664525)+1013904223)>>>0
   const white=seed/2147483648-1
   dark+=.19*(white-dark);light+=.64*(white-light)
   const x=i/data.length
   data[i]=(dark+.32*light*(1-x))*Math.min(1,(x-.004)*124)*(1-x)**3.4
  }
 }
 rooms.set(ac,ir)
 return ir
}
export function effects(ac){
 const input=ac.createBiquadFilter(),mix=ac.createGain(),dry=ac.createGain(),send=ac.createGain()
 const hall=ac.createConvolver(),master=ac.createDynamicsCompressor()
 input.Q.value=-2
 master.threshold.value=-14;master.knee.value=13;master.ratio.value=4
 master.attack.value=.004;master.release.value=.21
 hall.buffer=room(ac)
 input.connect(dry).connect(mix)
 mix.connect(master)
 mix.connect(hall).connect(send).connect(master)
 const chorus=ac.createGain(),sources=[]
 for(const side of [-1,1]){
  const delay=ac.createDelay(.09),osc=ac.createOscillator(),depth=ac.createGain(),panner=ac.createStereoPanner()
  delay.delayTime.value=side===1?.027:.015
  osc.frequency.value=side===1?.31:.219
  depth.gain.value=side*.0018;panner.pan.value=side
  osc.connect(depth).connect(delay.delayTime);osc.start()
  sources.push(osc)
  input.connect(delay).connect(panner).connect(chorus)
 }
 chorus.connect(mix)
 function set(tone,space,reverb){
  const s=space/100,r=reverb/100,t=ac.currentTime
  input.frequency.setTargetAtTime(430*31**(tone/100),t,.012)
  dry.gain.setTargetAtTime((1-.24*s)*(1-.27*r),t,.024)
  chorus.gain.setTargetAtTime(.57*s**1.55,t,.022)
  send.gain.setTargetAtTime(r*(.39+.28*r),t,.032)
 }
 return {input,master,set,dispose(){
  sources.forEach(o=>o.stop())
  input.disconnect();hall.disconnect();master.disconnect()
 }}
}
const components=[
 [['sine',1,1],['sine',2.002,.093],['sine',.997,.21]],
 [['sawtooth',.997,.58],['sawtooth',1.004,.49],['triangle',1,.67]],
 [['triangle',1,.83],['sine',2.012,.22],['sine',3.002,.12]],
 [['sine',1,.92],['sine',2,.5],['sine',3,.215],['sine',4,.18]],
 [['sawtooth',.998,.48],['sawtooth',1.004,.33],['sine',.5,.82],['triangle',1,.3]],
 [['sawtooth',.996,.44],['sawtooth',1.004,.41],['triangle',1,.7],['sine',.5,.24]],
 [['sine',1,.93],['triangle',.998,.37],['sawtooth',1.004,.16],['sine',2.002,.09]],
 [['horn',1,.93],['sawtooth',1.004,.43],['sawtooth',.995,.46],['sine',.5,.91]]
]
// A single-cycle brass sample. Staggered partials put the bite in the
// upper mids, with one shared wave table per audio context.
const horns=new WeakMap()
function horn(ac){
 if(!horns.has(ac)){
  const amps=[0,1,.79,.68,.45,.29,.36,.26,.18,.11,.08,.09,.054,.04,.021,.019]
  const phase=i=>i*i*.137
  horns.set(ac,ac.createPeriodicWave(Float32Array.from(amps,(a,i)=>a*Math.sin(phase(i))),Float32Array.from(amps,(a,i)=>a*Math.cos(phase(i)))))
 }
 return horns.get(ac)
}
export function soundNote(ac,target,pad,pitch,j,t,tone,short=false){
 const {key,voice,mode}=pad
 const hz=261.625565*2**((pitch+(key>6?key-12:key))/12)
 const filter=ac.createBiquadFilter(),env=ac.createGain(),stereo=ac.createStereoPanner()
 const beat=mode===3,brass=voice===7,bloom=voice===5,tines=voice===6
 stereo.pan.value=beat?[0,-.12,.12][j]:[0,-.28,.19,-.11,.24][j]
 const velocity=(j===0?.143:.104)*(short?1.18:1)
 const peak=beat?(j===0?.175:.157)*(voice===1||bloom?.81:1)
  :brass?(j?.108:.159):tines?(j?.09:.235):bloom?(pad.color===2?.084:.188):velocity*[1,.48,.87,.72,.52][voice]
 const attack=beat?.017:[.006,.103,.003,.024,.011,.128,.037,.052][voice]
 const end=beat?t+(j===0?2:1)*pulseStep+.056:t+(short?.68:voice===2?2.5:26)
 // A gentle brass swell for each new chord, with a much shorter
 // resonant sweep on the pulse. Keep the low octave under the attack.
 filter.Q.value=beat?.91:.43
 if(brass){
  filter.Q.value=.91
  filter.frequency.setValueAtTime(290,t)
  filter.frequency.exponentialRampToValueAtTime(820+tone*29,t+(beat?.039:.096))
  filter.frequency.exponentialRampToValueAtTime(480+tone*13,t+(beat?.2:.41))
 }else if(voice===4||bloom||tines){
  const cutoff=370+tone*25
  filter.frequency.setValueAtTime(beat?380:bloom?460:1120,t)
  filter.frequency.exponentialRampToValueAtTime(cutoff*(beat?1:bloom?1.22:1.95),t+(beat?.032:bloom?.19:.066))
  filter.frequency.exponentialRampToValueAtTime(cutoff*(beat?.29:bloom?.56:.83),t+(beat?.235:bloom?.84:.42))
 }else{
  filter.frequency.setValueAtTime(580+tone*tone*.91,t)
  filter.frequency.exponentialRampToValueAtTime(510+tone*16,t+.61)
 }
 env.gain.setValueAtTime(.00001,t);env.gain.linearRampToValueAtTime(peak,t+attack)
 if(beat){
  env.gain.linearRampToValueAtTime(peak*.82,end-.068)
  env.gain.exponentialRampToValueAtTime(.00001,end)
 }else{
  env.gain.exponentialRampToValueAtTime(peak*(voice===1||bloom||brass?.91:.54),t+.34)
  if(bloom||brass||voice===1)env.gain.linearRampToValueAtTime(peak*.68,end-.14)
  env.gain.exponentialRampToValueAtTime(.00001,end)
 }
 env.connect(filter).connect(stereo).connect(target)
 const oscillators=[]
 for(const [shape,ratio,level] of components[voice]){
  if(brass&&ratio===.5&&j!==0)continue
  const o=ac.createOscillator(),g=ac.createGain()
  if(shape==='horn')o.setPeriodicWave(horn(ac))
  else o.type=shape
  o.frequency.value=hz*ratio;g.gain.value=level
  if(brass){
   // A short breath, scoop and settle. Keep the sub on the root.
   o.detune.setValueAtTime(ratio===.5?0:ratio>1?-27:-47,t)
   o.detune.setTargetAtTime(0,t+.005,.026)
  }
  if(tines){
   // A bent tine settles into tune. The bright strike decays independently
   // of the longer, round fundamental, even on a held note.
   o.detune.setValueAtTime(ratio>2?5:-14,t)
   o.detune.setTargetAtTime(0,t+.006,.023)
   if(ratio===1){
    const tine=ac.createOscillator(),index=ac.createGain()
    tine.frequency.value=hz*2.006
    index.gain.setValueAtTime(hz*(.13+tone*.005),t)
    index.gain.exponentialRampToValueAtTime(hz*.018,t+.24)
    tine.connect(index).connect(o.frequency);tine.start(t);tine.stop(t+.36)
   }
  }
  if((beat&&voice===4)||bloom){
   o.detune.setValueAtTime(beat?-31:-13,t)
   o.detune.setTargetAtTime(0,t+.007,beat?.025:.057)
  }
  if(voice===0&&ratio===1){
   const mod=ac.createOscillator(),amount=ac.createGain()
   mod.frequency.value=hz*2.003
   amount.gain.setValueAtTime(hz*(.31+tone*.016),t)
   amount.gain.exponentialRampToValueAtTime(hz*.045,t+.46)
   mod.connect(amount).connect(o.frequency);mod.start(t);mod.stop(t+.7)
  }
  o.connect(g).connect(env);o.start(t);o.stop(end+.01);oscillators.push(o)
 }
 function drop(at){
  if(at>=end)return
  if(at<=t){for(const o of oscillators)o.stop(t);return}
  const stop=Math.max(t+.04,at)
  if(env.gain.cancelAndHoldAtTime)env.gain.cancelAndHoldAtTime(stop)
  else{env.gain.cancelScheduledValues(stop);env.gain.setTargetAtTime(peak*.4,stop,.025)}
  env.gain.setTargetAtTime(.00001,stop+.004,beat?.011:short?.075:bloom?.265:.16)
  for(const o of oscillators)o.stop(Math.min(end+.01,stop+(bloom?1.9:1.2)))
 }
 pad.releases.add(drop)
 oscillators[0].onended=()=>pad.releases.delete(drop)
}
