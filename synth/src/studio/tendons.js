import {v,pt} from './kinematics.js'
import {pod} from './thumb-drive.js'

// Paired flexor / return lines pass through the guides on both links.
// Update only the centre lines and their parallel-transport frames. The
// topology and GPU allocation stay fixed throughout a typing sequence.
export function tendonMesh(){
 const sides=7,steps=11,links=4*2*2
 const vertices=new Float32Array(links*(steps+1)*sides*7)
 const indices=[]
 const circle=Array.from({length:sides},(_,i)=>[Math.cos(i*2*Math.PI/sides),Math.sin(i*2*Math.PI/sides)])
 for(let i=0;i<links;i++)for(let j=0;j<steps;j++)for(let k=0;k<sides;k++){
  const a=(i*(steps+1)+j)*sides,b=a+k,c=a+(k+1)%sides
  indices.push(b,c,b+sides,c,c+sides,b+sides)
 }
 const guides=Array.from({length:8},()=>v(0,1,0))
 let ptr
 const lateral=v(),up=v(),tangent=v(),normal=v(),across=v(),pos=v(),delta=v()
 function cable(a,b,side,radius,mat,guide){
  const length=b.distanceTo(a)
  delta.subVectors(b,a).normalize()
  lateral.copy(guide)
  if(Math.abs(delta.dot(lateral))>.999)lateral.set(Math.abs(delta.x)>.8?0:1,0,Math.abs(delta.x)>.8?1:0)
  lateral.addScaledVector(delta,-lateral.dot(delta)).normalize()
  guide.copy(lateral)
  up.crossVectors(delta,lateral)
  // Slack is drawn back into the capstan as each tube extends.
  const slack=.045+Math.max(0,3.56-length)*.035
  across.copy(up)
  for(let j=0;j<=steps;j++){
   const t=j/steps,s=Math.sin(t*Math.PI)
   const separation=.114+.032*Math.cos(t*Math.PI)+slack*s
   pos.lerpVectors(a,b,t).addScaledVector(lateral,side*separation).addScaledVector(up,.074+.043*s)
   tangent.copy(delta).multiplyScalar(length).addScaledVector(lateral,side*Math.PI*(slack*Math.cos(t*Math.PI)-.032*s)).addScaledVector(up,.043*Math.PI*Math.cos(t*Math.PI)).normalize()
   across.addScaledVector(tangent,-tangent.dot(across)).normalize()
   normal.crossVectors(tangent,across)
   for(const [x,y] of circle){
    const nx=x*across.x+y*normal.x,ny=x*across.y+y*normal.y,nz=x*across.z+y*normal.z
    vertices[ptr++]=pos.x+nx*radius;vertices[ptr++]=pos.y+ny*radius;vertices[ptr++]=pos.z+nz*radius
    vertices[ptr++]=nx;vertices[ptr++]=ny;vertices[ptr++]=nz;vertices[ptr++]=mat
   }
  }
 }
 return {vertices,indices:new Uint32Array(indices),update(parts){
  ptr=0
  for(let i=0;i<4;i++){
   const k=pod(i),socket=pt(parts[k]),elbow=pt(parts[k+5]),tip=pt(parts[k+10])
   for(const side of [-1,1]){
    cable(socket,elbow,side,.024,side===1?30:31,guides[i*2])
    cable(elbow,tip,side,.019,side===1?31:29,guides[i*2+1])
   }
  }
  return vertices
 }}
}
