// The only entry points are the five published games and apps. Never open a phone-supplied URL.
const fs = require('node:fs')
const path = require('node:path')
const os = require('node:os')
const tls = require('node:tls')
const net = require('node:net')
const crypto = require('node:crypto')
const { execFileSync } = require('node:child_process')
const readline = require('node:readline')
const { launch } = require('./session.cjs')
const names = require('../titles.json')
const root = process.env.VIOLET_APPS_DATA || path.join(os.homedir(),'Library','Application Support','Violet Apps')
process.umask(0o077)
fs.mkdirSync(root,{recursive:true,mode:0o700})
const file = name => path.join(root,name)
function credentials(){
  if (!fs.existsSync(file('origin.der')) || !fs.existsSync(file('server.pem')) || !fs.existsSync(file('server.key')) || Date.parse(new crypto.X509Certificate(fs.readFileSync(file('server.pem'))).validTo) < Date.now()+86400000) {
    const dir = fs.mkdtempSync(path.join(root,'setup-'))
    const ssl = (...args) => execFileSync('/usr/bin/openssl',args,{cwd:dir,stdio:['ignore','ignore','pipe']})
    fs.writeFileSync(path.join(dir,'extensions.cnf'),[
      '[req]','distinguished_name=dn','[dn]','[ca]','basicConstraints=critical,CA:TRUE,pathlen:0',
      'keyUsage=critical,keyCertSign,cRLSign','[server]','subjectAltName=DNS:violet.local',
      'keyUsage=critical,digitalSignature','extendedKeyUsage=serverAuth','basicConstraints=critical,CA:FALSE'
    ].join('\n'))
    for(const key of ['origin.key','server.key'])ssl('ecparam','-name','prime256v1','-genkey','-noout','-out',key)
    ssl('req','-x509','-new','-key','origin.key','-sha256','-days','1825','-subj','/CN=Violet Apps local','-config','extensions.cnf','-extensions','ca','-out','origin.pem')
    ssl('req','-new','-key','server.key','-subj','/CN=violet.local','-out','req.pem')
    ssl('x509','-req','-in','req.pem','-CA','origin.pem','-CAkey','origin.key','-set_serial','2','-days','825','-sha256','-extfile','extensions.cnf','-extensions','server','-out','server.pem')
    ssl('x509','-in','origin.pem','-outform','DER','-out','origin.der')
    for(const f of ['server.key','server.pem','origin.der'])fs.renameSync(path.join(dir,f),file(f))
    fs.rmSync(dir,{recursive:true})
  }
  return {key:fs.readFileSync(file('server.key')),cert:fs.readFileSync(file('server.pem')),minVersion:'TLSv1.3'}
}
const credentialsTLS=credentials()
const ca=fs.readFileSync(file('origin.der'))
const len=Buffer.alloc(2);len.writeUInt16BE(ca.length)
const hash=b=>crypto.createHash('sha256').update(b).digest('hex')
const rl=readline.createInterface({input:process.stdin,output:process.stdout})
let pending=null, active=null
function approve(code,title,address){
  return new Promise(resolve=>{
    if(pending){resolve(false);return}
    const expire=setTimeout(()=>end(false),75000)
    const end=ok=>{clearTimeout(expire);pending=null;resolve(ok)}
    pending={code,end}
    console.log('\nPair '+title+' from '+address+'?')
    console.log('Check that your phone shows '+code+'. Type the matching code here and press Return. Otherwise press Return to decline.')
  })
}
rl.on('line',line=>{if(pending)pending.end(line.trim()===pending.code)})
rl.on('close',()=>{active?.destroy();setTimeout(()=>process.exit(),900)})
const secured=tls.createServer(credentialsTLS,socket=>{
  let buffer=Buffer.alloc(0), phase='hello',session=null, closed=false
  const send=(type,data=Buffer.alloc(0))=>{
    if(socket.destroyed)return false
    if(!Buffer.isBuffer(data))data=Buffer.from(data)
    const header=Buffer.alloc(5);header[0]=type.charCodeAt(0);header.writeUInt32BE(data.length,1)
    return socket.write(Buffer.concat([header,data]))
  }
  const fail=msg=>{if(!closed){send('E',msg);socket.end();phase='end'}}
  socket.on('error',()=>{})
  socket.on('close',()=>{
    closed=true
    if(active===socket){active=null;if(pending)pending.end(false)}
    session?.close().catch(()=>{})
  })
  socket.setTimeout(15000,()=>socket.destroy())
  socket.setNoDelay(true)
  async function hello(payload){
    phase='check'
    if(active && active!==socket)return fail('Another app is connected')
    const [id,key]=payload.toString().split(' ')
    if(!Object.hasOwn(names,id))return fail('Unknown app')
    active=socket
    const trust=file(id+'.paired')
    if(!key || !fs.existsSync(trust) || hash(key)!==fs.readFileSync(trust,'utf8')){
      const code=String(socket.exportKeyingMaterial(4,'EXPORTER-VioletApps').readUInt32BE()%1000000).padStart(6,'0')
      socket.setTimeout(90000)
      send('P')
      if(!await approve(code,names[id],socket.remoteAddress)||closed)return fail('Pairing cancelled')
      const token=crypto.randomBytes(32).toString('hex')
      fs.writeFileSync(trust,hash(token),{mode:0o600})
      send('K',token)
    }
    if(closed)return
    socket.setTimeout(20000)
    phase='loading'
    send('L')
    console.log('Opening '+names[id])
    const candidate=await launch(id,names[id],root,send,()=>socket.writableLength<240000,()=>socket.destroy())
    if(closed){await candidate.close();return}
    session=candidate
    phase='live'
    send('R')
  }
  socket.on('data',chunk=>{
    buffer=Buffer.concat([buffer,chunk])
    while(buffer.length>=5){
      const type=String.fromCharCode(buffer[0]),size=buffer.readUInt32BE(1)
      if(size>(type==='C'&&phase==='live'?800000:1024)){socket.destroy();return}
      if(buffer.length<5+size)break
      const data=buffer.subarray(5,5+size)
      buffer=buffer.subarray(5+size)
      if(type==='H'&&phase==='hello'){
        hello(data).catch(e=>{console.error(e.message);fail('Could not start Chrome on Mac')})
      }else if(type==='Q'){socket.end();return}
      else if(phase==='live')session.receive(type,data)
      else if(type!=='A'&&type!=='I'){socket.destroy();return}
    }
  })
})
secured.on('tlsClientError',()=>{})
const lan=a=>/^10\.|^192\.168\.|^172\.(1[6-9]|2[0-9]|3[01])\./.test(a)
const ips=Object.entries(os.networkInterfaces()).sort(([a],[b])=>Number(!/^en[0-9]+$/.test(a))-Number(!/^en[0-9]+$/.test(b))).flatMap(([,addresses])=>addresses).filter(a=>a.family==='IPv4'&&lan(a.address)).map(a=>a.address)
const host=process.env.VIOLET_APPS_HOST||ips[0]||'127.0.0.1'
if(host!=='127.0.0.1'&&!ips.includes(host))throw Error('Choose a local network address')
const server=net.createServer(sock=>{
  sock.on('error',()=>{})
  if(process.env.VIOLET_LOCAL_TEST==='1' && sock.remoteAddress!==host){sock.destroy();return}
  sock.setTimeout(9000,()=>sock.destroy())
  sock.write(Buffer.concat([len,ca]))
  secured.emit('connection',sock)
})
server.maxConnections=10
server.on('error',e=>{console.error(e.message);process.exit(1)})
server.listen(7849,host,()=>{
  console.log('\nViolet Apps     '+host+'\n')
  console.log(host==='127.0.0.1'?'Local test only. Connect this Mac to Wi-Fi for phone access.':'Enter this address on your Violet phone on the same Wi-Fi.')
  console.log('Keep this window open. Press Control-C to stop.')
})
process.once('SIGINT',()=>{active?.destroy();server.close();setTimeout(()=>process.exit(),800)})
