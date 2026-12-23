// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useRef, useState } from "react";
import { emitTo, listen } from "@tauri-apps/api/event";
import { advanceAxis, cssTarget, driveSample, pointerTransition, rippleEnabled, trailLength, type PointerStep } from "./pointer-options";

type AnnotationItem =
  | { kind: "arrow"; id: string; x1: number; y1: number; x2: number; y2: number; origin_x?: number; origin_y?: number; scale: number }
  | { kind: "circle"; id: string; x: number; y: number; r: number; origin_x?: number; origin_y?: number; scale: number }
  | { kind: "highlight"; id: string; x: number; y: number; w: number; h: number; origin_x?: number; origin_y?: number; scale: number }
  | { kind: "point"; id: string; x: number; y: number; w?: number; h?: number; text?: string; origin_x?: number; origin_y?: number; scale: number }
  | { kind: "note"; id: string; text: string; origin_x?: number; origin_y?: number; scale: number };

type AnnotationEvent = AnnotationItem | { kind: "clear" };

const ANNOTATION_TTL_MS = 20_000;
const MAX_ANNOTATIONS = 16;

type AgentTargetEvent = PointerStep & {
  type: "agent-target";
  start?: Vec2 | null;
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
 * - Click waves only after a successful Drive click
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
    let current: AgentTargetEvent | null = null;
    let guiding = false;
    let localGuide = false;
    const announceGuide = (visible: boolean) => {
      void emitTo("command-bar", "guide-visible", visible).catch(() => undefined);
    };
    let usingSystemCursor = false;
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
        cursorRef.current.style.opacity = visible && !usingSystemCursor ? "1" : "0";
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
        ringRef.current.style.opacity = visible && (!guiding || localGuide) ? "1" : "0";
        ringRef.current.style.borderRadius = localGuide ? "50%" : "";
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

      const x = advanceAxis(pos.x, vel.x, target.x, dt);
      const y = advanceAxis(pos.y, vel.y, target.y, dt);
      pos = { x: x.value, y: y.value };
      vel = { x: x.speed, y: y.speed };

      trail.push({ x: pos.x, y: pos.y });
      if (trail.length > TRAIL_LEN) trail.shift();

      applyVisuals(lastRect, lastLabel);

      const dist = Math.hypot(pos.x - target.x, pos.y - target.y);
      const speed = Math.hypot(vel.x, vel.y);
      if (dist < 0.5 && speed < 1.0) {
        pos = { ...target };
        vel = { x: 0, y: 0 };
        trail = [];
        applyVisuals(lastRect, lastLabel);
        if (localGuide) announceGuide(true);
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

    const stopMotion = () => {
      if (rafId) cancelAnimationFrame(rafId);
      rafId = 0;
      active = false;
      trail = [];
      vel = { x: 0, y: 0 };
    };

    const reset = () => {
      window.clearTimeout(hideTimer);
      stopMotion();
      current = null;
      if (localGuide) announceGuide(false);
      localGuide = false;
      guiding = false;
      usingSystemCursor = false;
      phase = "rejected";
      rippleEndAt = 0;
      for (const el of [rippleOuterRef.current, rippleInnerRef.current]) {
        el?.classList.remove("ad-ripple-outer", "ad-ripple-inner", "ad-ripple-flash");
      }
      cursorRef.current?.classList.remove("ad-cursor-press");
      applyVisuals(lastRect, lastLabel);
    };

    const moveTo = (center: Vec2) => {
      target = center;
      if (motionPreference.matches || usingSystemCursor) {
        stopMotion();
        pos = { ...center };
      } else {
        if (pos.x < 0 || performance.now() - lastTime > 1800) {
          pos = { x: Math.max(0, center.x - 48), y: Math.max(0, center.y - 24) };
          vel = { x: 0, y: 0 };
          trail = [];
        }
        startLoop();
      }
      applyVisuals(lastRect, lastLabel);
    };

    const subscriptions: (() => void)[] = [];
    let mounted = true;
    const subscribe = <T,>(name: string, handle: (payload: T) => void) => {
      void listen<T>(name, ({payload}) => { if (mounted) handle(payload); })
        .then(fn => { if (mounted) subscriptions.push(fn); else fn(); });
    };
    subscribe<string>("agent-preview-cancelled", id => {
      if (current?.cmd_id === id && phase === "confirming") reset();
    });
    subscribe<{ phase: string }>("agent-phase", event => {
      if (["error", "stopped"].includes(event.phase) ||
          (current && ["idle", "done"].includes(event.phase))) reset();
    });
    subscribe<{ start: Vec2; end: Vec2 }>("local-guide", ({ start, end }) => {
      if (current) return;
      reset();
      guiding = localGuide = true;
      phase = "proposed";
      lastLabel = null;
      lastRect = { x: end.x - 18, y: end.y - 18, w: 36, h: 36 };
      pos = start;
      lastTime = performance.now();
      moveTo(end);
      if (motionPreference.matches) announceGuide(true);
      hideTimer = window.setTimeout(reset, 2200);
    });
    subscribe<AnnotationEvent>("agent-annotation", ann => {
      if (ann.kind === "clear") {
        if (guiding) reset();
        return;
      }
      if (current || ann.kind === "note") return;
      reset();
      const scale = ann.scale > 0 ? ann.scale : window.devicePixelRatio || 1;
      const end = ann.kind === "arrow" ? { x: ann.x2, y: ann.y2 }
        : ann.kind === "highlight" ? { x: ann.x + ann.w / 2, y: ann.y + ann.h / 2 } : ann;
      guiding = true;
      phase = "proposed";
      lastLabel = null;
      moveTo({ x: (end.x - (ann.origin_x ?? 0)) / scale, y: (end.y - (ann.origin_y ?? 0)) / scale });
      hideTimer = window.setTimeout(reset, 1800);
    });
    subscribe<{id: string; x: number; y: number}>("drive-motion", sample => {
      if (!current || !usingSystemCursor || motionPreference.matches) return;
      const point = driveSample(current, sample, current.origin_x ?? 0, current.origin_y ?? 0, current.scale);
      if (!point) return;
      trail.push(point);
      if (trail.length > TRAIL_LEN) trail.shift();
      applyVisuals(lastRect, lastLabel);
    });
    subscribe<AgentTargetEvent>("agent-target", payload => {
      const transition = pointerTransition(current, payload);
      if (transition === "ignore") return;
      if (transition === "clear") { reset(); return; }
      const scale = payload.scale > 0 ? payload.scale : window.devicePixelRatio || 1;
      const { center, bounds } = cssTarget(payload.rect, payload.origin_x ?? 0, payload.origin_y ?? 0, scale);
      if (transition === "ripple") {
        current = null;
        phase = "done";
        trail = [];
        triggerRipple(center);
        applyVisuals(lastRect, lastLabel);
        hideTimer = window.setTimeout(reset, RIPPLE_MS);
        return;
      }

      if (current?.cmd_id !== payload.cmd_id) {
        reset();
        if (payload.start) {
          pos = payload.start;
          lastTime = performance.now();
        }
      }
      current = payload;
      phase = payload.phase;
      lastRect = bounds;
      lastLabel = payload.label ?? null;
      // Preview with a virtual arrow, then trace the real Windows pointer without duplicating it.
      usingSystemCursor = payload.click && phase === "acting";
      moveTo(center);
      window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(reset, phase === "confirming" ? 31000 : 6000);
    });

    return () => {
      mounted = false;
      reset();
      subscriptions.forEach(dispose => dispose());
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
