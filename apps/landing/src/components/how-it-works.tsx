// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { Check } from "lucide-react";
import { GithubIcon } from "@/components/icons";
import { AgentMark } from "@/components/agent-mark";
import { FrameBand } from "@/components/frame-rail";
import { HOW_STEPS, REPO_URL } from "@/data/landing-content";

export function HowItWorks() {
  const [active, setActive] = useState(1);

  return (
    <FrameBand id="how">
      <div className="how-section">
        <div className="section-head">
          <h2 className="section-title">
            De tu voz a una acción, en cuatro pasos claros
          </h2>
          <p className="section-lead">
            Hablas por la barra flotante, AresDive observa los controles de la
            ventana seleccionada, propone comandos y espera tu confirmación.
          </p>
          <div className="mt-7">
            <a
              href={REPO_URL}
              target="_blank"
              rel="noreferrer"
              className="pill-btn pill-btn--primary"
            >
              <GithubIcon className="size-4" />
              Explorar arquitectura en GitHub
            </a>
          </div>
        </div>

        <div className="how-panel sq">
          <div className="how-grid">
            {HOW_STEPS.map((step, idx) => {
              const isActive = idx === active;
              return (
                <button
                  key={step.id}
                  id={`sb-${idx}`}
                  type="button"
                  data-active={isActive}
                  aria-expanded={isActive}
                  onClick={() => setActive(idx)}
                  className="step-card"
                >
                  <div
                    className="step-halo"
                    style={{ background: step.halo }}
                    aria-hidden="true"
                  />

                  <div className="relative z-10 flex flex-col h-full w-full">
                    <div className="flex items-center justify-between gap-2 mb-3">
                      <span className="font-mono text-[11px] font-medium text-[var(--muted)]">
                        0{idx + 1}
                      </span>
                      <span className="inline-flex items-center gap-1.5 rounded-full bg-[#f4f4f6] px-2.5 py-0.5 text-[11px] font-medium text-[var(--ink-2)]">
                        {step.badge}
                      </span>
                    </div>

                    <h3 className="step-title">{step.title}</h3>
                    <p className="step-desc">{isActive ? step.detail : step.short}</p>

                    {isActive ? (
                      <div className="mt-6 flex flex-col gap-4 flex-1 justify-between">
                        <ul className="space-y-2.5 text-sm text-[var(--ink-2)] list-none p-0 m-0">
                          {step.bullets.map((bullet) => (
                            <li key={bullet} className="flex items-start gap-2.5">
                              <span className="mt-0.5 size-5 rounded-full bg-[var(--ad-crimson-wash)] text-[var(--ad-crimson)] grid place-items-center flex-none">
                                <Check className="size-3" />
                              </span>
                              <span>{bullet}</span>
                            </li>
                          ))}
                        </ul>

                        <div className="rounded-2xl border border-[var(--line)] bg-[#fbfbfc] p-3.5 shadow-xs space-y-2">
                          <div className="flex items-center justify-between pb-2 border-b border-[var(--line)] text-xs">
                            <span className="inline-flex items-center gap-2 font-semibold text-[var(--ink)]">
                              <span className="size-5 rounded-md bg-[var(--ad-crimson)] text-white grid place-items-center p-0.5">
                                <AgentMark state={step.state} />
                              </span>
                              Estado · {step.badge}
                            </span>
                            <span className="font-mono text-[10.5px] text-[var(--muted)]">
                              Windows
                            </span>
                          </div>
                          {step.previewRows.map((row) => (
                            <div
                              key={row.label}
                              className="flex items-center justify-between gap-2 text-xs py-1"
                            >
                              <div className="min-w-0">
                                <div className="font-medium text-[var(--ink)] truncate">
                                  {row.label}
                                </div>
                                <div className="text-[11px] text-[var(--muted)] truncate">
                                  {row.meta}
                                </div>
                              </div>
                              <span className="rounded-full border border-[rgba(200,16,46,0.2)] bg-[var(--ad-crimson-wash)] px-2.5 py-0.5 text-[10.5px] font-semibold text-[var(--ad-crimson-text)] flex-none">
                                {row.pill}
                              </span>
                            </div>
                          ))}
                        </div>
                      </div>
                    ) : (
                      <div className="mt-auto pt-8 flex items-end justify-between">
                        <div className="size-12 rounded-2xl bg-[var(--ink)] text-white grid place-items-center p-2.5 shadow-sm">
                          <AgentMark state={step.state} />
                        </div>
                      </div>
                    )}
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
