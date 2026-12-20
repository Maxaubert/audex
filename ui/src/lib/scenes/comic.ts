// A printed page: rays of two yellows, and orange dots that swell under the pointer.
import { HIGH, WIDE, ease, type Scene } from './scene';
import { shader } from './shader';

const FRAGMENT = `precision highp float;
uniform vec2 res,ptr;
uniform float energy;
#define S(a,b,x) smoothstep(a,b,x)
void main(){
  float scale=res.y/${HIGH}.;
  vec2 p=vec2(gl_FragCoord.x,res.y-gl_FragCoord.y)/scale;
  vec2 s=p-vec2(820.,-60.);
  float ray=S(.485,.515,abs(fract(atan(s.y,s.x)*6.2+.135)-.5)*2.);
  vec3 c=mix(vec3(1.,.83,.10),vec3(1.,.90,.36),ray);
  mat2 turn=mat2(.866,.5,-.5,.866);
  vec2 q=turn*p/11.,dot_=(floor(q)+.5)*11.*turn;
  float d=length(dot_-ptr);
  float tone=.10+.62*S(230.,620.,dot_.y+.075*(480.-dot_.x))+energy*.62*exp(-d*d/9000.);
  float size=.60*sqrt(clamp(tone,0.,.95));
  gl_FragColor=vec4(mix(c,vec3(.98,.42,.09),S(size+.05,size-.05,length(fract(q)-.5))),1.);
}`;

export function comic(host: HTMLElement): Scene | null {
  // Sharp edges need every pixel of the screen.
  const page = shader(host, FRAGMENT, Math.max(1.5, devicePixelRatio), 33);
  if (!page) return null;
  let [x, y, energy] = [WIDE / 2, HIGH / 2, 0];
  return {
    pause: page.pause,
    stop: page.stop,
    step(dt, pointer) {
      const goal = pointer.over ? 1 : 0;
      const far = Math.abs(pointer.x - x) + Math.abs(pointer.y - y);
      const moving = Math.abs(goal - energy) > 0.004 || (pointer.over && far > 0.3);
      energy += (goal - energy) * ease(dt, 4);
      x += (pointer.x - x) * ease(dt, 7);
      y += (pointer.y - y) * ease(dt, 7);
      return page.draw(x, y, energy, 0) && moving;
    },
  };
}
