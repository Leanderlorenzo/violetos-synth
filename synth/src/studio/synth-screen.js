const slew=(a,b,dt,rise,fall)=>a+(b-a)*-Math.expm1(-dt/(b>a?rise:fall))
// A short triggered sweep keeps a sustained note legible. Use one FFT
// analyser for the white trace, with the tap after the stereo effects and limiter.
export function instrumentScreen(scope){
 const c=scope.getContext('2d')
 const {width:w,height:h}=scope,mid=h/2
 const points=128,trace=new Float32Array(points+1),window=new Float32Array(points+1)
 for(let i=0;i<=points;i++)window[i]=Math.min(1,Math.sin(i/points*Math.PI)*4)
 let last=0,peak=0,resting=false
 return (wave,meter,now=performance.now())=>{
  const dt=Math.max(.001,Math.min(.1,(now-last)*.001))
  last=now
  let top=0,start=0
  if(wave){
   // Trigger on the first rising crossing above a small noise floor.
   for(let i=1;i<=wave.length/2;i++){
    top=Math.max(top,Math.abs(wave[i]))
    if(!start&&wave[i-1]<=0&&wave[i]>0&&wave[i+3]>.001)start=i
   }
  }
  peak=meter?slew(peak,top,dt,.013,.21):0
  const silent=peak<.0006
  if(resting&&silent)return
  resting=silent
  const gain=1.55/(.044+peak),step=meter?meter.context.sampleRate*.015/points:0
  const blend=1-Math.exp(-dt/.021)
  c.clearRect(0,0,w,h)
  c.beginPath()
  c.moveTo(0,mid)
  let y=mid
  for(let i=0;i<=points;i++){
   const j=Math.min(wave?.length-3||0,start+Math.round(i*step))
   const v=silent?0:(wave[j]+wave[j+1]*2+wave[j+2])*.25
   trace[i]=silent?0:trace[i]+(Math.tanh(v*gain)-trace[i])*blend
   const next=mid-window[i]*trace[i]*(mid-6),x=i*w/points
   if(i)c.quadraticCurveTo(x-w/points,y,x-w/(2*points),(y+next)/2)
   y=next
  }
  c.lineTo(w,mid)
  c.lineJoin=c.lineCap='round'
  c.strokeStyle=silent?'#ffffff88':'#fff';c.lineWidth=silent?2.8:5.2;c.stroke()
 }
}
