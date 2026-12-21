import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { rippleEnabled, trailLength } from "./pointer-options";

type AnnotationItem =
  | { kind: "arrow"; id: string; x1: number; y1: number; x2: number; y2: number; origin_x?: number; origin_y?: number; scale: number }
  | { kind: "circle"; id: string; x: number; y: number; r: number; origin_x?: number; origin_y?: number; scale: number }
  | { kind: "highlight"; id: string; x: number; y: number; w: number; h: number; origin_x?: number; origin_y?: number; scale: number }
  | { kind: "point"; id: string; x: number; y: number; w?: number; h?: number; text?: string; origin_x?: number; origin_y?: number; scale: number }
  | { kind: "note"; id: string; text: string; origin_x?: number; origin_y?: number; scale: number };

type AnnotationEvent = AnnotationItem | { kind: "clear" };

const ANNOTATION_TTL_MS = 20_000;
const MAX_ANNOTATIONS = 16;

type AgentTargetEvent = {
  type: "agent-target";
  cmd_id: string;
  phase: "proposed" | "confirming" | "approved" | "acting" | "done" | "rejected";
  kind: "element" | "point";
  monitor: number;
  origin_x?: number;
  origin_y?: number;
  scale: number;
  rect: { x: number; y: number; w: number; h: number };
  label?: string | null;
};

type Vec2 = { x: number; y: number };
const TRAIL_LEN = 16;
const RIPPLE_MS = 480;

/**
 * Transparent, click-through multi-monitor overlay showing:
 * - Translucent guide cursor arrow with critically damped spring & circular trail
 * - Breathing target ring around the proposed control/point
 * - Double concentric click-wave ripple on `acting` (guaranteed to play to completion)
 */
