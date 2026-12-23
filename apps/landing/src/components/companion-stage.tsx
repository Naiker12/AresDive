// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { AgentMark } from "@/components/agent-mark";
import { FrameBand } from "@/components/frame-rail";
import { Reveal } from "@/components/reveal";
import { COMPANION_STATES } from "@/data/landing-content";
import { spring } from "@/motion/tokens";

export function CompanionStage() {
  const [selected, setSelected] = useState(1);
  const current = COMPANION_STATES[selected];

  return (
    <FrameBand id="companion">
      <div className="companion-section">
        <Reveal className="section-head">
          <h2 className="section-title">Sabe siempre qué está haciendo</h2>
          <p className="section-lead">
            La marca de AresDive cambia de forma y color según el estado real
            de la tarea: escucha, interpreta, trabaja, pide confirmación o se
            detiene al instante.
          </p>
        </Reveal>

        <div className="companion-grid">
          {/* Interactive animated square stage */}
          <div
            className="drop-stage sq"
            data-state={current.id}
            aria-live="polite"
          >
            <div className="ambient-orb ambient-orb--slate" style={{ width: 220, height: 220, top: "8%", left: "6%" }} aria-hidden="true" />
            <div className="ambient-orb ambient-orb--crimson" style={{ width: 240, height: 240, bottom: "6%", right: "6%" }} aria-hidden="true" />
            <div className="stage-ring" aria-hidden="true" />
            <div className="stage-ring" aria-hidden="true" />
            <div className="stage-ring" aria-hidden="true" />

            <AnimatePresence mode="wait">
              <motion.div
                key={current.id}
                className="stage-core"
                initial={{ opacity: 0.6, scale: 0.88 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0.5, scale: 0.92 }}
                transition={spring.snappy}
              >
                <AgentMark state={current.id} />
              </motion.div>
            </AnimatePresence>

            <div className="absolute bottom-7 inset-x-7 flex justify-center">
              <AnimatePresence mode="wait">
                <motion.div
                  key={current.id}
                  initial={{ opacity: 0, y: 8 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -6 }}
                  transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
                  className="max-w-sm rounded-2xl liquid-glass-card liquid-glass-refract px-4 py-3 text-center"
                >
                  <div className="flex items-center justify-center gap-2 text-xs font-semibold uppercase tracking-wider text-[var(--muted)]">
                    {current.id === "listening" && (
                      <span className="ad-eq-bars" aria-hidden="true">
                        <span /><span /><span /><span /><span />
                      </span>
                    )}
                    <span>{current.label}</span>
                  </div>
                  <p className="mt-1 text-[13px] leading-snug text-[var(--ink-2)] m-0">
                    {current.note}
                  </p>
                </motion.div>
              </AnimatePresence>
            </div>
          </div>

          {/* Interactive states list */}
          <div className="state-list" role="tablist" aria-label="Estados de AresDive">
            {COMPANION_STATES.map((item, idx) => {
              const isActive = idx === selected;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="tab"
                  aria-selected={isActive}
                  data-active={isActive}
                  onClick={() => setSelected(idx)}
                  className="state-btn"
                >
                  <div
                    className="state-icon-box"
                    style={
                      isActive
                        ? {
                            background: item.tone,
                            color: "#ffffff",
                            borderColor: "transparent",
                          }
                        : undefined
                    }
                  >
                    <AgentMark state={item.id} />
                  </div>
                  <div className="min-w-0">
                    <div className="text-[15px] font-medium text-[var(--ink)] leading-tight">
                      {item.label}
                    </div>
                    <div className="mt-0.5 text-[13px] text-[var(--muted)] truncate">
                      {item.desc}
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </FrameBand>
  );
}
