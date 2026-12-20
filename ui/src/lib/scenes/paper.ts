// Cut paper hills that shift by depth with the pointer. From the paper cutout effect in UI Lexicon.
import { HIGH, WIDE, ease, type Scene } from './scene';

export interface Papers {
  sun: string;
  /** As #rrggbbaa. */
  glow: string;
  cloud: string;
  /** The edge of each hill, from the back to the front. */
  rims: string[];
  hills: [top: string, bottom: string][];
}

export const BLACK: Papers = {
  sun: '#ff4fd8',
  glow: '#ff4fd855',
  cloud: '#17161f',
  rims: ['#ff4fd8d9', '#d76de0d9', '#ae8be8d9', '#86aaefd9', '#5dc8f7d9', '#35e6ffd9'],
  hills: [
    ['#1c1b26', '#13121a'],
    ['#181721', '#100f16'],
    ['#14131c', '#0d0c13'],
    ['#100f17', '#0a0a0f'],
    ['#0c0c12', '#07070b'],
    ['#08080c', '#040406'],
  ],
};

export const DUSK: Papers = {
  sun: '#ffc690',
  glow: '#ffc58f88',
  cloud: '#7a4f8c',
  rims: Array<string>(6).fill('#ffdeec3d'),
  hills: [
    ['#c0739f', '#8a4f8c'],
    ['#9556a0', '#673a85'],
    ['#6d4196', '#472a72'],
    ['#4b2f82', '#2f1e5c'],
    ['#302163', '#1c1442'],
    ['#1a1340', '#0d0a24'],
  ],
};

/** The drawing is made on a larger sheet: this much smaller, and this far up, in the window. */
const SCALE = 0.8;
const UP = 112;
/** How far the front layer moves to each side and up or down. */
const SWAY = { x: 118, y: 30 };
const SIDE = SWAY.x + 12;

/** Middle height, height of the waves, how far in front (0 to 1), number of trees. */
const SHAPES = [
  [455, 55, 0.16, 0],
  [505, 60, 0.3, 0],
  [560, 52, 0.46, 8],
  [620, 46, 0.64, 0],
  [672, 42, 0.82, 6],
  [735, 34, 1, 0],
] as const;
/** The highest a tree stands above its hill. */
const TREE = 125;

