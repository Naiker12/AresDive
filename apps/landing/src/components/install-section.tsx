// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { ArrowUpRight, Check, Clock, Copy, Download, Terminal } from "lucide-react";
import { motion, AnimatePresence } from "motion/react";
import windowsSvgl from "@/assets/svgl/windows.svg";
import appleSvgl from "@/assets/svgl/apple.svg";
import linuxSvgl from "@/assets/svgl/linux.svg";
import androidSvgl from "@/assets/svgl/android.svg";
import androidForeground from "@/assets/brand/aresdive-android-foreground.svg";
import { AgentMark } from "@/components/agent-mark";
import {
  AndroidIcon,
  AppleIcon,
  CpuLocalIcon,
  GithubIcon,
  LinuxIcon,
  WindowsIcon,
} from "@/components/icons";
import { FrameBand } from "@/components/frame-rail";
import {
  CMD_BRAIN,
  CMD_CLONE,
  CMD_WINDOWS,
  PLATFORMS,
  REPO_URL,
  WINDOWS_DOWNLOAD_URL,
  WINDOWS_RELEASES_URL,
  type PlatformId,
} from "@/data/landing-content";

const PLATFORM_ICONS: Record<PlatformId, React.ComponentType<{ className?: string }>> = {
  windows: WindowsIcon,
  macos: AppleIcon,
  linux: LinuxIcon,
  android: AndroidIcon,
};

const PLATFORM_SVGL: Record<PlatformId, string> = {
  windows: windowsSvgl,
  macos: appleSvgl,
  linux: linuxSvgl,
  android: androidSvgl,
};

type CliTab = "clone" | "brain" | "client";

const CLI_TABS: { id: CliTab; label: string; shell: string; code: string }[] = [
  { id: "clone", label: "1. Clonar", shell: "PowerShell · Repositorio", code: CMD_CLONE },
  { id: "brain", label: "2. Brain", shell: "PowerShell · Brain local (127.0.0.1:8765)", code: CMD_BRAIN },
  { id: "client", label: "3. Cliente", shell: "PowerShell · Cliente Windows (Tauri)", code: CMD_WINDOWS },
];

