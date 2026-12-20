import { HIGH, WIDE } from './scene';

const VERTEX = 'attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}';

/** A canvas that one fragment shader fills. Null when the PC cannot draw it; the theme's
    plain background then stays. */
export function shader(host: HTMLElement, fragment: string, scale: number, pause: number) {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [Math.round(WIDE * scale), Math.round(HIGH * scale)];
  const gl = canvas.getContext('webgl', { alpha: false, antialias: false, depth: false });
  if (!gl) return null;

  const program = gl.createProgram();
  for (const [kind, text] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const part = gl.createShader(kind);
    if (!part) return null;
    gl.shaderSource(part, text);
    gl.compileShader(part);
    gl.attachShader(program, part);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const corner = gl.getAttribLocation(program, 'a');
  gl.enableVertexAttribArray(corner);
  gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);
  gl.uniform2f(gl.getUniformLocation(program, 'res'), canvas.width, canvas.height);
  const at = { ptr: 0, flow: 0, energy: 0 } as Record<string, WebGLUniformLocation | null>;
  for (const name in at) at[name] = gl.getUniformLocation(program, name);
  host.append(canvas);
  // The graphics driver restarted: show the plain background.
  canvas.addEventListener('webglcontextlost', () => canvas.remove());

  return {
    pause,
    /** False when it can no longer draw. */
    draw(x: number, y: number, energy: number, flow: number): boolean {
      gl.uniform2f(at.ptr!, x, y);
      gl.uniform1f(at.energy!, energy);
      gl.uniform1f(at.flow!, flow);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      return !gl.isContextLost();
    },
    stop() {
      canvas.remove();
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
