// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export type AgentVisualState =
  | "idle"
  | "listening"
  | "interpreting"
  | "working"
  | "confirming"
  | "paused"
  | "error"
  | "done";

export function AgentMark({
  state = "idle",
  className,
}: {
  state?: AgentVisualState;
  className?: string;
}) {
  return (
    <svg
      viewBox="0 0 16 16"
      fill="currentColor"
      aria-hidden="true"
      className={className}
    >
      <path d="M8 1.5C5.2 1.5 3 3.5 2.7 6.2L2 7.8L4.9 6.8C5.4 5.2 6.6 4.2 8 4.2C9.4 4.2 10.6 5.2 11.1 6.8L14 7.8L13.3 6.2C13 3.5 10.8 1.5 8 1.5Z" />
      <path d="M2.5 8.6L8 14.5L13.5 8.6L11.4 7.8L8 11.5L4.6 7.8L2.5 8.6Z" />
      {state === "idle" && <circle cx="8" cy="7.5" r="1.2" />}
      {state === "listening" && (
        <>
          <circle cx="8" cy="7.5" r="1.1" />
          <circle
            cx="8"
            cy="7.5"
            r="2.1"
            fill="none"
            stroke="currentColor"
            strokeWidth="1"
          />
        </>
      )}
      {state === "interpreting" && (
        <>
          <circle cx="6.2" cy="7.5" r="0.75" />
          <circle cx="8" cy="7.5" r="0.75" />
          <circle cx="9.8" cy="7.5" r="0.75" />
        </>
      )}
      {state === "working" && (
        <>
          <rect x="5.7" y="6.8" width="1.1" height="2" rx=".55" />
          <rect x="7.45" y="5.8" width="1.1" height="3.6" rx=".55" />
          <rect x="9.2" y="6.8" width="1.1" height="2" rx=".55" />
        </>
      )}
      {(state === "paused" || state === "confirming") && (
        <>
          <rect x="6.2" y="6" width="1.3" height="3.2" rx=".65" />
          <rect x="8.5" y="6" width="1.3" height="3.2" rx=".65" />
        </>
      )}
      {state === "error" && (
        <path
          d="M6.8 6.3L9.2 8.7M9.2 6.3L6.8 8.7"
          stroke="currentColor"
          strokeWidth="1.25"
          strokeLinecap="round"
        />
      )}
      {state === "done" && (
        <path
          d="M6.3 7.7L7.5 8.9L9.8 6.4"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.3"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      )}
    </svg>
  );
}
