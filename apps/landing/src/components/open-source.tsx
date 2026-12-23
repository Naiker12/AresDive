// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { ArrowUpRight, Folder } from "lucide-react";
import {
  CodeStackIcon,
  GithubIcon,
  KeyVaultIcon,
  ThreatDocIcon,
} from "@/components/icons";
import { FrameBand } from "@/components/frame-rail";
import { REPO_TREE, REPO_URL } from "@/data/landing-content";

export function OpenSourceSection() {
  return (
    <FrameBand id="open-source">
      <div className="os-section">
        <div className="os-panel sq">
          <div className="grid lg:grid-cols-[0.95fr_1.05fr] gap-10 items-center">
            <div>
              <h2 className="section-title" style={{ textAlign: "left" }}>
                Construido a la vista, con límites claros
              </h2>
              <p className="mt-4 text-[16px] leading-relaxed text-[#32333f] m-0 max-w-md">
                Revisa exactamente cómo se comunican el cliente Tauri, el
                backend Rust y el brain FastAPI. Sin caja negra ni telemetría
                oculta.
              </p>
              <div className="mt-7 flex flex-wrap gap-3">
                <a
                  href={REPO_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="pill-btn pill-btn--primary"
                >
                  <GithubIcon className="size-4" />
                  Ver repositorio
                </a>
                <a
                  href={`${REPO_URL}/blob/main/docs/threat-model.md`}
                  target="_blank"
                  rel="noreferrer"
                  className="pill-btn pill-btn--line"
                >
                  Modelo de amenazas
                  <ArrowUpRight className="size-4" aria-hidden="true" />
                </a>
              </div>
            </div>

            {/* GitHub repository browser mockup inside Liquid Glass bezel */}
            <div className="rounded-[28px] p-2 liquid-glass-bezel">
              <div className="rounded-[21px] bg-white/96 border border-[var(--line)] shadow-sm overflow-hidden">
              <div className="flex items-center justify-between px-4 py-3 bg-[#f6f7fa] border-b border-[var(--line)]">
                <div className="flex items-center gap-2 min-w-0">
                  <span className="win-dot win-dot--red" />
                  <span className="win-dot win-dot--amber" />
                  <span className="win-dot win-dot--green" />
                  <span className="ml-2 font-mono text-xs font-medium text-[var(--ink)] truncate">
                    Naiker12/AresDive
                  </span>
                </div>
                <span className="rounded-full border border-[var(--line-2)] bg-white px-2.5 py-0.5 text-[11px] font-medium text-[var(--muted)]">
                  main
                </span>
              </div>

              <div className="divide-y divide-[var(--line)]">
                {REPO_TREE.map((item) => (
                  <div
                    key={item.path}
                    className="flex items-center justify-between gap-4 px-5 py-3.5 text-[13px] hover:bg-[#fafafa] transition-colors"
                  >
                    <span className="flex items-center gap-2.5 font-mono font-medium text-[var(--ink)]">
                      {item.path.endsWith("/") ? (
                        <Folder className="size-4 text-[var(--ad-crimson)] flex-none" />
                      ) : (
                        <ThreatDocIcon className="size-4 text-[var(--muted)] flex-none" />
                      )}
                      {item.path}
                    </span>
                    <span className="text-xs text-[var(--muted)] text-right hidden sm:inline">
                      {item.desc}
                    </span>
                  </div>
                ))}
              </div>

              {/* Stack composition bar */}
              <div className="px-5 py-4 bg-[#fafafa] border-t border-[var(--line)]">
                <div className="h-2 rounded-full overflow-hidden flex gap-0.5">
                  <div className="bg-[var(--ad-crimson)] flex-[3.4]" />
                  <div className="bg-[#2c3340] flex-[2.8]" />
                  <div className="bg-[#3f6ea8] flex-[2.5]" />
                  <div className="bg-[#c2c8d4] flex-[1]" />
                </div>
                <div className="mt-2.5 flex flex-wrap gap-x-4 gap-y-1 text-[11.5px] text-[var(--muted)]">
                  <span className="inline-flex items-center gap-1.5">
                    <span className="size-2 rounded-full bg-[var(--ad-crimson)]" />
                    React / TypeScript
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <span className="size-2 rounded-full bg-[#2c3340]" />
                    Rust / Tauri
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <span className="size-2 rounded-full bg-[#3f6ea8]" />
                    Python / FastAPI
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <span className="size-2 rounded-full bg-[#c2c8d4]" />
                    Docs &amp; Protocol
                  </span>
                </div>
              </div>
            </div>
            </div>
          </div>

          {/* Bottom 3 upgraded bento cards with bespoke SVG icons */}
          <div className="mt-8 grid md:grid-cols-3 gap-4">
            {[
              {
                icon: CodeStackIcon,
                title: "Lee el código completo",
                desc: "Protocolo, políticas, adaptadores y UI separados por paquetes.",
                href: REPO_URL,
              },
              {
                icon: ThreatDocIcon,
                title: "Modelo de amenazas",
                desc: "Riesgos, exclusiones y por qué los textos de ventana no son confiables.",
                href: `${REPO_URL}/blob/main/docs/threat-model.md`,
              },
              {
                icon: KeyVaultIcon,
                title: "Privacidad local",
                desc: "Claves en Windows, WebSocket con token y soporte Whisper/Ollama.",
                href: `${REPO_URL}#readme`,
              },
            ].map((card) => (
              <a
                key={card.title}
                href={card.href}
                target="_blank"
                rel="noreferrer"
                className="group pro-card p-6 flex flex-col gap-3.5 no-underline"
              >
                <div className="flex items-center justify-between">
                  <span className="pro-icon-well text-[var(--ad-crimson)]">
                    <card.icon className="size-5" />
                  </span>
                  <ArrowUpRight className="size-4 text-[var(--muted)] group-hover:text-[var(--ad-crimson)] transition-colors" />
                </div>
                <div className="text-[16px] font-semibold tracking-tight text-[var(--ink)]">
                  {card.title}
                </div>
                <p className="text-[13.5px] leading-relaxed text-[var(--muted)] m-0">
                  {card.desc}
                </p>
              </a>
            ))}
          </div>
        </div>
      </div>
    </FrameBand>
  );
}
