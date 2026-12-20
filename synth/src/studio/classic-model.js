import {lengths,palm,indexRoot,indexLengths} from './classic.js'
import * as T from 'three'
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js'
import { buildPhone } from './model.js'

/* Dimensions in cm, origin at the centre of the phone. The wrist pivot is shared by the two rigid assemblies. */
export function classicModel(finish){
 const ceramic=finish==='porcelain'
 const layers=ceramic?[3,6,7,12,15]:[8,12,15]
 const parts=[], V=(...p)=>new T.Vector3(...p), y=V(0,1,0)
 const pad=5,steel=6,chrome=7,black=8,voids=9,ivory=10,woven=11,brushed=12
 let carriage=-1,support=0
 let fixed=0,ink=1,bone=0,style=0
 function piece(geometry,origin,material,q){
  if(!layers.includes(style||15))return
  // The stationary palm, universal wrist, three thumb frames, switch
  // linkage and four moving sleeve stages all have separate transforms.
  const node=carriage>=0?carriage:fixed>=40?fixed/20:fixed===20?1:bone?4+bone:support
  const m=new T.Matrix4().compose(V(...origin),q||new T.Quaternion(),V(1,1,1))
  parts.push([geometry,m,65536+node*128+material])
 }
 const direction=(a,b)=>V(...b).sub(V(...a)).normalize()
 const along=(a,v,t)=>V(...a).addScaledVector(V(...v).normalize(),t).toArray()
 const mix=(a,b,t)=>V(...a).lerp(V(...b),t).toArray()
 const plus=(a,b)=>V(...a).add(V(...b)).toArray()
 const front=[0,0,1],up=[0,1,0]
 function plate(a,b,w,d,r,k,scale=1,z=front){
  const Y=direction(a,b),X=Y.clone().cross(V(...z)).normalize(),Z=X.clone().cross(Y)
  const q=new T.Quaternion().setFromRotationMatrix(new T.Matrix4().makeBasis(X,Y,Z))
  const g=new RoundedBoxGeometry(w,V(...a).distanceTo(V(...b))*scale,d,r>.15?3:1,r)
  piece(g,mix(a,b,.5),k,q)
 }
 function tube(c,ax,r,h,k,n=24,end=r){
  piece(new T.CylinderGeometry(r,end,h,n),c,k,new T.Quaternion().setFromUnitVectors(y,V(...ax).normalize()))
 }
 function rod(a,b,r,k,n=12){tube(mix(a,b,.5),direction(a,b).toArray(),r,V(...a).distanceTo(V(...b)),k,n)}
 function loom(ps,r,k){piece(new T.TubeGeometry(new T.CatmullRomCurve3(ps.map(p=>V(...p))),24,r,9,false),[0,0,0],k)}
 function shell(a,b,width,depth,profile,k,z=front,pow=.65){
  const Y=direction(a,b),X=Y.clone().cross(V(...z)).normalize(),Z=X.clone().cross(Y)
  const vs=[],fs=[],n=56,sup=t=>Math.sign(t)*Math.abs(t)**pow
  profile.forEach(([t,w,h,dx=0,dz=0],j)=>{
   for(let i=0;i<n;i++){
    const θ=i*Math.PI*2/n
    const p=V(...mix(a,b,t)).addScaledVector(X,width*.5*w*sup(Math.cos(θ))+dx).addScaledVector(Z,depth*.5*h*sup(Math.sin(θ))+dz)
    vs.push(...p.toArray())
    if(j){let u=j*n+i,v=j*n+(i+1)%n;fs.push(u-n,u,v,v,v-n,u-n)}
   }
  })
  const g=new T.BufferGeometry()
  g.setAttribute('position',new T.Float32BufferAttribute(vs,3))
  g.setIndex(fs);g.computeVertexNormals()
  piece(g,[0,0,0],k)
 }
 function rim(c,axis,r,w,k,steps=32){
  const q=new T.Quaternion().setFromUnitVectors(V(0,0,1),V(...axis).normalize())
  piece(new T.TorusGeometry(r,w,6,steps),c,k,q)
 }
 function bolt(c,ax=front,r=.105){
  const prev=ink;if(r>.13)ink=32
  for(const [s,dist,h,m,n] of [[1.12,0,.02,voids,16],[.84,.017,.024,chrome,16],[.7,.032,.01,brushed,16],[.44,.041,.01,voids,6]])
   tube(along(c,ax,dist),ax,r*s,h,m,n)
  ink=prev
 }
 function bearing(c,r,ax=front){
  const prev=ink;ink=3
  tube(c,ax,r,1.62*r,black,32)
  for(const side of [1,-1]){
   let v=ax.map(t=>side*t)
   for(const [s,t,h,m] of [[.99,.79,.17,steel],[.95,.89,.055,chrome],[.87,.94,.09,brushed],[.65,.995,.03,voids],[.54,1.02,.05,chrome],[.44,1.045,.02,black]]){
    tube(along(c,v,r*t),v,r*s,r*h,m,28)
   }
   if(side===1){
    rim(along(c,v,.945*r),v,.883*r,.064*r,chrome)
    rim(along(c,v,1.003*r),v,.623*r,.026*r,chrome,24)
    rim(along(c,v,1.057*r),v,.392*r,.048*r,steel,24)
   }
   bolt(along(c,v,1.06*r),v,r*.3)
   if(side>0&&r>.52){
    let X=V(...ax).cross(V(1,0,0)).normalize(),Y=X.clone().cross(V(...ax))
    for(let i=0;i<6;i++){
     let p=V(...c).addScaledVector(X,.756*r*Math.cos(i*1.047)).addScaledVector(Y,.756*r*Math.sin(i*1.047))
     tube(along(p.toArray(),ax,r*.993),ax,.052*r,.022,voids,8)
    }
   }
  }
  ink=prev
 }
 function link(a,b,r){
  const q=direction(a,b).cross(V(...front)).normalize().toArray()
  const off=(t,m,n)=>along(along(mix(a,b,t),q,m*r),front,n*r)
  plate(off(0,0,0),off(1,0,0),r*1.62,r*1.38,.16,black)
  for(let side of [-1,1]){
   const rail=(t,d,h)=>off(t,side*d,h)
   plate(rail(.03,.66,.53),rail(.97,.66,.53),.42*r,.62*r,.06,chrome)
   rod(rail(.1,.89,.04),rail(.9,.89,.04),r*.085,steel)
   plate(rail(.1,.77,-.57),rail(.9,.77,-.57),.32*r,.35*r,.045,steel)
  }
  plate(off(.06,0,.83),off(.94,0,.83),1.33*r,.18*r,.045,steel)
  const keep=ink
  ink=24
  plate(off(.24,0,.93),off(.76,0,.93),.39*r,.04*r,.011,black)
  rod(off(.28,0,.954),off(.68,0,.954),.054*r,chrome)
  ink=keep
  for(let t of [.19,.81])bolt(off(t,0,.93),front,.086)
  for(let side of [-1,1]){
   rod(off(.14,side*.553,.913),off(.86,side*.553,.913),r*.048,chrome)
   plate(off(.31,side*.346,.924),off(.69,side*.346,.924),.073*r,.031,.012,voids)
  }
 }
 /* A tapered elastomer sleeve, narrow seam, and split yoke at the base. */
 function finger(a,b,w,h,s=1){
  const prev=ink;ink=4
  style=8
  const prof=[[0,.02,.02],[.005,.79,.71],[.035,.91,.87],[.125,.98,.96],[.36,1,1],[.57,.97,.99],[.73,.89,.92],[.85,.77,.78],[.94,.56,.58],[.989,.28,.29],[1,.01,.01]]
  shell(a,b,w,h,prof,pad,front,.81)
  const axis=direction(a,b).toArray()
  tube(along(a,axis,.09),axis,w*.468,.13,black,28)
  rim(along(a,axis,.063),axis,w*.47,.04,brushed)
  rim(along(a,axis,.141),axis,w*.473,.022,chrome)
  const ortho=V(...axis).cross(V(...front)).normalize().toArray()
  const pt=(t,u,v)=>along(along(mix(a,b,t),ortho,u*w),front,v*h)
  for(let sign of [-1,1]){
   loom([pt(.148,sign*.355,.363),pt(.37,sign*.382,.369),pt(.586,sign*.373,.35),pt(.8,sign*.30,.308),pt(.945,sign*.16,.232)],.018,voids)
   rod(pt(.129,sign*.225,.433),pt(.335,sign*.225,.463),.039,brushed)
  }
  for(let q=0;q<4;q++){
   let t=.396+q*.058
   loom([pt(t,-.224,.461),pt(t-.022,0,.497),pt(t,.224,.461)],.014,black)
  }
  const z=h*.461
  const p=(t,d)=>plus(mix(a,b,t),[0,0,d])
  plate(p(.06,z*.89),p(.30,z*.98),w*.58,.118,.057,black)
  ink=32
  bolt(p(.158,z*.94+.061),front,.083*s)
  ink=4
  loom([p(.35,z*1.074),p(.45,z*1.078),p(.61,z*1.05),p(.73,z*.994)],.014*s,black)
  style=0;ink=prev
 }

 const obsidian=13,satin=14,enamel=15,soft=16
 function ball(c,rx,ry,rz,k){
  piece(new T.SphereGeometry(1,32,20).scale(rx,ry,rz),c,k)
 }
 const cushion=[[0,.02,.02],[.018,.54,.52],[.07,.82,.8],[.2,.975,.952],[.38,1,1],[.64,.97,.972],[.83,.875,.855],[.94,.67,.62],[.985,.37,.31],[1,.001,.001]]
 function cap(c,r,axis,m,deep=1){
  const unit=V(...axis).normalize().toArray()
  const end=along(c,unit,r*deep)
  shell(c,end,2*r,2*r,[[0,.97,.97],[.04,1,1],[.79,.995,.995],[.86,.983,.983],[.938,.936,.936],[.98,.83,.83],[1,.08,.08],[1,.001,.001]],m,Math.abs(unit[1])>.7?front:up,1)
 }
 function glove(a,b,w,h){
  const N=direction(a,b),X=N.clone().cross(V(...front)).normalize(),Z=X.clone().cross(N)
  const pt=(t,x,z)=>V(...mix(a,b,t)).addScaledVector(X,x*w).addScaledVector(Z,z*h).toArray()
  const ax=Z.toArray()
  style=3
  shell(a,b,w*1.03,h,[[0,.21,.14],[.014,.847,.81],[.074,.979,.95],[.27,1,1],[.55,.99,.97],[.73,.92,.91],[.88,.745,.734],[.967,.454,.414],[1,.02,.02]],soft,front,.73)
  for(const s of [-1,1]){
   loom([pt(.09,.347*s,.383),pt(.33,.387*s,.353),pt(.54,.38*s,.323),pt(.747,.327*s,.328),pt(.9,.192*s,.30)],.024,voids)
  }
  /* Glazed porcelain, high crown, floating over a black gasket. */
  style=6
  const shape=[[0,.14,.074],[.017,.752,.743],[.054,.9,.892],[.16,.969,.99],[.39,1,1],[.636,.94,.877],[.795,.809,.721],[.916,.604,.557],[.974,.373,.35],[1,.008,.01]]
  shell(pt(-.062,0,.176),pt(.879,0,.234),w*1.07,h*.966,shape,black,front,.754)
  shell(pt(-.05,0,.254),pt(.877,0,.272),w*1.05,h*.984,shape,enamel,front,.762)
  style=0
 }
 function outerJoint(p,r){
  const axis=[.15,0,.989]
  style=3
  tube(p,axis,.865*r,.44,black,40)
  rim(along(p,axis,.195),axis,.787*r,.062*r,chrome)
  style=6
  cap(along(p,axis,.205),r*.729,axis,enamel,.45)
  tube(along(p,axis,.218+.32*r),axis,r*.284,.026,satin,32)
  tube(along(p,axis,.233+.32*r),axis,r*.182,.021,voids,28)
  style=0
 }
 function thumbJoint(r){
  style=3
  tube(root,front,r*.95,r*1.738,black,40)
  tube([0,0,r*.81],front,r*.906,.152,voids,40)
  rim([0,0,r*.948],front,r*.842,.044,chrome,44)
  style=6
  cap([0,0,r*.94],r*.789,front,34,.437)
  tube([0,0,r*1.288],front,r*.348,.029,satin,36)
  rim([0,0,r*1.31],front,r*.309,.026,chrome)
  tube([0,0,r*1.32],front,.211*r,.031,voids,20)
  style=0
 }
 function thumbCarriage(l,r){
  const z=(t,x=0,h=0)=>[x*r,l*t,h*r]
  const mould=[[0,.056,.075],[.004,.667,.598],[.022,.84,.78],[.045,.923,.88],[.093,1,.974],[.179,1,1],[.37,.955,.972],[.67,.895,.896],[.83,.909,.883],[.92,.851,.842],[.972,.751,.731],[.993,.624,.59],[1,.03,.01]]
  style=7
  plate(z(.048),z(.97),1.458*r,1.36*r,.32,black)
  for(let s of [-1,1])rod(z(.05,s*.825,-.056),z(.934,s*.741,-.119),.094,brushed)
  style=6
  shell(z(.031,0,.079),z(.916,0,.175),2.286*r,1.881*r,mould,black,front,.78)
  shell(z(.063,0,.341),z(.941,0,.411),2.389*r,1.778*r,mould,enamel,front,.762)
  style=0
 }
 const root=[0,0,0]
 const phone=buildPhone()
 phone.group.updateMatrixWorld(true)
 phone.group.traverse(o=>{
  if(o.isMesh)parts.push([o.geometry,o.matrixWorld,o===phone.parts.power?24595:o===phone.parts.scr?1:o===phone.parts.hole?2:o===phone.parts.eye?3:o===phone.parts.glass?4:0])
 })
 /* Dorsal chassis and MCP pivots, visible as the screen turns. */
 shell([-.42,-10.39,-1.94],[.38,-3.24,-1.88],6.62,2.83,[[0,.46,.02],[.012,.53,.67],[.07,.63,.94],[.37,.95,.98],[.59,1,1],[.88,.965,.97],[.955,.875,.91],[1,.07,.02]],black,front,.49)
 for(let j=1;j<3;j++){
  support=0;ink=5+j
  const y0=[.75,-2.329,-4.495][j],x=[4.49,4.39,4.19][j],r=[.627,.626,.579][j]
  const a=[1.38,-4.73-j*1.42,-2.06],b=[2.45,y0-.36,-1.93],c=[x,y0,-1.08],d=[x+.025,y0-.23,.8]
  style=12
  link(a,b,r);bearing(b,r)
  style=12
  support=19+j
  plate(b,c,1.6*r,1.41*r,.16,steel)
  bearing(c,r*.96,up)
  support=6+j
  style=12
  plate(c,d,r*1.66,1.65*r,.18,steel,1,[1,0,0])
  for(let s of [-1,1]){
   const u=[x+.48,y0+s*.389,-.98],v=[x+.505,y0-.23+s*.389,.73]
   rod(u,v,.075,chrome)
  }
  plate([x+.504,y0,-.9],[x+.523,y0-.23,.59],.58,.14,.066,black,1,[1,0,0])
  bearing(d,r*.88,up)
  support=21+j
  let a2=[x-.02,y0-.21,.998], b2=[[2.975,2.81,2.984][j],y0+[-1.022,-.55,.048][j],[1.01,.972,.977][j]]
  finger(a2,b2,r*2,1.15-j*.025,.9)
  const gripTip=[b2,plus(b2,[.09,-.132,-.068]),plus(b2,[-.065,.216,-.08])][j]
  glove(a2,gripTip,r*2.036,1.15-j*.025)
  style=8
  const mount=[x+.095,y0-.218,1.235]
  const face=[.16,0,.987]
  tube(mount,face,.408-j*.008,.131,steel)
  tube(along(mount,face,.068),face,.302,.032,black)
  tube(along(mount,face,.094),face,.239,.056,chrome)
  bolt(along(mount,face,.13),face,.148)
  rim(along(mount,face,.052),face,.371,.041,chrome)
  rim(along(mount,face,.12),face,.217,.028,steel,24)
  outerJoint([x+.101,y0-.218,1.157],r)
  style=12
  for(let s of [-1,1]){
   let c=[x+.365,y0-.235+s*.371,1.032]
   bolt(c,face,.072)
   rod([x+.402,y0-.12+s*.42,.47],c,.053,steel)
  }
  for(let s of [-1,1]){
   const base=[x+.496,y0+s*.29,-.59]
   bolt(base,[1,0,0],.094)
  }
  bone=0
 }
 support=9
 /* The fifth finger bears the chin instead of hovering under it. */
 ink=8
 let p0=[1.76,-7.11,-1.85],p1=[3.45,-8.33,-1.07],p2=[3.19,-8.69,.34],p3=[1.27,-8.65,.49]
 style=12
 link(p0,p1,.51);bearing(p1,.52)
 plate(p1,p2,.85,.84,.16,steel,1,[1,0,0]);bearing(p2,.476,up)
 finger([3.13,-8.72,.511],p3,1.02,.954,.84)
 glove([3.13,-8.72,.511],p3,1.02,.954)
 outerJoint([3.245,-8.697,.789],.47)
 style=8
 tube([3.245,-8.697,.876],front,.331,.135,brushed)
 bolt([3.245,-8.697,.967],front,.185)
 style=0
 support=0
 /* The base of the thumb is fixed to the thenar bridge. */
 ink=9
 mountThumb(black,steel)

 for(let i=0;i<2;i++){
  fixed=40+i*20;ink=10+i
  const r=i?.615:.735,l=lengths[i]
  style=8
  // Thumb. A rounded metacarpal, split titanium yoke and narrower
  // proximal casing. A flexible dark web covers the gap at opposition.
  const spine=(t,x=0,h=0)=>[x*r,l*t,h*r]
  const contour=[[0,.1,.13],[.024,.78,.77],[.09,.98,.97],[.21,1,1],[.52,.94,.97],[.79,.86,.83],[.93,.83,.83],[1,.28,.26]]
  shell(spine(.008),spine(.996),r*1.94,r*1.67,contour,black,front,.77)
  shell(spine(.052,0,.33),spine(.955,0,.37),r*1.95,r*.98,contour,brushed,front,.78)
  for(const side of [-1,1]){
   const rim=(t,scale=1)=>spine(t,side*.84*scale,.43)
   loom([rim(.106,.88),rim(.25),rim(.62,.948),rim(.893,.83)],.068,chrome)
   rod(spine(.214,.55*side,.736),spine(.717,.47*side,.736),.036,chrome)
   rod(spine(.235,.36*side,.794),spine(.704,.30*side,.75),.026,black)
  }
  plate(spine(.245,0,.826),spine(.699,0,.786),.183,.048,.024,voids)
  rod(spine(.305,0,.855),spine(.579,0,.827),.028,chrome)
  if(!i)ball(spine(.02,0,-.28),.80,.864,.743,black)

  style=8
  bearing(root,r*(i?.971:1.017))
  for(let side of [-1,1]){
   const u=side*r
   loom([[u*.67,.35,-.38],[u*1.08,.88,-.321],[u*1.13,l-.92,-.21],[u*.80,l-.43,-.12]],.049,voids)
   rod([u*.62,.42,-.15],[u*.63,l-.47,-.05],.091,brushed)
  }
  thumbCarriage(l,r)
  thumbJoint(r*1.062)

  // Nested barrels disappear inside the original rails in the rest pose.
  // Rings move on rigid cylinders so screw heads keep their actual size.
  style=12
  for(let k=0;k<4;k++){
   carriage=10+4*i+k
   const radius=r*(.695-.086*k)
   const end=l-.077-.035*k
   const start=.319+.014*k
   tube([0,(start+end)/2,0],up,radius,end-start,k%2?brushed:steel,28)
   tube([0,end-.115,0],up,radius+.029,.132,black,28)
   rim([0,end-.205,0],up,radius+.007,.022,chrome,28)
   rim([0,end-.055,0],up,radius+.006,.023,chrome,28)
   for(let side of [-1,1])rod([side*radius*.42,start,-radius*.91],[side*radius*.42,end-.24,-radius*.91],.016,voids,8)
  }
  carriage=-1
 }
 fixed=80;ink=12;style=8
 bearing(root,.548)
 finger([0,.13,0],[0,2.438,0],1.365,1.252,1.05)
 thumbJoint(.555)
 glove([0,.13,0],[0,2.409,0],1.326,1.268)
 fixed=0;ink=13
 style=12
 /* Machined palm plate with recessed fasteners. */
 plate([-.39,-7.58,-1.355],[-.91,-10.15,-1.345],4.38,1.58,.535,black,1.29)
 ink=14
 plate([-.55,-8.03,-.44],[-.85,-10.05,-.445],3.66,.215,.104,black,1.04)
 for(let j=0;j<3;j++){
   let c=[-.69-.02*j,-8.899-j*.166,-.315]
   plate(plus(c,[-.61,.084,0]),plus(c,[.61,-.084,0]),.081,.037,.016,voids)
 }
 for(let x of [-1.95,.59])for(let y0 of [-8.61,-9.684])bolt([x+.15*(y0+9),y0,-.327],front,.132)
 plate([-.71,-9.85,-.564],[-.81,-10.56,-.565],1.58,.51,.115,steel)
 for(let sign of [-1,1]){
  rod([-.62+sign*.91,-8.504,-.319],[-.79+sign*.91,-9.71,-.319],.039,brushed)
  for(let i=0;i<6;i++){
   const x0=-.74+sign*(1.03+i*.058)
   rod([x0,-9.036,-.302],[x0-.044,-9.34,-.302],.016,voids,6)
  }
 }
 const center=[-1.025,-10.855,-1.801]
 bearing(center,1.07)
 for(let s of [-1,1]){
  let x=center[0]+s*1.098
  rod([x,-9.8,-1.4],[x,-10.885,-1.4],.182,chrome)
 }
 /* Below the universal joint the arm points to a stationary anchor. */
 fixed=20;ink=15
 const u=[-.517,-.853,-.068],v=V(...u).normalize(),tangent=V(-v.y,v.x,0).normalize(),normal=tangent.clone().cross(v).negate().normalize()
 const vec=normal.toArray(),t=tangent.toArray(),A=(distance,b=0,d=0)=>V(...center).addScaledVector(v,distance).addScaledVector(tangent,b).addScaledVector(normal,d).toArray()
 const panel=(a,b,w,d,r,m)=>plate(A(...a),A(...b),w,d,r,m,1,vec)
 for(let s of [-1,1]){
  ink=s<0?16:17
  const x=s*.834
  for(let h of [-.58,.58])panel([.27,x,h],[2.77,x,h],.312,.36,.075,steel)
  panel([.72,x,.816],[2.2,x,.816],.231,.13,.051,chrome)
  bolt(A(1.14,x,.9),vec,.083);bolt(A(2.01,x,.9),vec,.087)
  loom([A(.18,s*.94,-.53),A(1.02,s*1.386,-.36),A(2.3,s*1.54,-.02),A(3.67,s*1.21,.12),A(5,s*1.04,.27)],.073,voids)
 }
 ink=18
 rod(A(.65),A(3.68),.44,chrome,26)
 for(let j=0;j<9;j++)tube(A(1.12+j*.107),u,.492,.064,black,24)
 for(let x of [-.45,.45])rod(A(.79,x,.525),A(2.451,x,.53),.104,brushed)
 for(let x of [-.45,.45])rod(A(2.25,x,.535),A(3.11,x,.52),.155,chrome)
 ink=19
 panel([2.21],[3.91],2.45,1.742,.24,black)
 for(let x of [-.65,.65]){
  panel([2.48,x,.89],[4.7,x,.89],1.04,.204,.072,steel)
  bolt(A(2.797,x,1.012),vec,.133)
  rim(A(2.797,x,1.003),vec,.183,.027,chrome,24)
  for(let i=0;i<4;i++)rod(A(3.02+i*.105,x-.266,1.002),A(3.02+i*.105,x+.266,1.002),.02,black)
 }
 rod(A(2.56,-1.21),A(2.56,1.21),.421,chrome,28)
 for(let s of [-1,1])bolt(A(2.56,1.212*s),t.map(k=>k*s),.245)
 loom([A(.07,-.79,-.78),A(1.01,-1.37,.19),A(1.91,-1.81,.63),A(3.42,-1.53,.42),A(4.44,-1.114,.35)],.112,woven)
 loom([A(.96,1.1,.1),A(1.82,1.72,.15),A(3.01,1.652,.3),A(4.81,1.34,.77)],.09,black)
 /* Two offset porcelain shells and the dark service seam between them. */
 const cross=[[0,.03,.01],[.005,.831,.735],[.016,.865,.811],[.115,.904,.87],[.55,.966,.947],[1,1,1]]
 ink=20
 shell(A(3.36),A(14),4.16,2.63,cross,black,vec,.45)
 for(let [l,r,wa,wb] of [[3.46,5.6,.822,.899],[5.64,14,.901,1.125]]){
  ink=l<5?21:22
  shell(A(l),A(r),4.676,3.26,[[0,wa*.96,wa*.972],[.006,wa*.997,wa*.997],[.014,wa,wa],[.986,wb,wb],[.996,wb*.997,wb*.997],[1,wb*.981,wb*.976]],ivory,vec,.57)
 }
 ink=23
 panel([3.33,0,.676],[3.558,0,.717],3.02,1.18,.098,steel)
 for(let s of [-1,1]){
  const x=1.17*s
  bolt(A(4.056,x,1.332),vec,.125);bolt(A(6.21,x*1.21,1.442),vec,.125)
  for(let j=0;j<4;j++){
   const x=1.50*s
   const k=4.27+j*.146
   rod(A(k,x-.12,1.18),A(k,x+.12,1.16),.037,voids,9)
  }
  panel([3.087,s*1.471,.54],[3.75,s*1.58,.55],.424,1.108,.085,ivory)
  loom([A(4,x*1.425,.9),A(5.5,x*1.578,.899),A(7.88,x*1.713,1),A(11,x*1.93,1.08)],.025,voids)
 }
 /* Convex metacarpal shields. A separate dark gasket catches the key. */
 fixed=0;ink=14;style=7
 const pA=[-.575,-8.095,-.238],pB=[-.89,-10.295,-.269]
 const form=[[0,.01,.01],[.026,.854,.673],[.12,.988,.922],[.28,1,1],[.67,.947,.951],[.848,.878,.856],[.97,.776,.631],[1,.025,.024]]
 shell(pA,pB,4.221,.936,form,black,front,.63)
 style=6
 shell(plus(pA,[0,0,.052]),plus(pB,[0,0,.082]),4.252,1.316,form,enamel,front,.785)
 style=3;ink=15
 cap(plus(center,[0,0,1.106]),.922,front,black,.282)
 rim(plus(center,[0,0,1.281]),front,.806,.046,brushed,48)
 bolt(plus(center,[0,0,1.386]),front,.277)
 fixed=20;ink=19
 style=6
 shell(A(1.348),A(5.86),4.857,3.92,[[0,.367,.295],[.012,.504,.517],[.043,.556,.618],[.21,.699,.732],[.425,.829,.816],[.728,.942,.934],[.96,.977,.985],[1,.914,.945]],enamel,vec,.734)
 style=0
 /* The axial socket is part of the palm, never parented to a moving digit. */
 function mountThumb(m,k){
  const heel=[-1.16,-9.15,-1.58],side=[-4.16,-7.57,-1.02]
  shell(heel,plus(side,[-.50,.22,0]),3.45,2.12,[[0,.24,.29],[.13,.8,.83],[.38,.96,1],[.64,.83,.87],[.88,.54,.68],[1,.01,.01]],m,front,.88)
  ball(side,.87,1.018,.97,m)
  support=19
  shell(side,palm,1.63,1.69,cushion,m,up,.85)
  tube(plus(palm,[0,0,-.47]),front,.683,1.14,k,48)
  ball(palm,.684,.683,.653,soft)
  support=0
 }
 fixed=0;support=0
 // Index. An independent chain runs from the dorsal knuckle to the
 // curled fingertip, rolling over the side key during the last part of the reach.
 style=12
 shell([.12,-5.39,-2.16],plus(indexRoot,[.14,.54,0]),2.28,1.54,cushion,black)
 bearing(indexRoot,.701)
 support=18
 link(root,[0,indexLengths[0],0],.628)
 for(const [s,k] of [[1,chrome],[-1,steel]]){
  loom([[s*.49,.48,-.19],[s*.67,1.25,-.15],[s*.64,2.34,-.15],[s*.42,3.72,.06]],.066,k)
 }
 support=5
 const ii=indexLengths[1]
 bearing(root,.586);link(root,[0,ii,0],.607)
 for(const s of [-1,1])rod([s*.39,.3,-.44],[s*.39,ii-.32,-.43],.079,chrome)
 support=6
 bearing(root,.533,[1,0,0])
 style=8
 tube([0,0,.401],front,.422,.29,steel)
 rim([0,0,.552],front,.35,.034,chrome)
 bolt([0,0,.563],front,.192)
 finger([0,.042,0],[0,1.87,0],1.255,1.145)
 glove([0,.042,0],[0,1.857,0],1.238,1.118)
 outerJoint([0,0,.369],.578)
 style=12
 ball([0,1.56,0],.29,.29,.242,pad)
 support=0
 // Use the shared handset camera on rear inspection.
 fixed=0;bone=0;style=12
 const back=[0,0,-1],cam=[2.19,6.36,-.476]
 plate([2.097,7.831,-.479],[2.097,4.524,-.479],2.69,.201,.325,black)
 tube(cam,back,1.068,.238,black,64)
 rim(along(cam,back,.112),back,.981,.056,steel,56)
 tube(along(cam,back,.13),back,.843,.096,voids,64)
 rim(along(cam,back,.18),back,.708,.025,brushed,48)
 tube(along(cam,back,.19),back,.528,.032,3,48)
 rim(along(cam,back,.211),back,.378,.017,steel,48)
 tube([2.186,4.989,-.594],back,.222,.068,ivory,36)

 let count=0,total=0
 for(const [g] of parts){count+=g.attributes.position.count;total+=g.index?.count||g.attributes.position.count}
 const vertices=new Float32Array(count*7),indices=new Uint32Array(total)
 let offset=0,index=0
 for(const [g,m,k] of parts){
  if(!g.attributes.normal)g.computeVertexNormals()
  g.applyMatrix4(m)
  const {position:p,normal:n}=g.attributes
  for(let j=0;j<(g.index?.count||p.count);j++)indices[index++]=offset+(g.index?g.index.getX(j):j)
  for(let j=0;j<p.count;j++,offset++){
   const a=7*offset
   vertices[a]=p.getX(j);vertices[a+1]=p.getY(j);vertices[a+2]=p.getZ(j)
   vertices[a+3]=n.getX(j);vertices[a+4]=n.getY(j);vertices[a+5]=n.getZ(j)
   vertices[a+6]=k
  }
  g.dispose()
 }
 return {vertices,indices,batches:[{id:1,count:total,offset:0}]}
}
