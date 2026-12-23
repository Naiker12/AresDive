// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useState } from "react";
import { motion, AnimatePresence } from "motion/react";
import {
  CheckCircle2,
  Compass,
  FileText,
  Mail,
  MessageSquare,
  Mic,
  PlaySquare,
  Shield,
} from "lucide-react";
import { AgentMark } from "@/components/agent-mark";
import { FrameBand } from "@/components/frame-rail";
import { Reveal } from "@/components/reveal";
import { USE_CASES } from "@/data/landing-content";

const UC_ICONS = [Mail, PlaySquare, Shield, FileText, Compass, MessageSquare];
const AUTO_MS = 5800;

export function UseCases() {
  const [activeIdx, setActiveIdx] = useState(0);
  const [paused, setPaused] = useState(false);
  const current = USE_CASES[activeIdx];

  useEffect(() => {
    if (paused) return;
    const id = window.setInterval(() => {
      setActiveIdx((i) => (i + 1) % USE_CASES.length);
    }, AUTO_MS);
    return () => window.clearInterval(id);
  }, [paused]);

  return (
    <FrameBand id="use-cases">
      <div className="usecases-section">
        <Reveal className="section-head">
          <h2 className="section-title">Qué puedes pedirle a AresDive</h2>
          <p className="section-lead">
            Desde preparar borradores de correo hasta consultar controles de
            una ventana en modo Dictar o Actuar con confirmación.
          </p>
        </Reveal>

        <div
          className="usecases-grid"
          onMouseEnter={() => setPaused(true)}
          onMouseLeave={() => setPaused(false)}
        >
          {/* Left tabs list */}
          <div role="tablist" aria-label="Casos de uso de AresDive">
            {USE_CASES.map((item, idx) => {
              const Icon = UC_ICONS[idx % UC_ICONS.length];
              const isActive = idx === activeIdx;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="tab"
                  aria-selected={isActive}
                  onClick={() => setActiveIdx(idx)}
                  className="uc-tab"
                >
                  <div className="flex items-start gap-3.5">
                    <span
                      className={`mt-0.5 size-8 rounded-xl grid place-items-center flex-none transition-colors ${
                        isActive
                          ? "bg-[var(--ad-crimson-wash)] text-[var(--ad-crimson)]"
                          : "bg-[#f4f4f6] text-[var(--muted)]"
                      }`}
                    >
                      <Icon className="size-4" aria-hidden="true" />
                    </span>
                    <div className="min-w-0">
                      <div
                        className={`text-[17px] font-medium tracking-tight ${
                          isActive ? "text-[var(--ink)]" : "text-[var(--ink-2)]"
                        }`}
                      >
                        {item.title}
                      </div>
                      {isActive && (
                        <p className="mt-1.5 text-[14px] leading-relaxed text-[var(--muted)] m-0">
                          {item.desc}
                        </p>
                      )}
                    </div>
                  </div>
                  {isActive && (
                    <span
                      key={`${item.id}-${paused ? "p" : "r"}`}
                      className="uc-tab-progress"
                      style={{
                        width: "100%",
                        transformOrigin: "left center",
                        animation: paused
                          ? "none"
                          : `ad-bar-fill ${AUTO_MS}ms linear both`,
                      }}
                    />
                  )}
                </button>
              );
            })}
          </div>

          {/* Right animated Windows mockup panel */}
          <div className="reel-panel sq-sm">
            <div className="ambient-orb ambient-orb--slate" style={{ width: 220, height: 220, top: "-30px", left: "-20px" }} aria-hidden="true" />
            <div className="ambient-orb ambient-orb--crimson" style={{ width: 220, height: 220, bottom: "-30px", right: "-20px" }} aria-hidden="true" />
            {/* Floating Liquid Glass voice prompt pill */}
            <div className="relative z-10 flex items-center gap-2.5 self-start max-w-full rounded-full liquid-pill liquid-glass-refract px-3.5 py-2">
              <span className="size-7 rounded-full bg-[var(--ad-crimson)] text-white grid place-items-center flex-none">
                <Mic className="size-3.5" aria-hidden="true" />
              </span>
              <span className="text-[13px] font-medium text-[var(--ink)] truncate">
                “{current.prompt}”
              </span>
            </div>

            {/* Simulated App Window */}
            <AnimatePresence mode="wait">
              <motion.div
                key={current.id}
                initial={{ opacity: 0, y: 12, scale: 0.98 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: -8, scale: 0.98 }}
                transition={{ duration: 0.24, ease: [0.16, 1, 0.3, 1] }}
                className="relative mt-6 rounded-2xl bg-white border border-[var(--line)] shadow-[var(--sh-win)] overflow-hidden"
              >
                <div className="flex items-center justify-between gap-2 px-4 py-2.5 bg-[#f7f7fa] border-b border-[var(--line)]">
                  <div className="flex items-center gap-2">
                    <span className="win-dot win-dot--red" />
                    <span className="win-dot win-dot--amber" />
                    <span className="win-dot win-dot--green" />
                    <span className="ml-2 text-xs font-medium text-[var(--ink)]">
                      {current.appName}
                    </span>
                  </div>
                  <span className="rounded-full bg-white border border-[var(--line)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--muted)]">
                    {current.mode}
                  </span>
                </div>

                <div className="p-5 sm:p-6 space-y-5">
                  <div className="space-y-2.5">
                    {current.steps.map((step, i) => (
                      <div
                        key={step}
                        className="flex items-center gap-2.5 text-[13px] text-[var(--ink-2)]"
                      >
                        <CheckCircle2
                          className={`size-4 flex-none ${
                            i === current.steps.length - 1
                              ? "text-[var(--ad-crimson)]"
                              : "text-[var(--ad-success)]"
                          }`}
                        />
                        <span>{step}</span>
                      </div>
                    ))}
                  </div>

                  <div className="rounded-xl border border-[rgba(200,16,46,0.18)] bg-[var(--ad-crimson-wash)] p-4">
                    <div className="flex items-center gap-2 text-xs font-semibold text-[var(--ad-crimson-text)]">
                      <span className="size-5 rounded-md bg-[var(--ad-crimson)] text-white grid place-items-center p-0.5">
                        <AgentMark state="done" />
                      </span>
                      {current.resultTitle}
                    </div>
                    <p className="mt-2 text-[13.5px] leading-relaxed text-[var(--ink)] m-0">
                      {current.resultBody}
                    </p>
                  </div>
                </div>

                {/* Animated flying AgentMark cursor with crimson click-ripple */}
                <div
                  key={`cursor-${current.id}`}
                  className="reel-agent-cursor"
                  aria-hidden="true"
                >
                  <div className="size-10 rounded-[13px] bg-[var(--ad-crimson)] text-white grid place-items-center p-2 shadow-[var(--sh-crimson)] border border-white/50">
                    <AgentMark state="working" />
                  </div>
                </div>
              </motion.div>
            </AnimatePresence>

            <div className="mt-5 flex items-center justify-between text-xs text-[var(--muted)]">
              <span>Ejemplo ilustrativo del flujo actual</span>
              <span className="font-mono">Ctrl+Shift+Espacio</span>
            </div>
          </div>
        </div>
      </div>
    </FrameBand>
  );
}
