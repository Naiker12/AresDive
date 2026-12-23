// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { motion } from "motion/react";
import { FrameBand } from "@/components/frame-rail";
import { ALL_PROVIDER_MARKS } from "@/components/provider-icons";
import { Reveal } from "@/components/reveal";
import { ALL_PROVIDERS, type ProviderEntry } from "@/data/landing-content";

type FilterKey = "all" | "cloud" | "local" | "voice";

const FILTERS: { key: FilterKey; label: string; count: number }[] = [
  { key: "all", label: "Todos", count: ALL_PROVIDERS.length },
  {
    key: "cloud",
    label: "Nube y APIs",
    count: ALL_PROVIDERS.filter((p) => p.category === "cloud").length,
  },
  {
    key: "local",
    label: "Locales",
    count: ALL_PROVIDERS.filter((p) => p.capabilities.includes("Local")).length,
  },
  {
    key: "voice",
    label: "Voz y TTS",
    count: ALL_PROVIDERS.filter(
      (p) => p.capabilities.includes("Voz") || p.capabilities.includes("TTS")
    ).length,
  },
];

function matches(provider: ProviderEntry, filter: FilterKey) {
  if (filter === "all") return true;
  if (filter === "cloud") return provider.category === "cloud";
  if (filter === "local") return provider.capabilities.includes("Local");
  return (
    provider.capabilities.includes("Voz") ||
    provider.capabilities.includes("TTS")
  );
}

export function ProvidersShowcase() {
  const [filter, setFilter] = useState<FilterKey>("all");
  const visible = ALL_PROVIDERS.filter((p) => matches(p, filter));

  const handleMove = (e: React.MouseEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    e.currentTarget.style.setProperty("--gx", `${e.clientX - rect.left}px`);
    e.currentTarget.style.setProperty("--gy", `${e.clientY - rect.top}px`);
  };

  return (
    <FrameBand id="providers">
      <div className="py-[96px] px-6 max-w-[1220px] mx-auto">
        <Reveal className="section-head">
          <h2 className="section-title">
            Conecta {ALL_PROVIDERS.length} proveedores y motores reales
          </h2>
          <p className="section-lead">
            Catálogo real del cliente AresDive con logos oficiales de SVGL:
            APIs en la nube, servidores locales y voz.
          </p>
        </Reveal>

        {/* Filter pills */}
        <div
          className="mt-9 flex flex-wrap items-center justify-center gap-2"
          role="tablist"
          aria-label="Filtrar proveedores compatibles"
        >
          {FILTERS.map((item) => {
            const active = filter === item.key;
            return (
              <button
                key={item.key}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setFilter(item.key)}
                className={`inline-flex items-center gap-2 px-4 py-2 rounded-full text-[13.5px] font-medium cursor-pointer border-0 transition-all ${
                  active
                    ? "cat-pill-active"
                    : "liquid-pill text-[var(--ink-2)] hover:text-[var(--ink)]"
                }`}
              >
                <span>{item.label}</span>
                <span
                  className={`rounded-full px-2 py-0.5 text-[11px] font-mono leading-none ${
                    active
                      ? "bg-white/18 text-white"
                      : "bg-[#f0f0f5] text-[var(--muted)]"
                  }`}
                >
                  {item.count}
                </span>
              </button>
            );
          })}
        </div>

        {/* Glowing-tip provider SVG grid */}
        <motion.div
          layout
          className="mt-8 grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3"
        >
          {visible.map((provider) => {
            const Mark = ALL_PROVIDER_MARKS[provider.name];
            const isLocal = provider.capabilities.includes("Local");
            return (
              <motion.div
                key={provider.name}
                layout
                initial={{ opacity: 0, scale: 0.96 }}
                animate={{ opacity: 1, scale: 1 }}
                transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
                onMouseMove={handleMove}
                className="provider-card group"
              >
                <div className="flex items-start justify-between gap-2">
                  <span
                    className={`size-9 rounded-xl grid place-items-center flex-none transition-colors border p-1.5 ${
                      isLocal
                        ? "bg-[var(--ad-success-wash)] border-[rgba(27,154,92,0.18)] text-[var(--ad-success)]"
                        : "bg-white border-[var(--line)] text-[var(--ink)] shadow-[0_1px_2px_rgba(17,16,21,0.04)]"
                    }`}
                  >
                    {Mark ? <Mark className="size-5" /> : null}
                  </span>
                  <div className="flex flex-wrap justify-end gap-1">
                    {provider.capabilities.map((cap) => (
                      <span
                        key={cap}
                        className={`rounded-full px-1.5 py-0.5 text-[9.5px] font-semibold leading-none ${
                          cap === "Local"
                            ? "bg-[var(--ad-success-wash)] text-[var(--ad-success)]"
                            : cap === "Voz" || cap === "TTS"
                            ? "bg-[var(--ad-crimson-wash)] text-[var(--ad-crimson-text)]"
                            : "bg-[#f2f2f6] text-[var(--muted)]"
                        }`}
                      >
                        {cap}
                      </span>
                    ))}
                  </div>
                </div>

                <div className="mt-3 text-[13.5px] font-semibold tracking-tight text-[var(--ink)] leading-tight">
                  {provider.name}
                </div>
              </motion.div>
            );
          })}
        </motion.div>

        <p className="mt-6 mb-0 text-center text-[12px] text-[var(--muted)]">
          Lista extraída directamente de{" "}
          <span className="font-mono">packages/protocol/providers.json</span> y{" "}
          <span className="font-mono">Whisper local</span>. Algunos servicios
          requieren región, proyecto o URL propia.
        </p>
      </div>
    </FrameBand>
  );
}
