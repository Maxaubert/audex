// Northern lights that bend away from the pointer. From the aurora effect in UI Lexicon.
import { HIGH, ease, type Scene } from './scene';
import { shader } from './shader';

const FRAGMENT = `precision highp float;
uniform vec2 res,ptr;
uniform float flow,energy;
float hash(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float noise(vec2 p){
  vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
  return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);
}
vec3 col(float t){
  t=fract(t)*5.;
  vec3 a=vec3(1.,.22,.78),b=vec3(.72,.25,1.),c=vec3(.16,.45,1.),d=vec3(.12,.90,1.),e=vec3(.55,.2,.95);
  return t<1.?mix(a,b,t):t<2.?mix(b,c,t-1.):t<3.?mix(c,d,t-2.):t<4.?mix(d,e,t-3.):mix(e,a,t-4.);
}
float band(float x){x=fract(x);return smoothstep(.12,.46,x)*(1.-smoothstep(.54,.95,x));}
void main(){
  vec2 uv=gl_FragCoord.xy/res,p=gl_FragCoord.xy/res.y,v=p-ptr;
  float near=exp(-dot(v,v)*7.)*energy;
  float a=p.x+p.y*.18+.07*noise(vec2(p.y*1.3,flow*.35))-.16*near*sign(v.x)*smoothstep(0.,.25,abs(v.x));
  float one=band(a*1.55-flow*.16)*.75+.25*band(a*3.1+flow*.1),two=band(a*1.05+flow*.09+.3);
  float ray=.72+.28*noise(vec2(a*26.,flow*.8));
  vec2 m=(uv-vec2(.6,1.02))/vec2(.95,.98);
  float mask=1.-smoothstep(.18,1.,length(m));
  vec3 c=vec3(.030,.033,.048)+(col(a*.62-flow*.05)*one*ray*.82+col(a*.4+.4+flow*.03)*two*.34)*mask*(1.+near*.7);
  c+=(fract(sin(dot(gl_FragCoord.xy,vec2(12.99,78.23)))*43758.55)-.5)*.014;
  gl_FragColor=vec4(c,1.);
}`;

export function aurora(host: HTMLElement): Scene | null {
  // Soft by nature, so half the size is enough.
  const sky = shader(host, FRAGMENT, 0.5, 33);
  if (!sky) return null;
  let [flow, energy, x, y] = [2, 0, 0.9, 0.5];
  return {
    pause: sky.pause,
    stop: sky.stop,
    step(dt, pointer) {
      flow += dt * 0.55;
      energy += ((pointer.over ? 1 : 0) - energy) * ease(dt, 4);
      x += (pointer.x / HIGH - x) * ease(dt, 5);
      y += (1 - pointer.y / HIGH - y) * ease(dt, 5);
      return sky.draw(x, y, energy, flow);
    },
  };
}
