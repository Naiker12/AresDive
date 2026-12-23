// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import type { ReactNode } from "react";

export function FrameBand({
  id,
  children,
  className = "",
  dots = true,
  noLine = false,
}: {
  id?: string;
  children: ReactNode;
  className?: string;
  dots?: boolean;
  noLine?: boolean;
}) {
  return (
    <section
      id={id}
      className={`frame-band ${noLine ? "frame-band--no-line" : ""} ${className}`}
    >
      <div className="frame">{children}</div>
      {dots && (
        <div className="frame" style={{ borderInlineColor: "transparent" }}>
          <div className="frame-dots" aria-hidden="true" />
        </div>
      )}
    </section>
  );
}
