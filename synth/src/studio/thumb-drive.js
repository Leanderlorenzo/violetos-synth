import {Matrix4,Quaternion} from 'three'
import {T,H,X,Y,Z,v,pt,axis,axes} from './kinematics.js'
import {ease,strike} from './score.js'
import {displayPoint} from './grip-thumb.js'

const phase=(t,a,b)=>ease((t-a)/(b-a))
const normal=v(0,0,1)
// World coordinates of the top surface in buildPhone(), in centimetres.
export const glassZ=.83/2+.005
export const pod=i=>14+11*i
export const tab=j=>[58,59,60,0][j]
export const reachPerStage=.84,barrel=1.04
export function carriage(target,{mode,t}){
 const split=mode==='split',fraction=phase(t,.02,.56)
 return [target[0]-fraction*(split?1.294:1.76),target[1]-fraction*(split?-.074:.62),target[2]+fraction*(split?1.09:1.25)]
}
// Four coaxial sleeves, all of fixed length. The last one ends on the
// bearing. Motion stops before any two adjacent sleeves lose engagement.
// Carry the previous link's cross-section along its axis. Switching the
// up vector near a vertical stroke flips the ceramic and the cable guides.
export function railFrame(a,u,initial,memory,n){
 const prior=memory?.[n]||initial
 const swing=new Quaternion().setFromUnitVectors(axis(prior,1),u)
 const frame=new Matrix4().makeRotationFromQuaternion(swing).multiply(prior).setPosition(a)
 if(memory)memory[n]=frame
 return frame
}
function strut(bones,n,a,b,memory){
 const delta=b.clone().sub(a),len=delta.length()
 const u=delta.normalize()
 const frame=railFrame(a,u,axes(a,u,Math.abs(u.z)>.95?v(0,1,0):normal),memory,n)
 for(let i=0;i<4;i++)bones[n+i]=H(frame,T(0,i*(len-barrel)/3,0))
}
// Resolve the two telescopic links independently. Projecting one
// preferred elbow onto a bend plane can flip it through the glass when
// the line from socket to key passes through the plane's normal.
function knuckle(a,b,preferred){
 const reach=barrel+3*reachPerStage
 const elbow=preferred.clone().sub(a).clampLength(barrel,reach).add(a)
 const distance=elbow.distanceTo(b)
 if(distance>=barrel&&distance<=reach)return elbow
 const distal=distance<barrel?barrel:reach
 elbow.sub(b).setLength(distal).add(b)
 const proximal=elbow.distanceTo(a)
 if(proximal>=barrel&&proximal<=reach)return elbow
 // Both stops are engaged. Intersect the two bearing spheres and
 // choose the point on the circle closest to the free elbow.
 const r=proximal<barrel?barrel:reach
 const line=b.clone().sub(a),len=line.length()
 line.divideScalar(len)
 const x=(r*r-distal*distal+len*len)/(2*len)
 const radial=preferred.clone().sub(a)
 radial.addScaledVector(line,-radial.dot(line)).setLength(Math.sqrt(Math.max(0,r*r-x*x)))
 return a.clone().addScaledVector(line,x).add(radial)
}
// Interpolate about the centre of the actual part, not the joint origin.
export function transfer(from,to,t,centre,memory,key){
 if(t<=0)return from
 if(t>=1)return to
 const q=new Quaternion().setFromRotationMatrix(from)
 // Track the branch of each hinge through 180 degrees. Picking the
 // shortest path independently at each frame can abruptly reverse it.
 const delta=q.clone().invert().multiply(new Quaternion().setFromRotationMatrix(to))
 const ref=memory?.[key]
 if((ref?delta.dot(ref):delta.w)<0)delta.set(-delta.x,-delta.y,-delta.z,-delta.w)
 if(memory)memory[key]=delta
 const mag=Math.hypot(delta.x,delta.y,delta.z)
 if(mag>1e-8){
  const h=t*Math.atan2(mag,delta.w),s=Math.sin(h)/mag
  q.multiply(new Quaternion(s*delta.x,s*delta.y,s*delta.z,Math.cos(h)))
 }
 const p=pt(from,...centre).lerp(pt(to,...centre),t)
 return H(T(...p.toArray()),new Matrix4().makeRotationFromQuaternion(q),T(...centre.map(x=>-x)))
}
function fan(parts,head,ms,t,layout,memory){
 // Counter-rotating cam and linear carrier. Captive arms are fed past
 // the nose in order before their distal pivots can turn outwards.
 const feed=.16*phase(t,.193,.307)+.865*phase(t,.337,.58)-.025*phase(t,.582,.66)
 parts[12]=H(head,T(0,.19+.97*feed,0))
 parts[13]=H(head,T(0,.57+.25*feed,0),Y(21*phase(t,.018,.147)-138*phase(t,.215,.53)+25*phase(t,.56,.70)-6*phase(t,.69,.76)))
 for(let i=0;i<4;i++){
  const n=pod(i),f=i-1.5,sign=i%2?1:-1
  const unfold=phase(t,.40+(3-i)*.035,.908+(3-i)*.03)
  const s=.33*phase(t,.215,.36)+.67*phase(t,.321,.531)
  // Each clevis has its own socket. The four folded tips leave the
  // magazine at slightly different times to clear the neighbouring pins.
  const offset=-f*(.16+.343*s)
  const socket=H(head,T(offset,.39+.97*feed,sign*.112+[.13,0,.04,0][i]*s))
  const a=pt(socket)
  const stored=pt(head,offset+.13,.39+.97*feed,sign*.186)
  const {x,y,z}=strike(i,ms,layout)
  // Unpack into four fixed lanes, independent of the first and last
  // letters. A lane clears its neighbour before it seeks a key.
  const seek=phase(t,.82,.997)
  const xx=[45,144,238,326][i],yy=[646,592,646,592][i]
  const aim=v(...displayPoint([xx+(x-xx)*seek,yy+(y-yy)*seek],glassZ+.168+z))
  const b=stored.lerp(aim,unfold)
  b.x+=.12*Math.sin(Math.PI*unfold)
  // Separate the pad paths in depth through the tightest part of the fold.
  const bypass=phase(t,i>1?.397:.414,.601)*(1-phase(t,.693,.96))
  b.z+=bypass*[.89,-.476,1.259,1.54][i]
  b.x+=bypass*[-.03,-.121,.332,.82][i]
  b.y+=bypass*[-.289,.20,.756,.148][i]
  const fold=a.clone().addScaledVector(axis(head,1),barrel)
  const knuckleRest=v(-.48+i*.738+(aim.x-f*1.54)*.14,
    -3.65+i*.60+(aim.y+4.5)*.165,a.z+.55+.22*z)
  // The first picking arm folds down, away from the other three.
  if(!i)knuckleRest.set(a.x-.048,a.y-1.045+.145*(aim.y+4.5),a.z+.78+.25*z)
  // Keep the original three stacked arms and the lower return arm.
  // Limit the shoulder pitch on low keys so the upper links stay ordered.
  if(i===1){knuckleRest.x-=.04;knuckleRest.y=Math.min(knuckleRest.y,-3.31);knuckleRest.z-=.49}
  if(i===2){knuckleRest.y=Math.min(knuckleRest.y,-2.63);knuckleRest.z+=.13}
  if(i===3){knuckleRest.y=Math.max(knuckleRest.y,-1.78);knuckleRest.z+=.21}
  const elbow=knuckle(a,b,fold.lerp(knuckleRest,phase(t,.362+(3-i)*.032,.826+(3-i)*.031)))
  // Each outer bearing slides on a pin seated inside the collector.
  parts[n]=i===0||i===3?H(socket,Z(i===0?107:-107)):T(...a.toArray())
  strut(parts,n+1,a,elbow,memory)
  // Rotate the visible bearing cage with the angle between both links.
  const bend=a.clone().sub(elbow).angleTo(b.clone().sub(elbow))
  parts[n+5]=H(T(...elbow.toArray()),Z(bend*57.2958))
  strut(parts,n+6,elbow,b,memory)
  parts[n+10]=H(T(...b.toArray()),Y((1-unfold)*(-42+21*i)),X((1-unfold)*55))
 }
}
// Palette for the interchangeable distal phalanx. +Y points down the
// spindle. The ceramic shell is partitioned from the actual rest mesh.
const catchPin=H(Y(-22),T(.82,1.36,0)),pinInverse=catchPin.clone().invert()
export function drive(pose,id,tool,target,memory){
 const {t,mode,ms}=tool,split=mode==='split'
 const parts=[],base=pose[id],pivot=pt(base)
 const point=v(target[0],target[1],glassZ+.006+target[2])
 const end=point.clone().sub(pivot),length=end.length()
 const axisY=split?v(.88,.42,-.29).normalize():end.normalize()
 // Roll the head so the socket order always agrees with the key order.
 const q=split?new Quaternion().setFromRotationMatrix(axes(pivot,axisY,normal))
  .multiply(new Quaternion().setFromRotationMatrix(base).invert())
  :new Quaternion().setFromUnitVectors(axis(base,1),axisY)
 const rotate=new Quaternion().slerp(q,split?phase(t,.05,.55):phase(t,0,.31))
 const head=H(T(...pivot.toArray()),new Matrix4().makeRotationFromQuaternion(rotate),base.clone().setPosition(0,0,0))
 parts[2]=head
 if(!split){
  // The sleeve is rigid. A short unlatch, flick and damped stop on a
  // single transverse hinge precede extension of the graphite holder.
  const angle=tool.closing?110*phase(t,.22,.474):
   5*phase(t,.14,.24)+112*phase(t,.24,.424)-9*phase(t,.424,.505)+2*phase(t,.505,.59)
  for(let j=3;j<=6;j++)parts[j]=head
  parts[15]=H(head,catchPin,Z(-angle),pinInverse)
  parts[12]=H(head,T(0,.52+.365*phase(t,.475,.8),0))
  parts[13]=H(head,T(0,.56+(length-2.95)*phase(t,.51,.87),0))
  parts[14]=H(head,T(0,1.19+(length-1.19)*phase(t,.51,.935),0))
  return parts
 }
 for(let j=0;j<4;j++){
  const x=j&1?1:-1,z=j&2?1:-1
  const open=phase(t,.08+.032*j,.32+.025*j),slide=phase(t,.335+.012*j,.575+.015*j)
  const spread=(split?.53:.38)*open-.14*slide-.052*phase(t,.77,.94)
  // Lift free of the latch, then slide the four side panels back on rails.
  parts[3+j]=H(head,T(x*spread,.52-1.06*slide,z*spread),Z(-x*open*(17-12*slide)),X(z*open*(17-12*slide)),T(0,-.52,0))
  parts[7+j]=H(head,T(x*.324,.49+.39*open-.28*slide,z*.324))
  // A shoe in the panel's longitudinal slot rides on a radial plunger.
  const shoe=.239+.249*open-.068*slide
  parts[tab(j)]=H(head,T(x*shoe,.617+.135*open-.37*slide,z*shoe),Y(x*45+(z<0?x*90:0)),X(90))
 }
 parts[11]=H(head,T(0,(.147*phase(t,.23,.55)),0),Y(49*phase(t,.12,.48)-19*phase(t,.82,1)))
 if(split){
  fan(parts,head,ms,t,tool.layout,memory)
  // The four quarters of the original thumb become the backs of the four
  // individual fingers. Align each with its own slider before extending it.
  for(let j=0;j<4;j++){
   const x=j&1?1:-1,z=j&2?1:-1,i=[2,1,3,0][j],n=pod(i)
   const roll=-(Math.atan2(x,z)*180/Math.PI)
   const saddle=H(parts[n+4],Y(roll),T(-x*.148,-.442,-z*.148))
   parts[3+j]=transfer(parts[3+j],saddle,phase(t,.218+.015*j,.494+.016*j),[x*.19,.93,z*.19],memory,70+j)
  }
 }
 return parts
}
