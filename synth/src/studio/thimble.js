import {ease} from './score.js'
import {escapement} from './escapement.js'

import {SphereGeometry,CylinderGeometry,TorusGeometry,BoxGeometry} from 'three'
import {packed,T,X,Y,Z,H} from './kinematics.js'
import {pod,barrel,tab} from './thumb-drive.js'

// Split the original local triangles on the carriage's actual parting
// planes, interpolating normals on both sides of each seam. No rest-pose
// replacement mesh or nonuniform scaling of the fingertip is needed.
function cut(poly,axis,level,side){
 const out=[]
 for(let i=0;i<poly.length;i++){
  const a=poly[i],b=poly[(i+1)%poly.length]
  const u=side*(a[axis]-level),v=side*(b[axis]-level)
  if(u>=0)out.push(a)
  if(u*v<0)out.push(a.map((x,j)=>x+(b[j]-x)*u/(u-v)))
 }
 return out
}
function cartridge(mesh,id,vertices,indices,bank){
 const data=mesh.vertices
 function panel(points,n,mat){
  if(points.length<3)return
  const start=vertices.length/7
  for(const p of points)vertices.push(...p,65536+128*n+mat)
  for(let k=2;k<points.length;k++)indices.push(start,start+k-1,start+k)
 }
 for(let i=0;i<mesh.indices.length;i+=3){
  const offset=mesh.indices[i]*7,tag=data[offset+6]
  const joint=Math.floor(tag/128)%64
  if(tag<65536||joint>id||joint<id-(bank?2:0))continue
  const triangle=[]
  for(let j=0;j<3;j++){
   const k=mesh.indices[i+j]*7
   triangle.push(Array.from(data.subarray(k,k+6)))
  }
  if(joint<id){
   const n=joint===id-2?6:9
   // Keep the bridge and pivots on the load path, split only the shell.
   if(![10,15,20,21].includes(tag%128))panel(triangle,n,tag%128)
   else for(let side=0;side<2;side++)panel(cut(triangle,0,0,side?1:-1),n+1+side,tag%128)
   continue
  }
  if(!bank)panel(cut(triangle,1,.53,-1),2,tag%128)
  const shell=cut(triangle,1,.53,1)
  for(let j=0;j<4;j++){
   const petal=cut(cut(shell,0,0,j&1?1:-1),2,0,j&2?1:-1)
   panel(cut(petal,1,1.36,bank?1:-1),(bank?2:3)+j,tag%128)
  }
 }
}
// Adapted from Violet Studio. Return the pencil's three indexed batches to
// Three.js so that the original bones can be driven on a blank sheet.
export function pencilBatches(mesh){
 const vertices=[],indices=[],ranges={}
 const steel=29,brass=30,liner=31,chrome=32,china=25
 function piece(bone,mat,mesh,frame){
  if(frame)mesh.applyMatrix4(frame)
  const {position:p,normal:n}=mesh.attributes,start=vertices.length/7
  for(let i=0;i<p.count;i++)vertices.push(p.getX(i),p.getY(i),p.getZ(i),n.getX(i),n.getY(i),n.getZ(i),65536+128*bone+mat)
  for(const i of mesh.index.array)indices.push(start+i)
  mesh.dispose()
 }
 function tube(n,mat,lo,hi,r,end=r,sides=20,frame,hollow=false){
  piece(n,mat,new CylinderGeometry(end,r,hi-lo,sides,1,hollow).translate(0,(hi+lo)/2,0),frame)
 }
 function rim(n,mat,y,r,w,frame){
  piece(n,mat,new TorusGeometry(r,w,7,26).rotateX(Math.PI/2).translate(0,y,0),frame)
 }
 function ball(n,mat,x,y,z,r,h=r,d=r){
  piece(n,mat,new SphereGeometry(1,18,12).scale(r,h,d).translate(x,y,z))
 }
 function bearing(n,r){
  ball(n,liner,0,0,0,r)
  for(const sign of [-1,1]){
   const angle=X(sign*90)
   tube(n,chrome,r*.68,r*.89,.77*r,.68*r,18,angle)
   tube(n,steel,r*.892,r*.95,.54*r,.54*r,18,angle)
   tube(n,liner,r*.95,r*.98,.26*r,.26*r,6,angle)
   rim(n,brass,r*.929,.584*r,.049*r,angle)
   if(sign>0)for(let i=0;i<6;i++){
    const a=i*Math.PI/3
    ball(n,liner,.48*r*Math.cos(a),.48*r*Math.sin(a),r*.951,.016)
   }
  }
 }
 function model(id,build){const start=indices.length;build();ranges[id]=[start*4,indices.length-start]}
 for(const mode of ['pencil','eraser'])model(mode,()=>{
  const hinge=H(Y(-22),T(.82,1.36,0))
  tube(2,steel,-.16,.16,.086,.086,18,H(hinge,X(90)))
  rim(2,chrome,1.342,.448,.037)
  rim(15,liner,1.385,.452,.036)

  tube(12,steel,-.69,.78,.36,.343,28,undefined,true)
  for(let i=0;i<5;i++)rim(12,i===4?brass:chrome,.31+i*.092,.353,.024)
  tube(13,liner,-.78,.73,.298,.291,24,undefined,true)
  tube(13,chrome,.24,.58,.312,.305,24,undefined,true)
  rim(13,brass,.638,.297,.022)
  rim(13,steel,.737,.28,.032)
  if(mode==='pencil'){
   tube(14,26,-1.86,-.865,.254,.254,8)
   tube(14,27,-.867,-.28,.255,.099,16)
   tube(14,33,-.281,0,.102,.012,18)
   for(let i=0;i<8;i++)tube(14,27,-.946,-.836,.024,.02,9,H(Y(i*45),T(0,0,.222)))
   rim(14,brass,-1.116,.244,.019)
   rim(14,liner,-1.176,.244,.012)
  }else{
   tube(14,steel,-1.85,-.565,.234)
   for(let j=0;j<3;j++)rim(14,chrome,-.755+j*.075,.255,.025)
   tube(14,28,-.565,-.13,.257)
   ball(14,28,0,-.13,0,.257,.13,.257)
  }
 })
 const common=indices.length*4
 tube(2,liner,.14,1.31,.455,.421,28,undefined,true)
 tube(2,steel,.48,.795,.513,.469,32,undefined,true)
 rim(2,chrome,.511,.502,.037)
 rim(2,brass,.744,.474,.024)
 for(let j=0;j<4;j++){
  const n=7+j
  tube(n,steel,-.48,.46,.063)
  tube(n,chrome,.41,.67,.045)
  tube(n,brass,.312,.371,.078)
  tube(tab(j),chrome,-.29,0,.052)
  tube(tab(j),steel,-.064,.033,.083,.092,12)
  rim(tab(j),brass,-.047,.085,.016)
  const x=j&1?1:-1,z=j&2?1:-1
  // A black backing, guide runner and brass release pin inside each panel.
  const rail=T(.183*x,0,.183*z)
  tube(3+j,liner,.539,1.355,.219,.17,14,rail)
  tube(3+j,chrome,.577,1.35,.042,.042,10,T(x*.04,0,z*.354))
  tube(3+j,brass,.692,1.335,.033,.033,10,T(x*.331,0,z*.046))
  ball(3+j,chrome,x*.23,1.336,z*.23,.119,.112,.119)
 }
 for(let j=0;j<8;j++){
  const q=j*Math.PI/4
  tube(11,j%4?steel:brass,.77,1.31,.045,.027,9,T(.418*Math.cos(q),0,.418*Math.sin(q)))
 }
 rim(11,chrome,1.268,.42,.039)
 rim(11,brass,1.191,.42,.019)
 const primaryEnd=indices.length
 // Recessed catches, return springs and ceramic liners inside the nose.
 for(let i=0;i<4;i++){
  const x=i&1?1:-1,z=i&2?1:-1
  tube(2+i,liner,1.359,1.984,.183,.158,16,T(.184*x,0,.184*z))
  ball(2+i,steel,x*.166,1.946,z*.166,.159,.212,.162)
  tube(2+i,chrome,1.37,1.963,.038,.026,10,T(.058*x,0,.36*z))
  tube(2+i,brass,1.404,1.922,.028,.028,10,T(.335*x,0,.045*z))
  tube(12+i,brass,-.134,.134,.091,.091,18,X(90))
  for(const s of [-1,1])rim(12+i,chrome,s*.139,.077,.017,X(90))
 }
 for(let i=0;i<6;i++){
  const n=16+i
  ball(n,steel,0,0,0,.153,.074,.152)
  tube(n,chrome,-.063,.071,.097,.107,14)
  tube(n,brass,.068,.087,.048,.051,12)
 }
 for(const [n,l] of [[6,2.54],[9,1.67]]){
  tube(n,steel,.21,l,.425,.37,22)
  // A telescoping bus in the space revealed between the main plates.
  const z=n===6?.778:.632
  for(const sign of [-1,1]){
   const rail=T(.112*sign,0,z)
   tube(n,steel,.565,l,.067,.066,16,rail)
   tube(n,chrome,1.02,l-.141,.069,.066,14,rail)
   for(let j=0;j<5;j++)rim(n,j===2?brass:liner,.69+.059*j,.071,.016,rail)
   tube(n,brass,.63,l-.065,.024,.024,12,T(.039*sign,0,z+.035))
  }
  for(let i=0;i<8;i++){
   const spine=H(Y(45*i),T(0,0,.439))
   tube(n,chrome,.26,l,.046,.028,12,spine)
   tube(n,brass,.39,.48,.066,.066,12,spine)
   for(let j=0;j<5;j++)rim(n,steel,.71+j*.106,.057,.022,spine)
  }
 }
 // Overlapping return shutters, brushed runners and pivoting lock bars.
 for(let i=0;i<4;i++){
  const n=22+2*i
  piece(n,steel,new BoxGeometry(.137,.52,.07),T(0,0,0))
  piece(n,chrome,new BoxGeometry(.093,.45,.019),T(0,0,.041))
  for(let j=0;j<3;j++)piece(n,liner,new BoxGeometry(.098,.023,.018),T(0,-.166+.053*j,.049))
  tube(n+1,chrome,-.023,.257,.043,.041,12,T(0,0,.032))
  tube(n+1,steel,-.068,.092,.069,.069,16,X(90))
  rim(n+1,chrome,.092,.062,.013,X(90))
  tube(n+1,brass,.092,.106,.032,.032,12,X(90))
 }
 // Curved, nested metal leaves. Build only the visible sector of each
 // cylinder. The machined edge, tang and paired pins move as a rigid unit.
 for(let j=0;j<4;j++){
  const k=30+j*3
  piece(k,liner,new BoxGeometry(.196,.364,.107),T(0,.101,0))
  for(const side of [-1,1]){
   tube(k,chrome,-.097,.322,.031,.032,10,T(.084*side,0,.046))
   tube(k+1,steel,-.047,.051,.069,.069,14,H(T(.149*side,0,0),Z(90)))
   piece(k+1,chrome,new BoxGeometry(.061,.451,.049),T(.142*side,.206,.008))
  }
  function leaf(material,lo,hi,r,w){
   const surface=new CylinderGeometry(r,r,hi-lo,12,1,true,-w/2,w)
   piece(k+1,material,surface,T(0,(lo+hi)/2,-.454))
  }
  leaf(steel,.05,.51,.514,1.32)
  leaf(chrome,.46,.52,.53,1.32)
  leaf(brass,.402,.428,.523,1.24)
  leaf(chrome,.132,.164,.529,1.22)
  for(let i=-1;i<2;i++)piece(k+1,liner,new BoxGeometry(.032,.147,.017),H(T(0,.288,-.454),Y(12*i),T(0,0,.515)))
  tube(k+2,brass,-.098,.095,.05,.05,12,X(90))
  rim(k+2,steel,.09,.056,.017,X(90))
 }

 cartridge(mesh,4,vertices,indices,true)
 const end=indices.length
 cartridge(mesh,4,vertices,indices,false)
 const [offset,count]=ranges.pencil
 return {vertices:new Float32Array(vertices),head:[...indices.slice(offset/4,offset/4+count),...indices.slice(common/4,primaryEnd),...indices.slice(end)],rack:indices.slice(primaryEnd,end)}
}
