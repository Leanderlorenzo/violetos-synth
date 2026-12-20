/* Moto G Play 2024. Dimensions in centimetres. The front faces +z. */
import * as THREE from 'three';

export const W = 7.5, H = 16.4, D = 0.83, R = 1.02, B = 0.24;
export const FW = W - 2 * B, FH = H - 2 * B;
export const SW = FW - 0.24, SH = SW / 0.45, SY = (FH - SH) / 2 - 0.28;
export function rr(w, h, r, x0 = 0, y0 = 0) {
  const s = new THREE.Shape(), x = x0 - w / 2, y = y0 - h / 2;
  s.moveTo(x + r, y); s.lineTo(x + w - r, y); s.absarc(x + w - r, y + r, r, -Math.PI / 2, 0);
  s.lineTo(x + w, y + h - r); s.absarc(x + w - r, y + h - r, r, 0, Math.PI / 2);
  s.lineTo(x + r, y + h); s.absarc(x + r, y + h - r, r, Math.PI / 2, Math.PI);
  s.lineTo(x, y + r); s.absarc(x + r, y + r, r, Math.PI, Math.PI * 1.5);
  return s;
}
export function flat(w, h, r, seg = 24) {
  const g = new THREE.ShapeGeometry(rr(w, h, r), seg), p = g.attributes.position, uv = g.attributes.uv;
  for (let i = 0; i < p.count; i++) uv.setXY(i, (p.getX(i) + w / 2) / w, (p.getY(i) + h / 2) / h);
  return g;
}

export function buildPhone(){
  const group=new THREE.Group(),frame=new THREE.Group(),display=new THREE.Group()
  group.add(frame,display)
  const material=new THREE.MeshBasicMaterial()
  function mesh(geometry,parent=frame){
    const part=new THREE.Mesh(geometry,material)
    parent.add(part)
    return part
  }
  const bodyG = new THREE.ExtrudeGeometry(rr(FW, FH, R - B), { depth: D - 2 * B, bevelEnabled: true, bevelThickness: B, bevelSize: B, bevelSegments: 12, curveSegments: 32 }); bodyG.translate(0, 0, -(D - 2 * B) / 2);
  mesh(bodyG)
  const slot = (w, h, x, y, top) => { const o = mesh(new THREE.ShapeGeometry(rr(w, h, h / 2), 8)); o.rotation.x = top ? -Math.PI / 2 : Math.PI / 2; o.position.set(x, (top ? 1 : -1) * (H / 2 + 0.002), 0); return o; };
  slot(0.9, 0.3, 0, 0); for (let i = 0; i < 3; i++) slot(0.42, 0.12, 1.55 + i * 0.52, 0); slot(0.09, 0.09, -1.5, 0);
  slot(0.4, 0.4, -1.85, 0, true); slot(0.08, 0.08, 1.7, 0, true);
  const keys = {};
  { const k = (len, y, out) => { const g = new THREE.ExtrudeGeometry(rr(out>.06?.29:.2, len, out>.06?.145:.1), { depth: out, bevelEnabled: true, bevelThickness: 0.015, bevelSize: 0.015, bevelSegments: 3 }); const o = mesh(g); o.rotation.y = Math.PI / 2; o.position.set(W / 2 - 0.012, y, 0); return o; };
    keys.volume = k(2.15, 3.55, 0.045); keys.power = k(1.36, 1.25, 0.053);
    const tray = mesh(new THREE.ShapeGeometry(rr(0.26, 1.7, 0.13), 8)); tray.rotation.y = -Math.PI / 2; tray.position.set(-W / 2 - 0.002, 4.3, 0); }
  const glass=mesh(flat(FW,FH,R-B),display)
  glass.position.z=D/2+.002
  const scr = new THREE.Mesh(flat(SW, SH, 0.62), material); scr.position.set(0, SY, D / 2 + 0.005);
  const hole = new THREE.Mesh(new THREE.CircleGeometry(0.17, 28),material); hole.position.set(0, SY + SH / 2 - 0.42, D / 2 + 0.008);
  const eye = new THREE.Mesh(new THREE.CircleGeometry(0.075, 20),material); eye.position.set(0, SY + SH / 2 - 0.42, D / 2 + 0.009);
  const ear = new THREE.Mesh(new THREE.PlaneGeometry(1.1, 0.04),material); ear.position.set(0, FH / 2 - 0.07, D / 2 + 0.004);
  display.add(scr,hole,eye,ear)
  return {group,parts:{glass,scr,hole,eye,power:keys.power}}
}
