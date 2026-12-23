// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { ArrowUpRight, Plus } from "lucide-react";
import { FrameBand } from "@/components/frame-rail";
import { Reveal } from "@/components/reveal";
import { FAQ_ITEMS, REPO_URL } from "@/data/landing-content";

export function FaqSection() {
  const [openSet, setOpenSet] = useState<number[]>([0]);

  const toggle = (idx: number) => {
    setOpenSet((prev) =>
      prev.includes(idx) ? prev.filter((i) => i !== idx) : [...prev, idx]
    );
  };

  return (
    <FrameBand id="faq">
      <div className="py-[104px] px-6 max-w-[1140px] mx-auto grid lg:grid-cols-[0.72fr_1.28fr] gap-12 items-start">
        <Reveal className="lg:sticky lg:top-28">
          <h2 className="section-title" style={{ textAlign: "left" }}>
            Preguntas frecuentes
          </h2>
          <p className="mt-4 text-[15.5px] leading-relaxed text-[var(--muted)] m-0">
            ¿Te queda alguna duda sobre cómo funciona o sus límites actuales?
          </p>
          <a
            href={`${REPO_URL}/issues`}
            target="_blank"
            rel="noreferrer"
            className="mt-4 inline-flex items-center gap-1.5 text-[14.5px] font-medium text-[var(--ink)] underline underline-offset-4 decoration-[var(--line-2)] hover:decoration-[var(--ad-crimson)]"
          >
            Abrir un issue en GitHub
            <ArrowUpRight className="size-4" aria-hidden="true" />
          </a>
        </Reveal>

        <div className="border-t border-[var(--line)]">
          {FAQ_ITEMS.map((item, idx) => {
            const isOpen = openSet.includes(idx);
            return (
              <div key={item.q} className="border-b border-[var(--line)]">
                <button
                  type="button"
                  aria-expanded={isOpen}
                  aria-controls={`faq-panel-${idx}`}
                  onClick={() => toggle(idx)}
                  className="w-full py-5 flex items-center justify-between gap-4 text-left cursor-pointer bg-transparent border-0"
                >
                  <span className="text-[17px] font-medium tracking-tight text-[var(--ink)]">
                    {item.q}
                  </span>
                  <span
                    className={`size-8 rounded-lg border flex-none grid place-items-center transition-colors ${
                      isOpen
                        ? "bg-[var(--ad-crimson-wash)] border-[rgba(200,16,46,0.22)] text-[var(--ad-crimson)]"
                        : "bg-white border-[var(--line)] text-[var(--ink-2)]"
                    }`}
                  >
                    <motion.span
                      animate={{ rotate: isOpen ? 45 : 0 }}
                      transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
                      className="grid place-items-center"
                    >
                      <Plus className="size-4" aria-hidden="true" />
                    </motion.span>
                  </span>
                </button>
                <AnimatePresence initial={false}>
                  {isOpen && (
                    <motion.div
                      id={`faq-panel-${idx}`}
                      initial={{ opacity: 0, height: 0 }}
                      animate={{ opacity: 1, height: "auto" }}
                      exit={{ opacity: 0, height: 0 }}
                      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
                      className="overflow-hidden"
                    >
                      <div className="pb-6 pr-12 text-[15px] leading-relaxed text-[var(--muted)]">
                        {item.a}
                      </div>
                    </motion.div>
                  )}
                </AnimatePresence>
              </div>
            );
          })}
        </div>
      </div>
    </FrameBand>
  );
}
