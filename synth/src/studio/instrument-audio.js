// The phone lives in a sandboxed frame. Only a real gesture in this
// document can unlock its output, including the touchend after a first tap.
let context
function resume(ctx){
 if(ctx.state!=='closed'&&ctx.state!=='running')ctx.resume().catch(()=>{})
}
export function instrumentAudio(){
 const Sound=window.AudioContext||window.webkitAudioContext
 if(!Sound)return
 if(!context||context.state==='closed'){
  context=new Sound({latencyHint:'interactive'})
  const ctx=context
  ctx.addEventListener('statechange',()=>{
   if(ctx.state==='interrupted'&&!document.hidden)resume(ctx)
  })
 }
 resume(context)
 return context
}
export function selectPlayback(){
 // Use the browser's media route when a musical instrument is played.
 try{
  const session=navigator.audioSession
  if(session&&session.type==='auto')session.type='playback'
 }catch{}
}
if(typeof window!=='undefined'){
 const unlock=e=>{
  if(!e.isTrusted||document.documentElement.hasAttribute('data-pocket'))return
  if(e.target.closest?.('.vsyn,.vp-keys,.vt-presets'))selectPlayback()
  if(context?.state==='running')return
  const ctx=instrumentAudio()
  if(!ctx)return
  // Prime the output during the gesture itself, before async app launches.
  const pulse=ctx.createBufferSource()
  pulse.buffer=ctx.createBuffer(1,1,ctx.sampleRate)
  pulse.connect(ctx.destination)
  pulse.onended=()=>pulse.disconnect()
  pulse.start()
 }
 for(const event of ['pointerdown','touchend','keydown','click'])
  window.addEventListener(event,unlock,{capture:true,passive:true})
 const recover=()=>{if(context&&!document.hidden)resume(context)}
 document.addEventListener('visibilitychange',recover)
 window.addEventListener('pageshow',recover)
}
