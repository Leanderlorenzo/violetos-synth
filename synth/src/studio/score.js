// One clock drives the mechanical stops, fingertips, key caps and terminal.
export const clamp=x=>Math.max(0,Math.min(1,x))
export function ease(x){x=clamp(x);return x*x*(3-2*x)}
export const keys=['qwertyuiop','asdfghjkl','zxcvbnm.']
export const keyPosition=(r,i)=>[180+34*(i-(keys[r].length-1)/2),592+r*55]
const strokes=['qawzzaqaawzz','trfcftcfrrvc','ujhuhhuujuhh','oplokpooloko']
export const deploy=820,interval=37,hits=96
const release=deploy+interval*hits
export const splitTime=release+1190
// Repairs use a short phrase. The final release leaves time for the receipt.
export const strokesFor=id=>['meadow','cars','logs','santa'].includes(id)?36:hits
export const durationFor=id=>splitTime-(hits-strokesFor(id))*interval
export const opening=(ms,duration=splitTime)=>clamp(ms/deploy)*clamp((duration-ms)/1190)
export const typed=(ms,count=hits)=>clamp((1+Math.floor((ms-deploy)/interval))/count)
// Pick one leading letter per chord of code. Syntax and the rest of each
// fragment arrive as completions. Each arm stays in its own key lanes.
export function keyScore(source,count=hits){
 const score=['','','','']
 for(let n=0;n<count;n++){
  const i=n%4
  const part=source.slice(Math.ceil(n*source.length/count),Math.ceil((n+1)*source.length/count))
  const key=[...part.toLowerCase()].find(ch=>strokes[i].includes(ch))
  score[i]+=key||strokes[i][Math.floor(n/4)%strokes[i].length]
 }
 return score
}
export function strike(i,ms,layout=strokes){
 if(layout.piano)return layout.piano[i]
 const score=layout[i],release=deploy+interval*score.length*4
 const beat=(ms-deploy)/(interval*4)-i*.25,k=Math.floor(beat),p=beat-k
 const at=n=>{
  const letter=score[Math.max(0,Math.min(score.length-1,n))],r=keys.findIndex(s=>s.includes(letter))
  return [...keyPosition(r,keys[r].indexOf(letter)),letter]
 }
 const a=at(k),b=at(k+1),t=ease((p-.15)/.83)
 const over=Math.max(0,deploy+i*interval-ms,ms-(release-(4-i)*interval+35))
 const hover=ease(over/200)
 const travel=k<0||k>=score.length-1?0:.48*Math.sin(Math.PI*t)
 return {x:a[0]+(b[0]-a[0])*t,y:a[1]+(b[1]-a[1])*t,z:.034+travel+.52*hover,hit:!over&&p<.255?a[2]:''}
}

// One ordered stream drives the code, key caps, finger and shutter.
// Reverse alternate passes across the keyboard so it never teleports
// from the last column to the first at the end of a sweep.
const locations=new Map(keys.flatMap((row,r)=>[...row].map((c,i)=>[c,keyPosition(r,i)])))
export function typingPose(ms,layout){
 const count=layout[0].length*4
 const beat=(ms-deploy)/interval,index=Math.floor(beat),time=beat-index
 function glyph(step){
  const n=Math.max(0,Math.min(step,count-1)),lane=n%4
  return layout[n&4?3-lane:lane][n>>2]
 }
 const ch=glyph(index),a=locations.get(ch),b=locations.get(glyph(index+1))
 const active=index>=0&&index<count
 const u=active?ease((time-.16)/.84):0
 const lift=.012+.31*Math.sin(Math.PI*u)+.43*ease(Math.max(-beat,beat-count)/4)
 return {xy:[a[0]+(b[0]-a[0])*u,a[1]+(b[1]-a[1])*u],lift,active,
  hit:active&&time<.63?ch:'',weight:ease(ms/710)*(1-ease((beat-count)/10))}
}