function CommandTerminal() {
  const [tab, setTab] = useState<CliTab>("brain");
  const [copied, setCopied] = useState(false);
  const current = CLI_TABS.find((t) => t.id === tab) ?? CLI_TABS[1];

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(current.code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      setCopied(false);
    }
  };

  return (
    <div className="rounded-2xl bg-[#111015] text-[#f5f5f7] overflow-hidden border border-white/10 shadow-sm flex flex-col">
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 bg-white/[0.04] border-b border-white/10">
        <div className="flex items-center gap-1" role="tablist" aria-label="Pasos de instalación por comando">
          {CLI_TABS.map((item) => {
            const active = item.id === tab;
            return (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => {
                  setTab(item.id);
                  setCopied(false);
                }}
                className={`px-2.5 py-1 rounded-lg text-[11.5px] font-medium cursor-pointer border-0 transition-colors ${
                  active
                    ? "bg-white/16 text-white"
                    : "bg-transparent text-white/55 hover:text-white/85"
                }`}
              >
                {item.label}
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={handleCopy}
          aria-label={`Copiar comandos de ${current.label}`}
          className="inline-flex items-center gap-1.5 rounded-lg bg-white/10 hover:bg-white/20 px-2.5 py-1 text-[11px] font-medium text-white cursor-pointer border-0 transition-colors"
        >
          {copied ? (
            <>
              <Check className="size-3 text-[#6ccb5f]" />
              Copiado
            </>
          ) : (
            <>
              <Copy className="size-3" />
              Copiar
            </>
          )}
        </button>
      </div>

      <div className="px-4 pt-3 pb-1 text-[10.5px] font-mono text-white/45">
        {current.shell}
      </div>
      <div className="px-4 pb-4 pt-1 overflow-x-auto min-h-[112px]">
        <pre className="m-0 font-mono text-[12.5px] leading-relaxed whitespace-pre text-[#ececf1]">
          {current.code}
        </pre>
      </div>
    </div>
  );
}

export function InstallSection({
  selectedPlatform,
  onSelectPlatform,
}: {
  selectedPlatform: PlatformId;
  onSelectPlatform: (id: PlatformId) => void;
}) {
  const active =
    PLATFORMS.find((p) => p.id === selectedPlatform) ?? PLATFORMS[0];
  const ActiveIcon = PLATFORM_ICONS[active.id];
  const hasInstaller = Boolean(WINDOWS_DOWNLOAD_URL.trim());

  return (
    <FrameBand id="install" noLine dots={false}>
      <div className="install-section">
        <div className="max-w-[1140px] mx-auto">
          <div className="flex flex-col items-center text-center">
            <div className="size-16 rounded-[20px] bg-[var(--ad-crimson)] text-white grid place-items-center p-3 shadow-[var(--sh-crimson)] mb-6">
              <AgentMark state="done" />
            </div>
            <h2 className="section-title">
              Elige tu plataforma. Empieza hoy en Windows.
            </h2>
            <p className="section-lead">
              Windows ya está en desarrollo funcional. macOS, Linux y Android
              figuran como próximos lanzamientos desde este mismo selector.
            </p>
          </div>

          {/* Segmented Platform Selector (Liquid Glass) */}
          <div className="mt-10 flex justify-center">
            <div
              role="tablist"
              aria-label="Seleccionar plataforma de descarga"
              className="inline-flex flex-wrap justify-center gap-1.5 p-1.5 rounded-[22px] sm:rounded-full liquid-pill liquid-glass-refract"
            >
              {PLATFORMS.map((platform) => {
                const Icon = PLATFORM_ICONS[platform.id];
                const isSelected = platform.id === active.id;
                const isAvailable = platform.status === "available";
                return (
                  <button
                    key={platform.id}
                    id={`platform-tab-${platform.id}`}
                    type="button"
                    role="tab"
                    aria-selected={isSelected}
                    aria-controls={`platform-panel-${platform.id}`}
                    onClick={() => onSelectPlatform(platform.id)}
                    className={`relative inline-flex items-center gap-2 px-4 py-2.5 rounded-full text-[13.5px] font-medium cursor-pointer border-0 transition-all ${
                      isSelected
                        ? "cat-pill-active"
                        : "bg-transparent text-[var(--ink-2)] hover:bg-white/60 hover:text-[var(--ink)]"
                    }`}
                  >
                    <Icon className="size-4 flex-none" />
                    <span>{platform.shortName}</span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10.5px] font-semibold leading-none ${
                        isAvailable
                          ? isSelected
                            ? "bg-[#6ccb5f]/22 text-[#8de281]"
                            : "bg-[var(--ad-success-wash)] text-[var(--ad-success)]"
                          : isSelected
                          ? "bg-white/15 text-white/80"
                          : "bg-[#f1f1f5] text-[var(--muted)]"
                      }`}
                    >
                      {isAvailable ? "Hoy" : "Pronto"}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Selected Platform Panel */}
          <div className="mt-8">
            <AnimatePresence mode="wait">
              {active.status === "available" ? (
                <motion.div
                  key="windows"
                  id="platform-panel-windows"
                  role="tabpanel"
                  aria-labelledby="platform-tab-windows"
                  initial={{ opacity: 0, y: 10 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8 }}
                  transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
                  className="grid lg:grid-cols-[0.88fr_1.12fr] gap-5"
                >
                  {/* Left card: Installer download button (ready for future release URL) */}
                  <div className="pro-card p-6 sm:p-7 flex flex-col justify-between gap-6">
                    <div>
                      <div className="flex items-center justify-between gap-3">
                        <span className="pro-icon-well text-[var(--ad-crimson)]">
                          <WindowsIcon className="size-5" />
                        </span>
                        <span className="inline-flex items-center gap-1.5 rounded-full bg-[var(--ad-warning-wash)] border border-[rgba(217,155,0,0.28)] px-3 py-1 text-[11px] font-semibold text-[#8f5e00]">
                          <Clock className="size-3" aria-hidden="true" />
                          {hasInstaller ? "Disponible" : "Instalador pronto"}
                        </span>
                      </div>

                      <h3 className="mt-5 m-0 text-[22px] font-semibold tracking-tight text-[var(--ink)]">
                        Descargar para Windows
                      </h3>
                      <p className="mt-2 m-0 text-[14px] leading-relaxed text-[var(--muted)]">
                        Instalador directo (.exe / .msi) para Windows 10 y 11
                        con WebView2.{" "}
                        {hasInstaller
                          ? "Descarga la compilación más reciente."
                          : "Aún no está publicado; mientras tanto puedes iniciarlo por comando."}
                      </p>
                    </div>

                    <div className="space-y-3">
                      {hasInstaller ? (
                        <a
                          href={WINDOWS_DOWNLOAD_URL}
                          className="pill-btn pill-btn--primary pill-btn--lg w-full"
                        >
                          <Download className="size-4" aria-hidden="true" />
                          Descargar AresDive.exe
                        </a>
                      ) : (
                        <button
                          type="button"
                          disabled
                          title="El instalador .exe / .msi se habilitará al publicar la primera release"
                          className="pill-btn pill-btn--lg w-full bg-[#e9e9ef] text-[var(--muted)] border border-[var(--line)] cursor-not-allowed"
                        >
                          <Download className="size-4" aria-hidden="true" />
                          Descargar AresDive.exe · Próximamente
                        </button>
                      )}

                      <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] text-[var(--muted)]">
                        <span>Windows 10/11 · 64 bits · SHA-256</span>
                        <a
                          href={WINDOWS_RELEASES_URL}
                          target="_blank"
                          rel="noreferrer"
                          className="inline-flex items-center gap-1 font-medium text-[var(--ink)] hover:text-[var(--ad-crimson)] no-underline"
                        >
                          Ver releases
                          <ArrowUpRight className="size-3.5" aria-hidden="true" />
                        </a>
                      </div>
                      <p className="m-0 text-[11px] leading-relaxed text-[var(--muted)]">
                        Nota: al ser un instalador nuevo sin firma digital, Windows SmartScreen
                        puede mostrar un aviso inicial (<em>Más información → Ejecutar de todas formas</em>).
                      </p>
                    </div>
                  </div>

                  {/* Right card: Install via command (tabbed PowerShell terminal) */}
                  <div className="pro-card p-6 sm:p-7 flex flex-col gap-4">
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex items-center gap-3.5">
                        <span
                          className="pro-icon-well text-[var(--ink)]"
                          style={{
                            background:
                              "linear-gradient(180deg, #f6f7fa 0%, #eaedf3 100%)",
                            borderColor: "rgba(17,16,21,0.12)",
                          }}
                        >
                          <Terminal className="size-4" aria-hidden="true" />
                        </span>
                        <div>
                          <h3 className="m-0 text-[18px] font-semibold tracking-tight text-[var(--ink)]">
                            Instalar por comando
                          </h3>
                          <p className="m-0 text-xs text-[var(--muted)]">
                            Requiere Python 3.12+, Node.js, Rust y WebView2
                          </p>
                        </div>
                      </div>
                      <span className="rounded-full bg-[var(--ad-success-wash)] px-2.5 py-1 text-[11px] font-semibold text-[var(--ad-success)] flex-none">
                        Disponible hoy
                      </span>
                    </div>

                    <CommandTerminal />

                    <p className="m-0 text-[12px] text-[var(--muted)]">
                      Usa el mismo <span className="font-mono">ARESDIVE_TOKEN</span>{" "}
                      en el Brain y en el cliente Windows. Cuando publiquemos la
                      release, añadiremos un comando rápido de una sola línea.
                    </p>
                  </div>

                  {/* Bottom row: Optional Whisper / Ollama card */}
                  <div className="lg:col-span-2 pro-card p-6 sm:p-7 flex flex-col md:flex-row md:items-center justify-between gap-6">
                    <div className="flex items-start gap-4 max-w-2xl">
                      <span
                        className="pro-icon-well text-[var(--ad-success)] flex-none"
                        style={{
                          background:
                            "linear-gradient(180deg, #f2fbf5 0%, #dff5e8 100%)",
                          borderColor: "rgba(27,154,92,0.22)",
                        }}
                      >
                        <CpuLocalIcon className="size-5" />
                      </span>
                      <div>
                        <h3 className="m-0 text-[17px] font-semibold text-[var(--ink)]">
                          Whisper local y Ollama opcionales
                        </h3>
                        <p className="mt-1.5 m-0 text-[14px] leading-relaxed text-[var(--muted)]">
                          Desde <strong>Voz y audio → Reconocimiento de voz</strong>{" "}
                          puedes instalar Whisper local en un entorno aislado
                          (CPU). En <strong>Modelos</strong> puedes conectar
                          Ollama para listar y descargar modelos locales.
                        </p>
                      </div>
                    </div>

                    <a
                      href={REPO_URL}
                      target="_blank"
                      rel="noreferrer"
                      className="pill-btn pill-btn--primary pill-btn--lg flex-none"
                    >
                      <GithubIcon className="size-4" />
                      Ir al repositorio
                    </a>
                  </div>
                </motion.div>
              ) : (
                <motion.div
                  key={active.id}
                  id={`platform-panel-${active.id}`}
                  role="tabpanel"
                  aria-labelledby={`platform-tab-${active.id}`}
                  initial={{ opacity: 0, y: 10 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8 }}
                  transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
                  className="pro-card p-7 sm:p-10"
                >
                  <div className="grid md:grid-cols-[1.15fr_0.85fr] gap-8 items-center">
                    <div>
                      <div className="flex flex-wrap items-center gap-3">
                        <span className="pro-icon-well text-[var(--ink)]">
                          <ActiveIcon className="size-5" />
                        </span>
                        <span className="inline-flex items-center gap-1.5 rounded-full bg-[var(--ad-warning-wash)] border border-[rgba(217,155,0,0.28)] px-3 py-1 text-xs font-semibold text-[#8f5e00]">
                          <Clock className="size-3.5" aria-hidden="true" />
                          {active.badge}
                        </span>
                        <span className="text-xs font-medium text-[var(--muted)]">
                          {active.requirements}
                        </span>
                      </div>

                      <h3 className="mt-5 m-0 text-[26px] sm:text-[30px] font-medium tracking-[-0.025em] text-[var(--ink)]">
                        AresDive para {active.name}
                      </h3>
                      <p className="mt-3 m-0 text-[15px] leading-relaxed text-[var(--muted)] max-w-xl">
                        {active.summary}
                      </p>

                      <div className="mt-6 flex flex-wrap items-center gap-3">
                        <button
                          type="button"
                          disabled
                          className="pill-btn pill-btn--lg bg-[#ececf1] text-[var(--muted)] border border-[var(--line)] cursor-not-allowed"
                        >
                          <Clock className="size-4" aria-hidden="true" />
                          Descarga próximamente
                        </button>
                        <button
                          type="button"
                          onClick={() => onSelectPlatform("windows")}
                          className="pill-btn pill-btn--line pill-btn--lg"
                        >
                          <WindowsIcon className="size-4" />
                          Ver versión Windows
                        </button>
                        <a
                          href={
                            active.id === "android"
                              ? `${REPO_URL}/blob/main/docs/documento-maestro-original.md`
                              : REPO_URL
                          }
                          target="_blank"
                          rel="noreferrer"
                          className="inline-flex items-center gap-1.5 text-[13.5px] font-medium text-[var(--ink)] underline underline-offset-4 decoration-[var(--line-2)] hover:decoration-[var(--ad-crimson)] px-2"
                        >
                          {active.id === "android"
                            ? "Ver diseño en Documento Maestro"
                            : "Seguir avance en GitHub"}
                          <ArrowUpRight className="size-4" aria-hidden="true" />
                        </a>
                      </div>
                    </div>

                    <div className="rounded-[24px] bg-[#f8f8fb] border border-[var(--line)] p-6 space-y-4">
                      {active.id === "android" ? (
                        <div className="flex items-center gap-3 pb-3 border-b border-[var(--line)]">
                          <div className="size-12 rounded-2xl bg-[#18171e] grid place-items-center p-1.5 flex-none">
                            <img
                              src={androidForeground}
                              alt="Icono adaptativo de AresDive para Android"
                              className="size-full object-contain"
                            />
                          </div>
                          <div>
                            <div className="text-[13.5px] font-semibold text-[var(--ink)]">
                              Icono de app ya diseñado
                            </div>
                            <div className="text-xs text-[var(--muted)] font-mono">
                              aresdive-android-foreground.svg
                            </div>
                          </div>
                        </div>
                      ) : (
                        <div className="text-xs font-semibold uppercase tracking-wider text-[var(--muted)]">
                          Qué incluirá esta versión
                        </div>
                      )}

                      <ul className="space-y-2.5 m-0 p-0 pb-2 list-none">
                        {active.plannedItems.map((item) => (
                          <li
                            key={item}
                            className="flex items-start gap-2.5 text-[13.5px] text-[var(--ink-2)]"
                          >
                            <span className="mt-1 size-1.5 rounded-full bg-[var(--ad-crimson)] flex-none" />
                            <span>{item}</span>
                          </li>
                        ))}
                      </ul>

                      <p className="m-0 pt-3 border-t border-[var(--line)] text-[12px] leading-relaxed text-[var(--muted)]">
                        {active.note}
                      </p>
                    </div>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </div>

          {/* Always-visible 4-platform roadmap overview strip with official SVGL logos */}
          <div className="mt-6 grid grid-cols-2 lg:grid-cols-4 gap-3.5">
            {PLATFORMS.map((platform) => {
              const logoSrc = PLATFORM_SVGL[platform.id];
              const isSelected = platform.id === active.id;
              const isAvailable = platform.status === "available";
              return (
                <button
                  key={platform.id}
                  type="button"
                  onClick={() => onSelectPlatform(platform.id)}
                  className={`text-left rounded-2xl p-4 border cursor-pointer transition-all flex items-center gap-3 ${
                    isSelected
                      ? "bg-white border-[rgba(200,16,46,0.34)] shadow-[var(--sh-md)]"
                      : "liquid-pill hover:bg-white"
                  }`}
                >
                  <span
                    className={`size-9 rounded-xl grid place-items-center flex-none p-2 bg-white border ${
                      isAvailable
                        ? "border-[rgba(200,16,46,0.22)]"
                        : "border-[var(--line)]"
                    }`}
                  >
                    <img
                      src={logoSrc}
                      alt={platform.name}
                      width={20}
                      height={20}
                      className="size-full object-contain"
                    />
                  </span>
                  <div className="min-w-0">
                    <div className="text-[14px] font-semibold text-[var(--ink)] leading-tight">
                      {platform.name}
                    </div>
                    <div
                      className={`mt-0.5 text-[11.5px] font-medium truncate ${
                        isAvailable
                          ? "text-[var(--ad-success)]"
                          : "text-[var(--muted)]"
                      }`}
                    >
                      {platform.badge}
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