export function paper(host: HTMLElement, look: Papers): Scene | null {
  const layers: { el: HTMLElement; depth: number }[] = [];
  // Sharp edges need every pixel of the screen.
  const dots = Math.max(1.5, devicePixelRatio);

  const add = (el: HTMLElement, depth: number) => {
    layers.push({ el, depth });
    host.append(el);
  };

  /** A sheet that holds only the strip of the drawing between two heights. */
  function strip(top: number, bottom: number, draw: (g: CanvasRenderingContext2D) => void) {
    const canvas = document.createElement('canvas');
    const [wide, high] = [WIDE + 2 * SIDE, (bottom - top) * SCALE];
    [canvas.width, canvas.height] = [Math.ceil(wide * dots), Math.ceil(high * dots)];
    const g = canvas.getContext('2d');
    if (!g) return null;
    canvas.style.cssText = `left:${-SIDE}px;top:${top * SCALE - UP}px;width:${wide}px;height:${high}px`;
    g.scale(dots, dots);
    g.translate(SIDE, 0);
    g.scale(SCALE, SCALE);
    g.translate(0, -top);
    draw(g);
    return canvas;
  }

  const sun = document.createElement('i');
  const edge = 300 * SCALE;
  sun.style.cssText =
    `left:${790 * SCALE - edge}px;top:${350 * SCALE - UP - edge}px;width:${2 * edge}px;height:${2 * edge}px;` +
    `background:radial-gradient(circle,${look.sun} ${86 * SCALE}px,#0000 ${86 * SCALE + 0.7}px),` +
    `radial-gradient(circle,${look.glow} ${60 * SCALE}px,${look.glow.slice(0, 7)}00 ${edge}px)`;
  add(sun, 0.05);

  const clouds = strip(190, 350, (g) => {
    g.shadowColor = '#0006';
    g.shadowBlur = 18 * dots;
    g.shadowOffsetY = 6 * dots;
    g.fillStyle = look.cloud;
    for (const [x, y, s] of [
      [330, 300, 1.2],
      [1010, 240, 0.9],
      [640, 250, 0.7],
    ] as const) {
      const arc = (r: number, to: number, down: number) =>
        `a${r * s} ${r * s} 0 0 1 ${to * s} ${down * s}`;
      const shape = `M${x - 70 * s} ${y}${arc(30, 38, -26)}${arc(40, 72, -6)}${arc(28, 30, 32)}z`;
      g.fill(new Path2D(shape));
    }
  });
  if (!clouds) {
    sun.remove();
    return null;
  }
  add(clouds, 0.1);

  // The same hills every time.
  let seed = 7;
  const random = () => {
    seed = (seed * 16807) % 2147483647;
    return (seed - 1) / 2147483646;
  };
  SHAPES.forEach(([base, amp, depth, trees], n) => {
    const f = [0.004 + random() * 0.003, 0.011 + random() * 0.006, 0.027 + random() * 0.01];
    const q = [random() * 6.3, random() * 6.3, random() * 6.3];
    const wave = (x: number, i: number) => Math.sin(x * f[i]! + q[i]!);
    const y = (x: number) => base + amp * (wave(x, 0) * 0.62 + wave(x, 1) * 0.28 + wave(x, 2) * 0.1);
    let top = '';
    for (let x = -180; x <= 1380; x += 12) top += `${top ? 'L' : 'M'}${x} ${y(x).toFixed(1)}`;
    let shape = `${top}L1380 960L-180 960Z`;
    for (let i = 0; i < trees; i++) {
      const x = 60 + (1080 / trees) * (i + random() * 0.8);
      const foot = y(x) + 6;
      const h = 52 + random() * 60 * depth;
      const w = h * 0.3;
      shape += `M${x - w} ${foot}L${x} ${foot - h}L${x + w} ${foot}Z`;
      shape += `M${x - w * 0.78} ${foot - h * 0.38}L${x} ${foot - h * 1.12}L${x + w * 0.78} ${foot - h * 0.38}Z`;
    }
    // Below the lowest point of the next hill nothing of this one can be seen.
    const next = SHAPES[n + 1];
    const bottom = next ? next[0] + next[1] + 25 : (HIGH + SWAY.y + UP) / SCALE + 5;
    const hill = strip(base - amp - (trees ? TREE : 0) - 45, bottom, (g) => {
      const fill = g.createLinearGradient(0, base - amp, 0, base + amp + 150);
      fill.addColorStop(0, look.hills[n]![0]);
      fill.addColorStop(1, look.hills[n]![1]);
      g.save();
      g.shadowColor = '#05020fb0';
      g.shadowBlur = 26 * dots;
      g.shadowOffsetY = -5 * dots;
      g.fillStyle = fill;
      g.fill(new Path2D(shape));
      g.restore();
      g.strokeStyle = look.rims[n]!;
      g.lineWidth = 2.2;
      g.stroke(new Path2D(top));
    });
    if (hill) add(hill, depth);
  });

  let [x, y] = [0, 0];
  return {
    pause: 16,
    step(dt, pointer) {
      const to = (at: number, size: number) => (pointer.over ? (at / size) * 2 - 1 : 0);
      const [tx, ty] = [to(pointer.x, WIDE), to(pointer.y, HIGH)];
      if (Math.abs(tx - x) + Math.abs(ty - y) < 2e-3) return false;
      x += (tx - x) * ease(dt, 5);
      y += (ty - y) * ease(dt, 5);
      // The compositor moves finished sheets, so nothing is drawn again.
      for (const { el, depth } of layers) {
        el.style.transform = `translate3d(${-x * SWAY.x * depth}px,${-y * SWAY.y * depth}px,0)`;
      }
      return true;
    },
    stop: () => layers.forEach(({ el }) => el.remove()),
  };
}
