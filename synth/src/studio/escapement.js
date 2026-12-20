import {H,T,X,Y,Z} from './kinematics.js'
import {transfer,pod} from './thumb-drive.js'
import {ease} from './score.js'

// A second palette keeps the panels independent of the four 11-bone
// mechanisms on GPUs with only 256 vertex uniform vectors.
export function escapement(pose,id,parts,t,split=false,memory){
 const at=(a,b)=>ease((t-a)/(b-a))
 const rack=[],head=parts[2]
 if(!split){
  for(let j=2;j<=5;j++)rack[j]=parts[15]
  for(let j=6;j<=11;j++)rack[j]=pose[id-(j<9?2:1)]
  return rack
 }
 for(let i=0;i<2;i++){
  const parent=pose[id-2+i],n=6+3*i
  rack[n]=parent
  for(let j=0;j<2;j++){
   const s=j?1:-1,delay=i*.046+j*.019
   const unlock=at(.01+delay,.145+delay)
   const vent=at(.099+delay,.294+delay)
   const settle=at(.4+i*.059,.73+i*.046)
   const rise=.076*unlock+.181*vent-.151*settle
   rack[n+1+j]=H(parent,T(s*rise,.45-.222*vent+.159*settle,.039*vent),
    Z(-s*(4.1*vent-3.2*settle)),Y(s*(10*vent-6.5*settle)),T(0,-.45,0))
  }
 }
 for(let j=0;j<4;j++){
  const x=j&1?1:-1,z=j&2?1:-1
  const peel=at(.184+j*.031,.39+j*.027),nest=at(.406+j*.017,.652+j*.012)
  // The nose breaks at the transverse join. Its four petals tip out on
  // short hinges, then ride back over the longer shell plates.
  const angle=peel*29-nest*26
  rack[2+j]=H(parts[3+j],T(x*.19*nest,1.36-.835*nest,z*.19*nest),
    Z(-x*angle),X(z*angle),T(0,-1.36,0))
  if(split){
   const n=pod([2,1,3,0][j])
   const cap=H(parts[n+9],Y(-Math.atan2(x,z)*180/Math.PI),T(-x*.148,-1.099,-z*.148))
   rack[2+j]=transfer(rack[2+j],cap,at(.32+.02*j,.566+.016*j),[x*.18,1.69,z*.18],memory,74+j)
  }
  rack[12+j]=H(parts[3+j],T(x*.26,1.344,z*.26),Y(j*90+45),Z(peel*59-nest*28))
 }
 for(let i=0;i<6;i++){
  const rot=60*i-52*at(.265,.486)+19*at(.58,.78)
  const clear=at(.344+i*.013,.51+i*.012)
  rack[16+i]=H(head,Y(rot),T(.232+clear*.156,1.31+.13*clear,0),Z(46*clear))
 }
 // Two mirrored escapements on each phalanx. The carrier raises the
 // sliding shutters before the toggle links rotate into their detents.
 for(let i=0;i<2;i++){
  const z=i?.632:.778,len=i?1.67:2.54
  for(let j=0;j<2;j++){
   const s=j?1:-1,delay=.052*i+.026*j
   const unlock=at(.018+delay,.164+delay)
   const travel=at(.109+delay,.393+delay)
   const land=at(.48+delay,.68+delay)
   const n=22+4*i+2*j
   const axis=H(rack[i?9:6],T(s*(.09+.067*travel),len-.41-.43*travel+.105*land,z-.04+.106*unlock-.058*land))
   rack[n]=H(axis,Y(s*(26*travel-16*land)))
   rack[n+1]=H(axis,T(0,.24,0),Z(s*(59*travel-53*land)),X(12*unlock-10*land))
  }
 }
 // Four split-collet sectors. The guide pin breaks the seal before each
 // shoe swings clear. The rear of each shoe is hinged to its own runner.
 // Return the whole carriage by playing the same linkage in reverse.
 if(split)for(let j=0;j<4;j++){
  const k=30+j*3,side=j%2?1:-1,d=[.034,0,.052,.017][j]
  const trip=at(.025+d,.129+d),lift=at(.104+d,.284+d)
  const retract=at(.277+d,.515+d),close=at(.48+d,.681+d)
  const lock=at(.651+d,.763+d)
  const shuttle=H(head,Y(45+90*j+side*(8*trip-7*retract)),
   T(0,.57+.079*trip-.36*retract+.045*lock,.464+.139*lift-.073*close))
  rack[k]=shuttle
  rack[k+1]=H(shuttle,X(37*lift-39*close+2*lock))
  rack[k+2]=H(shuttle,T(0,.139*trip-.188*retract+.059*lock,.016),X(9*lift-9*close))
 }
 return rack
}
