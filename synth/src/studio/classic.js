import {Matrix4,Vector3} from 'three'

// All distances in centimetres, +Z towards the viewer. The wrist is fixed.
export const lengths=[3.04,2.08,1.96],palm=[-4.10,-7.53,.89]
export const park=[-3.43,-.97,.018]
export const original=skin=>skin==='steel'||skin==='porcelain'
const point=a=>new Vector3(...a)
const move=(x,y,z)=>new Matrix4().makeTranslation(x,y,z)
const clamp=t=>Math.min(1,Math.max(0,t))
const ease=t=>clamp(t)**2*(3-2*clamp(t))
const turn=(p,a,b=0,c=0)=>move(...p).multiply(new Matrix4().makeRotationY(a))
 .multiply(new Matrix4().makeRotationZ(b)).multiply(new Matrix4().makeRotationX(c)).multiply(move(...p.map(x=>-x)))
const front=point([0,0,1]),up=point([0,1,0])
function frame(a,b,pole=front){
 const y=b.clone().sub(a).normalize(),x=y.clone().cross(pole).normalize()
 return new Matrix4().makeBasis(x,y,x.clone().cross(y)).setPosition(a)
}
function elbow(o,b,l,m,guide){
 const v=b.clone().sub(o),d=v.length()
 v.normalize()
 const axial=(d*d+l*l-m*m)/(2*d)
 const side=guide.clone().addScaledVector(v,-v.dot(guide)).normalize()
 return o.clone().addScaledVector(v,axial).addScaledVector(side,Math.sqrt(Math.max(0,l*l-axial*axial)))
}
function surplus(t,r=.066){return t>r?t:t< -r?0:(t+r)**2/(4*r)}
// The opposition saddle rolls along the heel on short strokes. The pad
// pitches towards the glass independently of the direction of the first link.
export function thumbPose([x,y,h]=park){
 const target=point([x,y,1.005+h])
 const heel=ease((4.93-target.distanceTo(point(palm)))/4.35)
 const saddle=turn([-2.45,-8.51,-.53],.18*heel,.60*heel,-.09*heel)
 const socket=point(palm).applyMatrix4(saddle)
 const dir=target.clone().sub(socket),d=dir.length()
 dir.normalize()
 const sideways=point([-dir.y,dir.x,0]).normalize()
 const out=dir.clone().cross(sideways)
 const fold=ease((6.54-d)/4.53)
 const phi=.284+.88*fold+.087*ease((x+3.4)/6.8)
 const bend=sideways.multiplyScalar(Math.cos(phi)).addScaledVector(out,Math.sin(phi))
 const n=lengths[2]
 const pitch=.287+.36*ease((7.61-d)/1.91)+.86*fold
 const pad=dir.clone().multiplyScalar(Math.cos(pitch)).addScaledVector(bend,-Math.sin(pitch))
 const B=target.clone().addScaledVector(pad,-n)
 // Leave some bend at full extension. Each nested stage moves as a solid.
 const extra=surplus(socket.distanceTo(B)-lengths[0]-lengths[1]+.103)
 const travel=[extra*.60,extra*.40]
 const A=elbow(socket,B,lengths[0]+travel[0],lengths[1]+travel[1],bend)
 const pts=[socket,A,B,target]
 const shaft=dir.clone().cross(bend).normalize()
 const frames=[frame(socket,A,shaft),frame(A,B,shaft),frame(B,target,shaft)]
 return {frames,pts,travel,target,saddle}
}
export const indexRoot=[1.05,-1.82,-2.41],indexLengths=[4.06,2.27,1.63]
export function indexPose(reach=0,press=0,settle=0,clear=0,gap=0){
 const r=clamp(reach),s=Math.sin(Math.PI*r)
 clear*=1-ease(r/.44)
 // Clear the lip, lift, roll in. The final 0.34 mm depresses the key.
 const u=ease((r-.14)/.86),lift=ease(r/.86),swing=.44*s+.46*clear
 const knuckle=point(indexRoot)
 const angle=.035+.393*u+.33*s+clear*.32
 const lateral=-.29+.206*lift+.056*settle
 const normal=Math.sqrt(1-lateral*lateral)
 const pad=point([-Math.cos(angle)*normal,lateral,Math.sin(angle)*normal])
 const dip=point([4.42+1.08*u+swing+gap-.034*press+.045*settle,
  -.205+1.592*lift+.16*settle,.94-1.61*u+.24*s+.43*clear+.069*settle])
 const tip=dip.clone().addScaledVector(pad,indexLengths[2])
 const pip=elbow(knuckle,dip,indexLengths[0],indexLengths[1],point([3.41,1.51+1.27*lift,-.38]))
 return {pts:[knuckle,pip,dip,tip],frames:[frame(knuckle,pip),frame(pip,dip,up),frame(dip,tip)]}
}
export function classicPose(target=park,reach=0,press=0,lag=(i,l)=>l,fidget=[0,0,0,0,0]){
 const {frames,travel,target:tip,saddle}=thumbPose(target)
 const pose=[new Matrix4(),new Matrix4(),...frames]
 const load=ease((tip.x+3.5)/7.2)*.68+ease((tip.y+1.03)/8.6)*.32
 const close=(x,y)=>1-ease((Math.hypot(tip.x-x,tip.y-y)-1.05)/1.75)
 const relax=(fidget[0]-.19*lag(0,load))*(1-reach)
 const reading=fidget[5]||0
 const idx=indexPose(reach,press,relax,(Math.max(.38*reading,1.32*(fidget[13]||0),close(3.12,-.57))+(fidget[9]||0))*(1-reach),fidget[14]||0)
 pose[18]=idx.frames[0];pose[5]=idx.frames[1];pose[6]=idx.frames[2]
 pose[19]=saddle
 for(let i=0;i<2;i++){
  const y=i?-4.495:-2.329
  const near=Math.max((i?.34:.31)*reading,i?0:.41*(fidget[13]||0),close(3.14,y-.21))+(fidget[10+i]||0)
  const base=[i?4.19:4.39,y,-1.08]
  const pressure=lag(i+1,load+.34*press-.15*reach)
  const rest=fidget[1+i]
  const knuckle=[2.45,y-.36,-1.93]
  const m=turn(knuckle,-.014*pressure,.095*rest-.022*pressure-.033*reach)
  const p=m.clone().multiply(turn(base,.48*near+.059*Math.abs(rest)-.014*pressure,0,-.055*rest))
  pose[20+i]=m
  pose[7+i]=p
  pose[22+i]=p.clone().multiply(turn([base[0]+.025,y-.23,.8],.26*near+.043*Math.abs(rest),-.077*rest+.025*pressure))
 }
 const cradle=lag(3,load+.3*reach)
 pose[9]=turn([3.45,-8.33,-1.07],-.026*cradle+.07*fidget[3]+.24*(fidget[12]||0),.055*Math.abs(fidget[3])-.017*cradle+.13*(fidget[12]||0))
 for(let i=0;i<2;i++)for(let j=0;j<4;j++){
  pose[10+4*i+j]=frames[i].clone().multiply(move(0,travel[i]*(j+1)/4,0))
 }
 return pose
}

