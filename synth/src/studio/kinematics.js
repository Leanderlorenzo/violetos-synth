/* All positions in cm. Right-handed wrist space, +Y toward the fingers,
   +Z on the palmar side. Local +X is the IP hinge shaft. The artist can
   drive MCP spread, MCP flexion, PIP and DIP independently. */
import {Matrix4 as Matrix,Vector3 as Vector,Quaternion} from 'three'
export const v=(...xyz)=>new Vector(...xyz),pt=(m,x=0,y=0,z=0)=>v(x,y,z).applyMatrix4(m)
export const rad=Math.PI/180,clamp=(x,a=0,b=1)=>Math.min(b,Math.max(a,x)),ease=t=>clamp(t)**2*(3-2*clamp(t))
export const T=(x,y,z)=>new Matrix().makeTranslation(x,y,z)
export const X=a=>new Matrix().makeRotationX(a*rad),Y=a=>new Matrix().makeRotationY(a*rad),Z=a=>new Matrix().makeRotationZ(a*rad)
export const H=(base,...a)=>a.reduce((m,b)=>m.multiply(b),base.clone())
export const vec=a=>v(...a)
export const axes=(o,y,z)=>{
 const x=y.clone().cross(z).normalize()
 return new Matrix().makeBasis(x,y,x.clone().cross(y)).setPosition(o)
}
export const axis=(m,j)=>new Vector().setFromMatrixColumn(m,j)
export const rays=[
 {base:[-1.94,2.06,.14],root:[-2.94,8.72,.14],l:[4.18,2.48,1.72],w:.946},
 {base:[-.65,2.14,-.12],root:[-.94,9.09,-.11],l:[4.52,2.77,1.83],w:.979},
 {base:[.65,2.07,-.1],root:[1.075,8.61,.014],l:[4.22,2.59,1.75],w:.922},
 {base:[1.87,1.89,.15],root:[2.91,7.67,.35],l:[3.37,1.94,1.48],w:.782},
 {base:[-2.14,2.18,.71],l:[4.42,3.15,2.23],w:1.09}
]
export const digits=['Index','Middle','Ring','Little','Thumb']
export const link=(i,j)=>6+3*i+j
export const slide=(i,j,k)=>21+(2*i+j)*4+k
export const bones=61
export function mount(out,palm,cup,forearm){
 out[0]=forearm;out[1]=palm
 return rays.slice(0,4).map(({base,root},i)=>{
  const g=i<2?0:i===2?.48:1
  const local=H(palm,T(...base),Y(-g*cup*.68),X(g*cup*.59),Z(-g*cup*.28))
  const knuckle=vec(root).sub(vec(base)).applyMatrix4(local)
  out[i+2]=axes(pt(local),knuckle.clone().sub(pt(local)).normalize(),axis(local,2))
  return local.clone().setPosition(knuckle)
 })
}
export function finger(out,base,i,[spread,mcp,pip,dip,roll=0],strokes=[0,0]){
 const l=rays[i].l
 const first=H(base,Z(spread),Y(roll),X(mcp))
 const second=H(first,T(0,l[0]+strokes[0],0),X(pip))
 const third=H(second,T(0,l[1]+strokes[1],0),X(dip))
 return assemble(out,i,[first,second,third],strokes)
}
export function assemble(out,i,parts,strokes=[0,0]){
 for(let j=0;j<3;j++)out[link(i,j)]=parts[j]
 for(let j=0;j<2;j++){
  const parent=parts[j+(i===4?1:0)]
  for(let k=0;k<4;k++)out[slide(i,j,k)]=H(parent,T(0,strokes[j]*(k+1)/4,0))
 }
 const last=out[slide(i,1,3)]
 return pt(i===4?last:parts[2],0,rays[i].l[2],0)
}
/* The thumb metacarpal sweeps across the palm. Coupled axial rotation
   opposes the pad. The MCP and IP share their bend plane. */
