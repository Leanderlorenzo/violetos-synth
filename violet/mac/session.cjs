const {chromium}=require('playwright-core')
const fs=require('node:fs')
const path=require('node:path')
const {execFile}=require('node:child_process')
const media=require('./media.cjs')

async function launch(id,name,root,send,ready,disconnect){
  const url='https://'+id+'.violet.invalid/'
  const data=path.join(root,id+'.json')
  const file=path.resolve(__dirname,'../../Titles',name.replaceAll(' ','-')+'.html')
  const original=fs.readFileSync(file)
  const game=id==='mad-max'||id==='mulholland-d'
  const browser=await chromium.launch({channel:'chrome',headless:true,chromiumSandbox:true,args:['--mute-audio','--disable-background-networking','--autoplay-policy=no-user-gesture-required']})
  let closed=false
  try{
    const context=await browser.newContext({
      viewport:{width:360,height:800},hasTouch:true,deviceScaleFactor:2,isMobile:false,
      storageState:fs.existsSync(data)?data:undefined,acceptDownloads:false,serviceWorkers:'block'
    })
    await context.route('**/*',route=>{
      const dest=new URL(route.request().url())
      if(dest.href===url)return route.fulfill({body:original,contentType:'text/html; charset=utf-8'})
      if(id==='scanner'&&dest.protocol==='https:'&&['world.openfoodfacts.org','images.openfoodfacts.org'].includes(dest.hostname)&&['GET','OPTIONS'].includes(route.request().method()))return route.continue()
      if(route.request().isNavigationRequest() && dest.hostname==='violet-phone-studio.leanderlorenzo.chatgpt.site')send('X')
      return route.abort()
    })
    const page=await context.newPage()
    page.on('crash',disconnect)
    page.on('close',()=>{if(!closed)disconnect()})
    page.on('popup',p=>p.close().catch(()=>{}))
    page.on('pageerror',e=>console.error(name,e.message.slice(0,155)))
    if(id==='sketch')page.on('filechooser',async chooser=>{
      // No remote file path ever reaches the Mac. The owner selects the guide.
      execFile('/usr/bin/osascript',['-e','POSIX path of (choose file with prompt "Choose a local trace guide for Violet Sketch" of type {"public.png","public.jpeg","org.webmproject.webp"})'],{timeout:60000},(err,p)=>{
        if(!err&&!closed)chooser.setFiles(p.trim()).catch(()=>{})
      })
    })
    const cdp=await context.newCDPSession(page)
    await page.exposeFunction('violetAudio',s=>{if(!closed&&ready()&&s.length<8192)send('S',Buffer.from(s,'base64'))})
    await page.exposeFunction('violetCamera',on=>{if(id==='scanner')send(on?'C':'D')})
    await page.exposeFunction('violetKeyboard',on=>{if(id==='synth')send(on?'B':'b')})
    // Apply viewport metrics on the same session that captures frames.
    // Otherwise headless Chrome streams the outer window including its minimum-width gutter.
    await cdp.send('Emulation.setDeviceMetricsOverride',{width:360,height:800,deviceScaleFactor:2,mobile:false,screenWidth:360,screenHeight:800})
    await cdp.send('Emulation.setTouchEmulationEnabled',{enabled:true,maxTouchPoints:10})
    await page.addInitScript(media,id)
    await page.goto(url,{waitUntil:'domcontentloaded',timeout:15000})
    let last=0,pending=0,saving=false,photo=false,snapshot=''
    async function persist(){
      if(saving)return
      saving=true
      try{
        const state=await context.storageState()
        if(!state.origins.length&&!fs.existsSync(data))return
        const next=JSON.stringify(state)
        if(next===snapshot)return
        fs.writeFileSync(data+'.tmp',next,{mode:0o600});fs.renameSync(data+'.tmp',data);snapshot=next
      }catch(e){if(!closed)console.error('Could not save',name,e.message)}
      finally{saving=false}
    }
    function paint(jpg){
      if(closed||pending>=2||!ready())return
      last=Date.now()
      pending++
      send('F',Buffer.from(jpg,'base64'))
    }
    const opts={format:'jpeg',quality:game?83:93}
    cdp.on('Page.screencastFrame',e=>{
      cdp.send('Page.screencastFrameAck',{sessionId:e.sessionId}).catch(()=>{})
      if(Date.now()-last>=24)paint(e.data)
    })
    await cdp.send('Page.startScreencast',{...opts,everyNthFrame:1})
    const save=setInterval(persist,2300)
    // Capture the settled frame too. Chrome can stop emitting as soon as the page stops moving.
    let taking=false
    const pulse=setInterval(async()=>{
      if(closed||taking||pending>0||Date.now()-last<450)return
      taking=true
      const prev=last
      try{const result=await cdp.send('Page.captureScreenshot',opts);if(last===prev)paint(result.data)}
      catch{}finally{taking=false}
    },240)
    const contacts=new Map()
    const dispatch=type=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints:[...contacts.values()]}).catch(()=>{})
    let lifting=null, liftedAt=0
    function release(slot){
      if(lifting)clearTimeout(lifting)
      lifting=null
      contacts.delete(slot)
      dispatch('touchEnd')
    }
    function touch(msg){
      if(msg.length!==6 && msg.length!==14)return
      const stamp=msg.length===14?Number(msg.readBigUInt64BE(6))/1000:performance.now()
      const slot=msg[1]
      let action=msg[0]
      if(slot>15||action<1||action>3)return
      const point={x:Math.min(359.9,msg.readUInt16BE(2)/2),y:Math.min(799.9,msg.readUInt16BE(4)/2),id:slot,radiusX:2,radiusY:2,force:0.75}
      // Violet's emulator can briefly lift and re-press mid-swipe. Rejoin only
      // a nearby continuation using phone time so network jitter is irrelevant.
      if(lifting){
        const last=contacts.values().next().value
        if(action===1 && stamp-liftedAt<55 && last.id===slot && Math.hypot(last.x-point.x,last.y-point.y)<21){
          clearTimeout(lifting)
          lifting=null
          action=2
        }else release(last.id)
      }
      if(action!==1&&!contacts.has(slot))return
      if(action===3){
        const last=contacts.get(slot)
        if(id==='sketch'&&contacts.size===1&&last.y>100&&last.y<615){
          liftedAt=stamp
          lifting=setTimeout(()=>release(slot),245)
        }
        else release(slot)
      }else{
        contacts.set(slot,point)
        dispatch(action===1?'touchStart':'touchMove')
      }
    }
    function receive(type,msg){
      if(type==='A')pending=Math.max(0,pending-1)
      if(type==='T')touch(msg)
      if(type==='K'&&id==='synth'){
        const s=msg.toString()
        if(['Enter','Backspace','Escape'].includes(s))page.keyboard.press(s).catch(()=>{})
        else if(s.length<=4)page.keyboard.insertText(s).catch(()=>{})
      }
      if(type==='C'&&id==='scanner'&&!photo){
        photo=true
        const fmt=msg.length>=4?[msg.readUInt16BE(0),msg.readUInt16BE(2),msg.subarray(4).toString('base64')]:[0,0,'']
        page.evaluate(a=>window.phoneImage(...a),fmt).catch(()=>{}).finally(()=>{photo=false;send('c')})
      }
    }
    return {receive,async close(){
      closed=true
      clearInterval(pulse);clearInterval(save);clearTimeout(lifting)
      await persist()
      await browser.close()
    }}
  }catch(e){closed=true;await browser.close();throw e}
}
module.exports={launch}
