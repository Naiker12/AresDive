// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
/**
 * Hidden SVG filter definition providing subtle optical Liquid Glass refraction
 * for Chromium browsers via `backdrop-filter: url(#ad-liquid-glass)`.
 * Other browsers gracefully fall back to high-saturation frosted glass blur.
 */
export function LiquidGlassDefs() {
  return (
    <svg
      width="0"
      height="0"
      aria-hidden="true"
      focusable="false"
      style={{ position: "absolute", width: 0, height: 0, overflow: "hidden", pointerEvents: "none" }}
    >
      <defs>
        <filter
          id="ad-liquid-glass"
          x="-5%"
          y="-5%"
          width="110%"
          height="110%"
          colorInterpolationFilters="sRGB"
        >
          <feTurbulence
            type="fractalNoise"
            baseFrequency="0.012 0.018"
            numOctaves="2"
            seed="7"
            result="noise"
          />
          <feGaussianBlur
            in="noise"
            stdDeviation="2.8"
            result="smoothed"
          />
          <feDisplacementMap
            in="SourceGraphic"
            in2="smoothed"
            scale="10"
            xChannelSelector="R"
            yChannelSelector="G"
          />
        </filter>
      </defs>
    </svg>
  );
}