export function PointerLayer() {
  const cursorRef = useRef<HTMLDivElement>(null);
  const ringRef = useRef<HTMLDivElement>(null);
  const rippleOuterRef = useRef<HTMLDivElement>(null);
  const rippleInnerRef = useRef<HTMLDivElement>(null);
  const trailRefs = useRef<(HTMLSpanElement | null)[]>([]);
  const labelRef = useRef<HTMLSpanElement>(null);
  const [annotations, setAnnotations] = useState<AnnotationItem[]>([]);

  useEffect(() => {
    let dispose: (() => void) | undefined;
    let mounted = true;
    const timers = new Map<string, number>();
    void listen<AnnotationEvent>("agent-annotation", ({ payload }) => {
      if (payload.kind === "clear") {
        timers.forEach((t) => window.clearTimeout(t));
        timers.clear();
        setAnnotations([]);
        return;
      }
      setAnnotations((prev) => {
        const filtered = prev.filter((a) => a.id !== payload.id);
        return [...filtered.slice(-(MAX_ANNOTATIONS - 1)), payload];
      });
      const prevTimer = timers.get(payload.id);
      if (prevTimer) window.clearTimeout(prevTimer);
      const timer = window.setTimeout(() => {
        timers.delete(payload.id);
        setAnnotations((prev) => prev.filter((a) => a.id !== payload.id));
      }, ANNOTATION_TTL_MS);
      timers.set(payload.id, timer);
    }).then((fn) => {
      if (mounted) dispose = fn;
      else fn();
    });
    return () => {
      mounted = false;
      timers.forEach((t) => window.clearTimeout(t));
      timers.clear();
      dispose?.();
    };
  }, []);

  useEffect(() => {
    const motionPreference = window.matchMedia("(prefers-reduced-motion: reduce)");
    let rafId = 0;
    let active = false;
    let pos: Vec2 = { x: -120, y: -120 };
    let vel: Vec2 = { x: 0, y: 0 };
    let target: Vec2 = { x: -120, y: -120 };
    let phase: AgentTargetEvent["phase"] = "done";
    let trail: Vec2[] = [];
    let lastTime = 0;
    let hideTimer = 0;
    let rippleEndAt = 0;
    let lastRect: { x: number; y: number; w: number; h: number } | null = null;
    let lastLabel: string | null = null;

    const triggerRipple = (center: Vec2) => {
      if (!rippleEnabled(document.documentElement.dataset.cursorRipple)) { rippleEndAt = 0; return; }
      const reducedMotion = motionPreference.matches;
      rippleEndAt = performance.now() + RIPPLE_MS;
      for (const [el, cls] of [
        [rippleOuterRef.current, reducedMotion ? "ad-ripple-flash" : "ad-ripple-outer"],
        [rippleInnerRef.current, reducedMotion ? "ad-ripple-flash" : "ad-ripple-inner"],
      ] as const) {
        if (!el) continue;
        el.style.transform = `translate3d(${center.x.toFixed(1)}px, ${center.y.toFixed(1)}px, 0)`;
        el.classList.remove("ad-ripple-outer", "ad-ripple-inner", "ad-ripple-flash");
        // Force reflow so rapid consecutive clicks always retrigger the wave cleanly.
        void el.offsetWidth;
        el.classList.add(cls);
      }
      if (cursorRef.current && !reducedMotion) {
        cursorRef.current.classList.remove("ad-cursor-press");
        void cursorRef.current.offsetWidth;
        cursorRef.current.classList.add("ad-cursor-press");
      }
    };

    const applyVisuals = (
      rect: { x: number; y: number; w: number; h: number } | null,
      label?: string | null,
    ) => {
      const rippleLive = performance.now() < rippleEndAt;
      const visible =
        phase === "proposed" || phase === "confirming" || phase === "approved" || phase === "acting" || rippleLive;

      if (cursorRef.current) {
        cursorRef.current.style.transform = `translate3d(${pos.x.toFixed(1)}px, ${pos.y.toFixed(1)}px, 0)`;
        cursorRef.current.style.opacity = visible ? "1" : "0";
        cursorRef.current.dataset.phase = phase;
      }
      const trailSetting = document.documentElement.dataset.cursorTrail;
      const length = trailLength(trailSetting, motionPreference.matches);
      const shownTrail = length ? trail.slice(-length) : [];
      trailRefs.current.forEach((dot, idx) => {
        if (!dot) return;
        const p = shownTrail[idx];
        if (!visible || motionPreference.matches || idx >= length || !p) {
          dot.style.opacity = "0";
          return;
        }
        const ratio = (idx + 1) / length;
        dot.style.transform = `translate3d(${p.x.toFixed(1)}px, ${p.y.toFixed(1)}px, 0) scale(${(0.35 + ratio * 0.55).toFixed(2)})`;
        dot.style.opacity = (ratio * 0.4).toFixed(2);
      });
      if (ringRef.current && rect) {
        ringRef.current.style.transform = `translate3d(${rect.x.toFixed(1)}px, ${rect.y.toFixed(1)}px, 0)`;
        ringRef.current.style.width = `${Math.max(20, rect.w).toFixed(1)}px`;
        ringRef.current.style.height = `${Math.max(20, rect.h).toFixed(1)}px`;
        ringRef.current.style.opacity = visible ? "1" : "0";
        ringRef.current.dataset.phase = rippleLive && phase === "done" ? "acting" : phase;
      }
      if (labelRef.current) {
        labelRef.current.textContent = label || "";
        labelRef.current.style.opacity = visible && label ? "1" : "0";
      }
    };

    const step = (now: number) => {
      const dt = Math.min(0.05, Math.max(0.001, (now - lastTime) / 1000));
      lastTime = now;

      const omega = 18;
      const dx = pos.x - target.x;
      const dy = pos.y - target.y;
      const ax = -omega * omega * dx - 2 * omega * vel.x;
      const ay = -omega * omega * dy - 2 * omega * vel.y;
      vel.x += ax * dt;
      vel.y += ay * dt;
      pos.x += vel.x * dt;
      pos.y += vel.y * dt;

      trail.push({ x: pos.x, y: pos.y });
      if (trail.length > TRAIL_LEN) trail.shift();

      applyVisuals(lastRect, lastLabel);

      const dist = Math.hypot(pos.x - target.x, pos.y - target.y);
      const speed = Math.hypot(vel.x, vel.y);
      if (dist < 0.5 && speed < 1.0) {
        pos = { ...target };
        vel = { x: 0, y: 0 };
        applyVisuals(lastRect, lastLabel);
        active = false;
        rafId = 0;
        return;
      }
      rafId = requestAnimationFrame(step);
    };

    const startLoop = () => {
      if (active) return;
      active = true;
      lastTime = performance.now();
      rafId = requestAnimationFrame(step);
    };

    let dispose: (() => void) | undefined;
    let disposePhase: (() => void) | undefined;
    let mounted = true;
    void listen<{ phase: string }>("agent-phase", ({ payload }) => {
      if (phase === "confirming" && ["error", "stopped", "idle", "done"].includes(payload.phase)) {
        phase = "rejected";
        rippleEndAt = 0;
        applyVisuals(lastRect, lastLabel);
      }
    }).then(fn => { if (mounted) disposePhase = fn; else fn(); });
    void listen<AgentTargetEvent>("agent-target", ({ payload }) => {
      clearTimeout(hideTimer);
      const scale = payload.scale > 0 ? payload.scale : window.devicePixelRatio || 1;
      const ox = payload.origin_x ?? 0;
      const oy = payload.origin_y ?? 0;
      const cssRect = {
        x: (payload.rect.x - ox) / scale,
        y: (payload.rect.y - oy) / scale,
        w: payload.rect.w / scale,
        h: payload.rect.h / scale,
      };
      const center = { x: cssRect.x + cssRect.w / 2, y: cssRect.y + cssRect.h / 2 };
      lastRect = cssRect;
      lastLabel = payload.label ?? null;
      phase = payload.phase;

      if (phase === "acting") {
        pos = { ...center };
        target = { ...center };
        vel = { x: 0, y: 0 };
        triggerRipple(center);
        applyVisuals(lastRect, lastLabel);
        return;
      }

      if (phase === "done" || phase === "rejected") {
        const remainingRipple = Math.max(0, rippleEndAt - performance.now());
        hideTimer = window.setTimeout(() => {
          applyVisuals(lastRect, lastLabel);
        }, remainingRipple + (phase === "done" ? 160 : 60));
        applyVisuals(lastRect, lastLabel);
        return;
      }

      if (pos.x < -50 && phase === "confirming" && !motionPreference.matches) {
        pos = { x: center.x - 48, y: center.y - 24 };
        vel = { x: 0, y: 0 };
        trail = [];
        target = center;
        applyVisuals(lastRect, lastLabel);
        startLoop();
      } else if (pos.x < -50 || motionPreference.matches) {
        pos = { ...center };
        vel = { x: 0, y: 0 };
        trail = [];
        target = { ...center };
        applyVisuals(lastRect, lastLabel);
      } else {
        target = center;
        startLoop();
      }
    }).then((fn) => {
      if (mounted) dispose = fn;
      else fn();
    });

    return () => {
      mounted = false;
      clearTimeout(hideTimer);
      if (rafId) cancelAnimationFrame(rafId);
      dispose?.();
      disposePhase?.();
    };
  }, []);

  const toCss = (x: number, y: number, item: AnnotationItem) => {
    const scale = item.scale > 0 ? item.scale : window.devicePixelRatio || 1;
    return {
      x: (x - (item.origin_x ?? 0)) / scale,
      y: (y - (item.origin_y ?? 0)) / scale,
      scale,
    };
  };
  const notes = annotations.filter((a): a is Extract<AnnotationItem, { kind: "note" }> => a.kind === "note");
  const pointCallouts = annotations.filter(
    (a): a is Extract<AnnotationItem, { kind: "point" }> => a.kind === "point" && Boolean(a.text),
  );

  return (
    <div className="ad-pointer-layer" aria-hidden="true">
      {annotations.length > 0 && (
        <svg className="ad-annotation-svg" width="100%" height="100%">
          <defs>
            <marker id="ad-ann-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
              <path d="M 0 0 L 10 5 L 0 10 z" fill="var(--ad-cursor-color, var(--primary))" />
            </marker>
          </defs>
          {annotations.map((ann) => {
            if (ann.kind === "arrow") {
              const p1 = toCss(ann.x1, ann.y1, ann);
              const p2 = toCss(ann.x2, ann.y2, ann);
              return (
                <line
                  key={ann.id}
                  x1={p1.x}
                  y1={p1.y}
                  x2={p2.x}
                  y2={p2.y}
                  className="ad-ann-arrow"
                  markerEnd="url(#ad-ann-arrow)"
                />
              );
            }
            if (ann.kind === "circle") {
              const c = toCss(ann.x, ann.y, ann);
              return (
                <circle
                  key={ann.id}
                  cx={c.x}
                  cy={c.y}
                  r={Math.max(8, ann.r / c.scale)}
                  className="ad-ann-circle"
                />
              );
            }
            if (ann.kind === "highlight") {
              const p = toCss(ann.x, ann.y, ann);
              return (
                <rect
                  key={ann.id}
                  x={p.x}
                  y={p.y}
                  width={Math.max(8, ann.w / p.scale)}
                  height={Math.max(8, ann.h / p.scale)}
                  rx={10}
                  className="ad-ann-highlight"
                />
              );
            }
            if (ann.kind === "point") {
              const p = toCss(ann.x, ann.y, ann);
              return (
                <circle key={ann.id} cx={p.x} cy={p.y} r={14} className="ad-ann-circle" />
              );
            }
            return null;
          })}
        </svg>
      )}
      {pointCallouts.map((ann) => {
        const p = toCss(ann.x, ann.y, ann);
        return (
          <div
            key={`bubble-${ann.id}`}
            className="ad-ann-point-bubble"
            style={{ transform: `translate3d(${(p.x + 20).toFixed(1)}px, ${(p.y - 16).toFixed(1)}px, 0)` }}
          >
            {ann.text}
          </div>
        );
      })}
      {notes.length > 0 && (
        <div className="ad-ann-notes">
          {notes.map((n) => (
            <div key={n.id} className="ad-ann-note">
              {n.text}
            </div>
          ))}
        </div>
      )}
      <div ref={ringRef} className="ad-target-ring">
        <span ref={labelRef} className="ad-target-label" />
      </div>
      {Array.from({ length: TRAIL_LEN }).map((_, i) => (
        <span
          key={i}
          ref={(el) => {
            trailRefs.current[i] = el;
          }}
          className="ad-pointer-trail"
          data-index={i}
        />
      ))}
      <div ref={rippleOuterRef} className="ad-click-ripple" />
      <div ref={rippleInnerRef} className="ad-click-ripple ad-click-ripple-inner" />
      <div ref={cursorRef} className="ad-pointer-cursor">
        <svg viewBox="0 0 24 24" fill="none" className="ad-cursor-arrow">
          <path
            d="M4.5 3.5L19.5 11.2L12.6 13.1L9.9 20L4.5 3.5Z"
            fill="var(--ad-cursor-color, var(--primary))"
            stroke="#ffffff"
            strokeWidth="1.8"
            strokeLinejoin="round"
          />
        </svg>
        <span className="ad-cursor-dot"/><span className="ad-cursor-ring"/><span className="ad-cursor-crosshair">⊕</span>
      </div>
    </div>
  );
}
