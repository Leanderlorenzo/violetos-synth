// Runs before each original document. Only bridge media for this one app.
function media(id) {
  if (window !== top) return
  if (id === 'scanner') {
    const canvas = document.createElement('canvas')
    const ctx = canvas.getContext('2d',{alpha:false})
    const capture = navigator.mediaDevices
    let stream, starting
    Object.defineProperty(capture, 'getUserMedia', {value: async () => {
      await new Promise((resolve,reject)=>{
        starting={resolve,reject}
        window.violetCamera(true)
        setTimeout(()=>{if(starting?.resolve===resolve){starting=null;reject(Error('Camera timeout'));window.violetCamera(false)}},60000)
      })
      stream=canvas.captureStream(12)
      const track=stream.getVideoTracks()[0], stop=track.stop.bind(track)
      track.stop=()=>{stop();window.violetCamera(false);stream=null}
      return stream
    }})
    window.phoneImage=(w,h,b64)=>{
      if(!w){starting?.reject(Error('Camera unavailable'));starting=null;return}
      if(!stream&&!starting)return
      const data=atob(b64)
      if(data.length!==w*h)return
      if(canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h}
      const img=ctx.createImageData(w,h), u32=new Uint32Array(img.data.buffer)
      for(let i=0;i<data.length;i++)u32[i]=0xff000000|data.charCodeAt(i)*0x010101
      ctx.putImageData(img,0,0)
      starting?.resolve();starting=null
    }
  }
  if(['scanner','synth','mad-max','mulholland-d'].includes(id)){
    const connect=AudioNode.prototype.connect
    const taps=new WeakMap()
    AudioNode.prototype.connect=function(to,...args) {
      const result=connect.call(this,to,...args)
      const ctx=this.context
      if(to!==ctx.destination||!(ctx instanceof AudioContext))return result
      let bridge=taps.get(ctx)
      if(!bridge){
        bridge=ctx.createScriptProcessor(1024,2,1)
        let queued=0
        bridge.onaudioprocess=({inputBuffer:input})=>{
          if(queued>4)return
          const a=input.getChannelData(0), b=input.getChannelData(1), step=input.sampleRate/48000
          const raw=new Int16Array(Math.round(a.length/step))
          let loud=false
          for(let i=0;i<raw.length;i++){
            const j=Math.min(a.length-1,Math.floor(i*step))
            const v=(a[j]+b[j])*16383
            if(Math.abs(v)>1)loud=true
            raw[i]=Math.max(-32767,Math.min(32767,v))
          }
          if(!loud)return
          queued++
          window.violetAudio(btoa(String.fromCharCode(...new Uint8Array(raw.buffer)))).catch(()=>{}).finally(()=>queued--)
        }
        connect.call(bridge,ctx.destination)
        taps.set(ctx,bridge)
      }
      connect.call(this,bridge)
      return result
    }
  }
  if(id==='synth'){
    addEventListener('focusin',e=>{if(e.target instanceof HTMLInputElement)window.violetKeyboard(true)})
    addEventListener('focusout',e=>{if(e.target instanceof HTMLInputElement)window.violetKeyboard(false)})
  }
}
module.exports=media
