export type TrailMode = "off" | "short" | "long";
export function trailLength(mode: string | undefined, reducedMotion: boolean): number {
  if (reducedMotion || mode === "off") return 0;
  return mode === "long" ? 16 : 8;
}
export function rippleEnabled(value: string | undefined): boolean { return value !== "off"; }
