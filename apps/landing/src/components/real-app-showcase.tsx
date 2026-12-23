// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import settingsShot from "@/assets/aresdive-settings-real.png";
import { FrameBand } from "@/components/frame-rail";
import { Reveal } from "@/components/reveal";
import {
  KeyVaultIcon,
  ShieldGateIcon,
  TargetWindowIcon,
  VoiceWaveIcon,
} from "@/components/icons";

const HIGHLIGHTS = [
  {
    icon: TargetWindowIcon,
    title: "Un solo modo automático",
    desc: "Prueba primero órdenes locales, luego UI Automation y teclado/ratón con confirmación en acciones sensibles.",
  },
  {
    icon: VoiceWaveIcon,
    title: "Motor de voz independiente",
    desc: "Configura Whisper local o proveedores remotos sin mezclarlo con tu LLM principal.",
  },
  {
    icon: KeyVaultIcon,
    title: "Claves guardadas en Windows",
    desc: "Las credenciales viven en el Administrador de credenciales de Windows, no en texto plano.",
  },
  {
    icon: ShieldGateIcon,
    title: "Privacidad visible siempre",
    desc: "Captura a petición, confirmaciones por acción y atajos configurables.",
  },
];

export function RealAppShowcase() {
  return (
    <FrameBand id="preview">
      <div className="py-[104px] px-6 max-w-[1220px] mx-auto">
        <Reveal className="section-head">
          <h2 className="section-title">
            Un cliente real de Windows, limpio y directo
          </h2>
          <p className="section-lead">
            Panel de configuración real de AresDive: elige tu proveedor, tu
            modelo, tu motor de voz, atajos globales y límites de privacidad.
          </p>
        </Reveal>

        <Reveal delay={0.08} className="mt-14 rounded-[44px] border border-[var(--line)] bg-gradient-to-b from-[#f7f7fb] via-[#f4eff3] to-[#fcfbf8] p-5 sm:p-8 shadow-[var(--sh-sm)]">
          <div className="grid lg:grid-cols-[1.22fr_0.78fr] gap-7 items-center">
            {/* Real screenshot inside polished elevated bezel */}
            <figure className="m-0 max-w-[600px] w-full mx-auto">
              <div className="rounded-[24px] p-2 bg-white border border-[var(--line-2)] shadow-[var(--sh-win)]">
                <div className="rounded-[17px] overflow-hidden bg-[#17161e] border border-black/15">
                  <img
                    src={settingsShot}
                    alt="Captura real del panel de Configuración de AresDive en Windows"
                    width={640}
                    height={720}
                    className="block w-full h-auto"
                    loading="lazy"
                  />
                </div>
              </div>
              <figcaption className="mt-3 text-center text-[12px] text-[var(--muted)]">
                Captura real del panel de Configuración actual de AresDive
                (incluida en{" "}
                <span className="font-mono">docs/images/configuracion-panel.png</span>).
              </figcaption>
            </figure>

            {/* Right crisp feature cards */}
            <div className="grid gap-3.5">
              {HIGHLIGHTS.map((item) => (
                <div key={item.title} className="pro-card p-4 sm:p-5 flex items-start gap-3.5">
                  <span className="pro-icon-well text-[var(--ad-crimson)] flex-none">
                    <item.icon className="size-5" />
                  </span>
                  <div className="min-w-0">
                    <h3 className="m-0 text-[15px] font-semibold tracking-tight text-[var(--ink)]">
                      {item.title}
                    </h3>
                    <p className="mt-1 mb-0 text-[13px] leading-relaxed text-[var(--muted)]">
                      {item.desc}
                    </p>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </Reveal>
      </div>
    </FrameBand>
  );
}
