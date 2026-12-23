// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import {
  AndroidIcon,
  AppleIcon,
  GithubIcon,
  LinuxIcon,
  WindowsIcon,
} from "@/components/icons";
import logoDark from "@/assets/brand/aresdive-logo-dark.svg";
import { REPO_URL, type PlatformId } from "@/data/landing-content";

const COLUMNS = [
  {
    title: "Producto",
    links: [
      { label: "Cómo funciona", href: "#how" },
      { label: "El compañero", href: "#companion" },
      { label: "Casos de uso", href: "#use-cases" },
      { label: "Comparativa", href: "#compare" },
    ],
  },
  {
    title: "Capacidades",
    links: [
      { label: "Whisper local", href: "#install" },
      { label: "Modelos y Ollama", href: "#install" },
      { label: "UI Automation", href: "#how" },
      { label: "Doble Esc", href: "#companion" },
    ],
  },
  {
    title: "Proyecto",
    links: [
      { label: "Código abierto", href: "#open-source" },
      { label: "Modelo de amenazas", href: `${REPO_URL}/blob/main/docs/threat-model.md`, ext: true },
      { label: "FAQ", href: "#faq" },
      { label: "Instalar", href: "#install" },
    ],
  },
  {
    title: "Repositorio",
    links: [
      { label: "GitHub", href: REPO_URL, ext: true },
      { label: "Issues", href: `${REPO_URL}/issues`, ext: true },
      { label: "README", href: `${REPO_URL}#readme`, ext: true },
    ],
  },
] as const;

export function Footer({
  onSelectPlatform,
}: {
  onSelectPlatform: (id: PlatformId) => void;
}) {
  return (
    <footer className="foot-wrap">
      <div className="frame" style={{ borderInlineColor: "transparent" }}>
        <div className="foot-card sq">
          <div className="grid lg:grid-cols-[1.1fr_1.6fr] gap-12 pb-12 border-b border-[var(--night-line)]">
            <div className="max-w-sm">
              <a href="#top" aria-label="Volver arriba">
                <img src={logoDark} alt="AresDive" className="h-8 w-auto" />
              </a>
              <p className="mt-5 text-[24px] font-medium leading-tight tracking-[-0.025em] text-[var(--night-ink)] m-0">
                Habla. Él actúa.
                <span className="block text-[var(--night-ink-2)]">
                  Tú mantienes el control.
                </span>
              </p>
              <div className="mt-6">
                <a
                  href={REPO_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-2 rounded-full bg-white/10 hover:bg-white/18 border border-white/14 px-4 py-2 text-xs font-medium text-white no-underline transition-colors"
                >
                  <GithubIcon className="size-3.5" />
                  Naiker12/AresDive
                </a>
              </div>
            </div>

            <div className="grid grid-cols-2 sm:grid-cols-4 gap-8">
              {COLUMNS.map((col) => (
                <div key={col.title}>
                  <div className="text-xs font-semibold uppercase tracking-wider text-white/50 mb-4">
                    {col.title}
                  </div>
                  <ul className="space-y-2.5 list-none p-0 m-0">
                    {col.links.map((link) => (
                      <li key={link.label}>
                        <a
                          href={link.href}
                          {...("ext" in link && link.ext
                            ? { target: "_blank", rel: "noreferrer" }
                            : {})}
                          className="text-[14px] text-[var(--night-ink-2)] hover:text-white no-underline transition-colors"
                        >
                          {link.label}
                        </a>
                      </li>
                    ))}
                  </ul>
                </div>
              ))}
            </div>
          </div>

          <div className="pt-7 pb-6 border-b border-[var(--night-line)] flex flex-wrap items-center justify-between gap-4">
            <span className="text-xs font-semibold uppercase tracking-wider text-white/50">
              Plataformas
            </span>
            <div className="flex flex-wrap items-center gap-2.5">
              {(
                [
                  { id: "windows", label: "Windows 10/11", status: "Hoy", Icon: WindowsIcon, active: true },
                  { id: "macos", label: "macOS", status: "Próximamente", Icon: AppleIcon, active: false },
                  { id: "linux", label: "Linux", status: "Próximamente", Icon: LinuxIcon, active: false },
                  { id: "android", label: "Android", status: "Próximamente", Icon: AndroidIcon, active: false },
                ] as const
              ).map(({ id, label, status, Icon, active }) => (
                <a
                  key={id}
                  href="#install"
                  onClick={() => onSelectPlatform(id)}
                  className={`inline-flex items-center gap-2 rounded-full px-3 py-1.5 text-xs no-underline border transition-colors ${
                    active
                      ? "bg-white/12 border-white/22 text-white font-medium hover:bg-white/20"
                      : "bg-white/[0.04] border-white/10 text-white/65 hover:text-white hover:bg-white/10"
                  }`}
                >
                  <Icon className="size-3.5" />
                  <span>{label}</span>
                  <span className={active ? "text-[#8de281]" : "text-white/45"}>
                    · {status}
                  </span>
                </a>
              ))}
            </div>
          </div>

          <div className="pt-6 flex flex-wrap items-center justify-between gap-4 text-[12.5px] text-white/55">
            <div className="flex flex-wrap items-center gap-4">
              <span>Windows 10 / 11 · WebView2</span>
              <span>·</span>
              <span>Tauri · Rust · React · FastAPI</span>
            </div>
            <div>AresDive · Proyecto en desarrollo</div>
          </div>
        </div>
      </div>
    </footer>
  );
}
