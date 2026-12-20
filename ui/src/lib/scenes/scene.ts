export interface Pointer {
  x: number;
  y: number;
  over: boolean;
}

/** A moving background. The numbers are window pixels at 100%. */
export interface Scene {
  /** Move on by `dt` seconds. False when it has come to rest. */
  step(dt: number, pointer: Pointer): boolean;
  /** Give back what it holds. */
  stop(): void;
  /** Milliseconds between two pictures, so a fast screen does not cost more. */
  pause: number;
}

export const WIDE = 960;
export const HIGH = 528;

export const ease = (dt: number, rate: number) => 1 - Math.exp(-dt * rate);
