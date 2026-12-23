// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { motion, AnimatePresence } from "motion/react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import storyManos from "@/assets/stories/story-manos.jpg";
import storyPrivacidad from "@/assets/stories/story-privacidad.jpg";
import storyEnfoque from "@/assets/stories/story-enfoque.jpg";
import storySeguridad from "@/assets/stories/story-seguridad.jpg";
import storyModelos from "@/assets/stories/story-modelos.jpg";
import { AgentMark } from "@/components/agent-mark";
import { STORIES } from "@/data/landing-content";

const STORY_IMAGES: Record<string, string> = {
  manos: storyManos,
  privacidad: storyPrivacidad,
  enfoque: storyEnfoque,
  seguridad: storySeguridad,
  modelos: storyModelos,
};

export function StoriesCarousel() {
  const [index, setIndex] = useState(2);
  const [moving, setMoving] = useState(false);
  const count = STORIES.length;
  const wrap = (n: number) => ((n % count) + count) % count;
  const goTo = (nextIdx: number) => {
    setMoving(true);
    setIndex(wrap(nextIdx));
    window.setTimeout(() => setMoving(false), 260);
  };

  const active = STORIES[index];
  const prev1 = STORIES[wrap(index - 1)];
  const prev2 = STORIES[wrap(index - 2)];
  const next1 = STORIES[wrap(index + 1)];
  const next2 = STORIES[wrap(index + 2)];

  return (
    <section id="accessibility" className="stories-band">
      <div className="section-head">
        <h2 className="section-title">
          Hecho para que usar Windows sea más humano
        </h2>
        <p className="section-lead" style={{ color: "#2d303c" }}>
          Ratón y teclado no son la única manera de trabajar. Dicta lo que
          necesitas, revisa el plan y decide qué ocurre en cada paso.
        </p>
      </div>

      <div className={`st-stage ${moving ? "is-moving" : ""}`}>
        {/* Left far photo pill + small liquid bridge */}
        <button
          type="button"
          className="st-side st-side--far"
          aria-label={`Ver escenario: ${prev2.title}`}
          onClick={() => goTo(index - 2)}
        >
          <img
            src={STORY_IMAGES[prev2.id]}
            alt={prev2.eyebrow}
            className="st-side-inner object-cover object-center"
            loading="lazy"
          />
        </button>
        <span className="st-bridge st-bridge--sm" aria-hidden="true" />

        {/* Left near photo pill + liquid bridge */}
        <button
          type="button"
          className="st-side st-side--near"
          aria-label={`Ver escenario: ${prev1.title}`}
          onClick={() => goTo(index - 1)}
        >
          <img
            src={STORY_IMAGES[prev1.id]}
            alt={prev1.eyebrow}
            className="st-side-inner object-cover object-center"
            loading="lazy"
          />
        </button>
        <span className="st-bridge" aria-hidden="true" />

        {/* Center active story card */}
        <div className="st-card-active">
          <AnimatePresence mode="wait">
            <motion.div
              key={active.id}
              initial={{ opacity: 0, x: 10 }}
              animate={{ opacity: 1, x: 0 }}
              exit={{ opacity: 0, x: -10 }}
              transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
              className="p-8 sm:p-10 flex flex-col justify-between gap-6"
            >
              <div>
                <span className="text-xs font-semibold uppercase tracking-wider text-[var(--ad-crimson-text)]">
                  {active.eyebrow}
                </span>
                <h3 className="mt-3 text-[28px] sm:text-[31px] font-medium leading-[1.08] tracking-[-0.028em] text-[var(--ink)]">
                  {active.title}
                </h3>
                <p className="mt-3 text-[15px] leading-relaxed text-[var(--muted)] m-0">
                  {active.body}
                </p>
              </div>

              <blockquote className="st-quote m-0 pt-2 border-t border-[var(--line)]">
                {active.quote}
              </blockquote>

              <div className="flex flex-wrap gap-2">
                {active.chips.map((chip) => (
                  <span
                    key={chip}
                    className="rounded-full bg-[#f4f4f6] border border-[var(--line)] px-3 py-1 text-xs font-medium text-[var(--ink-2)]"
                  >
                    {chip}
                  </span>
                ))}
              </div>
            </motion.div>
          </AnimatePresence>

          {/* Right editorial photo panel with dark frosted Liquid Glass overlay */}
          <AnimatePresence mode="wait">
            <motion.div
              key={active.id}
              initial={{ opacity: 0.65, scale: 0.99 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0.65, scale: 0.99 }}
              transition={{ duration: 0.26, ease: [0.22, 1, 0.36, 1] }}
              className="relative rounded-[28px] overflow-hidden min-h-[340px] flex flex-col justify-between p-4"
            >
              <img
                src={STORY_IMAGES[active.id]}
                alt={active.title}
                className="absolute inset-0 size-full object-cover object-top"
              />
              <div
                aria-hidden="true"
                className="absolute inset-0"
                style={{
                  background:
                    "linear-gradient(180deg, rgba(17,16,21,0.18) 0%, rgba(17,16,21,0) 34%, rgba(17,16,21,0.52) 100%)",
                }}
              />

              <div className="relative z-10 flex items-center justify-between">
                <span
                  className="rounded-full px-3 py-1 text-xs font-medium text-white"
                  style={{
                    background: "rgba(18, 18, 22, 0.48)",
                    backdropFilter: "blur(16px) saturate(1.6)",
                    boxShadow:
                      "inset 0 1px rgba(255,255,255,0.32), inset 0 0 0 1px rgba(255,255,255,0.16)",
                  }}
                >
                  {active.metric}
                </span>
                <span
                  className="size-9 rounded-xl grid place-items-center p-2 text-white"
                  style={{
                    background: "rgba(18, 18, 22, 0.48)",
                    backdropFilter: "blur(16px) saturate(1.6)",
                    boxShadow:
                      "inset 0 1px rgba(255,255,255,0.32), inset 0 0 0 1px rgba(255,255,255,0.16)",
                  }}
                >
                  <AgentMark state="working" />
                </span>
              </div>

              <div
                className="relative z-10 rounded-[18px] p-4 text-white"
                style={{
                  background: "rgba(18, 18, 22, 0.56)",
                  backdropFilter: "blur(20px) saturate(1.6)",
                  WebkitBackdropFilter: "blur(20px) saturate(1.6)",
                  boxShadow:
                    "inset 0 1px rgba(255,255,255,0.34), inset 0 0 0 1px rgba(255,255,255,0.14), 0 12px 28px -10px rgba(0,0,0,0.4)",
                }}
              >
                <div className="text-[10.5px] uppercase tracking-wider text-white/75 font-semibold">
                  {active.principleLabel}
                </div>
                <div className="mt-1 text-[15.5px] font-medium leading-snug">
                  {active.principleText}
                </div>
                <p className="mt-1.5 mb-0 text-[12px] leading-relaxed text-white/80">
                  {active.detailLine}
                </p>
              </div>
            </motion.div>
          </AnimatePresence>
        </div>

        {/* Right liquid bridge + near photo pill */}
        <span className="st-bridge" aria-hidden="true" />
        <button
          type="button"
          className="st-side st-side--near"
          aria-label={`Ver escenario: ${next1.title}`}
          onClick={() => goTo(index + 1)}
        >
          <img
            src={STORY_IMAGES[next1.id]}
            alt={next1.eyebrow}
            className="st-side-inner object-cover object-center"
            loading="lazy"
          />
        </button>

        {/* Right small liquid bridge + far photo pill */}
        <span className="st-bridge st-bridge--sm" aria-hidden="true" />
        <button
          type="button"
          className="st-side st-side--far"
          aria-label={`Ver escenario: ${next2.title}`}
          onClick={() => goTo(index + 2)}
        >
          <img
            src={STORY_IMAGES[next2.id]}
            alt={next2.eyebrow}
            className="st-side-inner object-cover object-center"
            loading="lazy"
          />
        </button>
      </div>

      {/* Carousel controls & pagination dots */}
      <div className="mt-10 flex items-center justify-center gap-4">
        <button
          type="button"
          aria-label="Escenario anterior"
          onClick={() => goTo(index - 1)}
          className="size-10 rounded-full liquid-pill grid place-items-center text-[var(--ink)] hover:bg-white cursor-pointer"
        >
          <ChevronLeft className="size-4" />
        </button>

        <div className="flex items-center gap-2" role="tablist" aria-label="Selector de escenarios">
          {STORIES.map((story, idx) => (
            <button
              key={story.id}
              type="button"
              role="tab"
              aria-selected={idx === index}
              aria-label={`Escenario ${idx + 1}: ${story.eyebrow}`}
              onClick={() => goTo(idx)}
              className={`h-2 rounded-full transition-all cursor-pointer border-0 ${
                idx === index
                  ? "w-7 bg-[var(--ink)]"
                  : "w-2 bg-[rgba(17,16,21,0.28)] hover:bg-[rgba(17,16,21,0.48)]"
              }`}
            />
          ))}
        </div>

        <button
          type="button"
          aria-label="Siguiente escenario"
          onClick={() => goTo(index + 1)}
          className="size-10 rounded-full liquid-pill grid place-items-center text-[var(--ink)] hover:bg-white cursor-pointer"
        >
          <ChevronRight className="size-4" />
        </button>
      </div>
    </section>
  );
}
