import * as T from 'three'
import { classicModel } from './studio/classic-model.js'
import { classicPose } from './studio/classic.js'
import { pencilBatches } from './studio/thimble.js'
import { escapement } from './studio/escapement.js'
import { drive, carriage } from './studio/thumb-drive.js'

// Each joint's matrix index is encoded alongside its material in the Studio mesh.
const vs = `
attribute float tag;
uniform mat4 bone[21];
uniform vec3 tip;
varying vec3 n,p;
varying float surface;
void main(){
 int k=int(floor(mod(tag/128.,64.)));
 mat4 transform=bone[k];surface=mod(tag,128.);
 p=(transform*vec4(position,1.)).xyz-tip;
 n=mat3(transform)*normal;
 gl_Position=projectionMatrix*modelViewMatrix*vec4(p,1.);
}
`
const fs = `
varying vec3 n,p;
varying float surface;
float pow2(float a){return a*a;}
void main(){
 vec3 N=normalize(n);
 vec3 L=normalize(vec3(-.29,.83,.57));
 vec3 r=reflect(vec3(0.,0.,-1.),N);
 float f=dot(N,L);
 float diffuse=smoothstep(-.96,.92,f);
 float fres=pow2(1.-abs(N.z));
 float studio=.09+.2*(r.y+1.)+.48*exp(-pow2((r.x+.34)*5.1))+.48*exp(-pow2((r.y-.6)*8.7));
 studio+=.65*exp(-pow2((r.y+.68)*10.1))+.22*fres;
 float spec=.92*pow(max(0.,dot(normalize(L+vec3(0.,0.,1.)),N)),63.);
 int k=int(surface+.5);
 vec3 c;
 if(k==10||k==25||k==15){
   c=vec3(.978,.971,.95)*(.49+.45*diffuse)+.12*studio+.24*spec;
 }else if(k==26||k==27){
   vec3 dye=k==26?vec3(.98,.59,.084):vec3(.975,.79,.58);
   c=dye*(.49+.53*diffuse)+studio*(k==26?.13:.055);
 }else if(k==31||k==8||k==9||k==33||k==5||k==11){
   c=vec3(.037,.041,.054)+studio*.116+diffuse*.036+.071*fres;
   if(k==9||k==33)c*=.55;
 }else{
   c=vec3(.89,.94,.998)*studio*(k==7||k==32?1.:.72)+spec*.32;
   if(k==6||k==29||k==12)c+=.085;
   if(k==30)c*=vec3(.92,1.,1.09);
 }
 gl_FragColor=vec4(c,1.);
}`
export function robot(canvas, height) {
  const renderer = new T.WebGLRenderer({ canvas, alpha: true, antialias: true })
  renderer.setSize(720, height * 2, false)
  const scene = new T.Scene(),
    cam = new T.OrthographicCamera(0, 360, 0, -height, 0.01, 3000)
  cam.position.z = 1000
  let mesh = classicModel('porcelain')
  const tools = pencilBatches(mesh),
    support = []
  for (let i = 0; i < mesh.indices.length; i += 3) {
    const k = Math.floor(mesh.vertices[mesh.indices[i] * 7 + 6] / 128) % 64
    if (k >= 10 && k <= 17) support.push(mesh.indices[i], mesh.indices[i + 1], mesh.indices[i + 2])
  }
  const unit = 49
  const batch = (vertices, indices) => {
    const g = new T.BufferGeometry(),
      buf = new T.InterleavedBuffer(vertices, 7)
    g.setAttribute('position', new T.InterleavedBufferAttribute(buf, 3, 0))
    g.setAttribute('normal', new T.InterleavedBufferAttribute(buf, 3, 3))
    g.setAttribute('tag', new T.InterleavedBufferAttribute(buf, 1, 6))
    g.setIndex(indices)
    const data = new Float32Array(21 * 16),
      origin = new T.Vector3()
    const m = new T.ShaderMaterial({
      side: T.DoubleSide,
      vertexShader: vs,
      fragmentShader: fs,
      uniforms: { bone: { value: data }, tip: { value: origin } },
    })
    const a = new T.Mesh(g, m)
    a.scale.setScalar(unit)
    a.frustumCulled = false
    scene.add(a)
    return (pose, target, x, y) => {
      data.fill(0)
      for (let i = 0; i < 21; i++) if (pose[i]) pose[i].toArray(data, 16 * i)
      origin.set(target[0], target[1], 0)
      a.position.set(x, -y, 0)
    }
  }
  const rails = batch(mesh.vertices, support),
    head = batch(tools.vertices, tools.head),
    rack = batch(tools.vertices, tools.rack)
  let memory = []
  function draw(x, y, t, lift, closing = false) {
    const target = [(x + 98) / unit - 4.1, -2.2 + (height * 0.5 - y) * 0.0042, lift * 0.66]
    const tool = { mode: 'pencil', t, closing }
    const pose = classicPose(carriage(target, tool))
    const parts = drive(pose, 4, tool, target, memory),
      cover = escapement(pose, 4, parts, t, false, memory)
    rails(pose, target, x, y)
    head(parts, target, x, y)
    rack(cover, target, x, y)
    renderer.render(scene, cam)
  }
  return {
    draw,
    destroy() {
      scene.traverse((n) => {
        n.material?.dispose()
        n.geometry?.dispose()
      })
      renderer.dispose()
    },
  }
}