function oppose(out,palm,[splay,flex,twist,mcp,ip],strokes){
 const root=H(palm,T(...rays[4].base),Z(splay),X(flex),Y(twist))
 const a=H(root,T(0,rays[4].l[0],0),X(mcp))
 const b=H(a,T(0,rays[4].l[1]+strokes[0],0),X(ip))
 assemble(out,4,[root,a,b],strokes)
}
// Bend a pair in the plane containing the target and an anatomical pole.
export function triangle(start,end,a,b,pole){
 const u=end.clone().sub(start),r=Math.max(1e-6,u.length());u.divideScalar(r)
 const q=(a*a+r*r-b*b)/(2*r)
 const h=Math.sqrt(Math.max(0,a*a-q*q))
 return start.clone().addScaledVector(u,q).addScaledVector(pole.clone().addScaledVector(u,-pole.dot(u)).normalize(),h)
}
export function chain(o,a,b,c,normal){
 const u=a.clone().sub(o).normalize(),v=b.clone().sub(a).normalize(),w=c.clone().sub(b).normalize()
 const hinge=v.clone().cross(w).normalize()
 const z=t=>hinge.clone().cross(t)
 return [axes(o,u,normal||z(u)),axes(a,v,z(v)),axes(b,w,z(w))]
}
export function aimed(out,palm,target,pole,bend,extra=0){
 const [a,b,c]=rays[4].l,base=pt(palm,...rays[4].base)
 const first=extra*.59,second=extra-first,B=b+first,C=c+second
 const len=Math.sqrt(B*B+C*C+2*B*C*Math.cos(bend*rad))
 const A=triangle(base,target,a,len,pole)
 const D=triangle(A,target,B,C,pole.clone().addScaledVector(A.clone().sub(base).normalize(),.64))
 assemble(out,4,chain(base,A,D,target),[first,second])
}
export const poses={
 'Rest':[[11,10,19,8,4],[2,23,30,13,1],[-5,25,37,18,-2],[-12,30,43,24,-5],[39,22,70,15,11],8,-4,-5],
 'Spread':[[17,-6,5,3,5],[4,-3,5,3,0],[-8,1,6,4,-4],[-23,4,7,4,-10],[58,13,65,8,4],2,-5,3],
 'Point':[[4,0,7,4,4],[1,58,91,47,0],[-2,65,98,53,-4],[-4,72,95,56,-7],[24,50,105,41,31],13,1,1],
 'Pinch':[[6,45,57,27,6],[1,24,34,16,1],[-5,30,36,21,-3],[-14,27,37,21,-6],[25,45,93,20,12],10,-3,3],
 'Fist':[[1,72,100,56,3],[0,77,99,57,0],[-1,78,101,57,0],[-4,75,97,56,-1],[23,58,104,38,36],12,4,3],
 'Reach':[[4,0,10,5,5],[0,26,35,13,0],[-4,36,50,23,-3],[-6,45,61,32,-6],[34,30,79,18,10],7,-2,2]
}
export function freePose(name='Rest',curls=[0,0,0,0,0],extension=[0,0,0,0,0],phase=0){
 const p=poses[name]||poses.Rest
 const out=[],palm=H(Z(p[7]),X(p[6]))
 const bases=mount(out,palm,p[5],T(0,0,0))
 const travel=i=>{
  const stroke=extension[i]+(name==='Reach'&&i===0?2.48:0)
  return [.61*stroke,.39*stroke]
 }
 let contact
 for(let i=0;i<4;i++){
  const [s,m,b,d,r]=p[i],curl=curls[i],t=phase-i*.45
  const mcp=clamp(m+curl*55+1.2*Math.sin(t),-12,86)
  const pip=clamp(b+curl*79+1.8*Math.sin(t-.44),0,106)
  const dip=clamp(d+curl*46+1.1*Math.sin(t-.86),-6,68)
  const end=finger(out,bases[i],i,[s*(1-.55*clamp(curl)),mcp,pip,dip,r],travel(i))
  if(!i)contact=end
 }
 if(name==='Pinch'&&!curls[4]&&!extension[4]&&!curls[0]&&!extension[0]){
  const a=pt(palm,...rays[4].base)
  const target=contact.clone().addScaledVector(axis(out[8],2),1.17)
  const extra=Math.max(0,a.distanceTo(target)-9.51)
  aimed(out,palm,target,v(-1,-.3,.72),24,extra)
 }else{
  const [s,f,r,m,d]=p[4],k=curls[4]
  oppose(out,palm,[s-17*k,f+11*k,r+12*k,clamp(m+27*k,0,58),clamp(d+38*k,0,74)],travel(4))
 }
 return out
}
export function blend(a,b,amount){
 return b.map((m,i)=>{
  const t=typeof amount==='function'?amount(i):amount
  if(t>=1)return m
  if(t<=0)return a[i]
  const f=a[i],q=new Quaternion().setFromRotationMatrix(f)
  return new Matrix().makeRotationFromQuaternion(q.slerp(new Quaternion().setFromRotationMatrix(m),t)).setPosition(pt(f).lerp(pt(m),t))
 })
}
export function packed(list,buffer){
 const r=buffer||new Float32Array(16*bones)
 if(buffer)r.fill(0)
 list.forEach((m,i)=>m.toArray(r,i*16))
 return r
}