// Rigid wrist. Each score drives the four supporting fingers, thumb roll,
// app clearance, thumb offset in cm and the four independent pad releases.
export const rests=['thumb roll','edge rub','carry','drum','cradle','stretch','ease','index curl','little finger tuck','thumb trace','release tension','pass the weight']
export function readjust(t,variant){
 const wave=(a,b)=>Math.sin(Math.PI*clamp((t-a)/(b-a)))**2
 const w=wave(.04,.68),v=wave(.20,.88),u=wave(.29,.99),tail=wave(.65,.97)
 const rise=wave(.04,.53),rest=wave(.42,.96),drum=wave(.38,.64)+.57*wave(.65,.89)
 const rock=wave(.03,.42),hold=wave(.17,.82),settle=wave(.48,.93)
 switch(variant%rests.length){
  case 0:return [.47*u,-.74*v+.12*tail,.9*w,-.48*u,.43*v]
  case 1:return [.56*w,.37*v,-.48*u,.35*w,0,0,
    -.38*rise-.19*rest,-.78*v+.14*tail,.21*w+.09*rest,0,.04*v,0,0]
  case 2:return [-.88*w+.18*tail,.51*u,-.42*v,.31*w,-.94*v]
  case 3:return [.68*drum,.58*wave(.2,.53),-.41*rise,-.19*u,.34*w,0,
    0,0,0,.12*drum,.31*wave(.2,.54),.29*wave(.06,.4),0]
  case 4:return [.68*v,.74*w-.17*tail,-.47*u,.8*v,.29*w]
  case 5:return [-.52*u,.28*w,-.72*rest,.34*u,0,0,
    -.72*w-.11*u,-.23*w-.42*v,.44*w+.09*v,0,0,.085*tail,0]
  case 6:return [.19*v,-.31*u,.79*v,-.84*w,.72*u,0,0,0,0,0,0,0,.82*v]
  case 7:return [.94*w-.48*rest,.72*v,.22*rest,-.25*w,-.29*tail,0,
    0,0,0,.51*w+.086*tail,.095*rest,0,0]
  // Briefly carry the weight on the middle fingers while the pinky rolls.
  case 8:return [-.26*w,.64*w,.51*v-.12*tail,-.85*hold,.47*u,0,
    0,0,0,0,0,.06*settle,.73*hold+.26*tail]
  // Lift, rub the rail twice with a smaller return stroke, settle.
  case 9:return [-.24*v,.56*w,-.38*u,.34*hold,0,0,
    -.26*hold-.14*rock,-.48*rock+.45*hold-.33*settle,.24*hold+.1*settle,0,0,.08*rock,0]
  case 10:return [.41*rock,.52*w,-.74*v,.21*u,-.39*hold,0,
    -.05*v,.09*rise,.04*w,.12*rock,.10*w,.24*v,.12*u]
  case 11:return [-.83*hold+.29*tail,-.76*w+.39*u,.61*v,-.42*hold,.6*w,0,
    -.13*rise,.19*hold,.13*rise,.16*settle,.37*rock,.27*wave(.24,.71),.24*u]
 }
}
export function restingPad(thumb,park,shift=[],reading=0){
 const f=shift[4]||0
 // During a reach the resting offset yields as the thumb leaves the rail.
 const k=1-ease(Math.hypot(thumb[0]-park[0],thumb[1]-park[1],thumb[2]-park[2])/1.05)
 return [thumb[0]+((shift[6]||0)-.125*f-.12*reading)*k,
  thumb[1]+(.274*f+(shift[7]||0))*k,
  thumb[2]+(.092*Math.abs(f)+(shift[8]||0))*k]
}
