// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState, useEffect, type ReactNode } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { LucideIcon } from "lucide-react";
import { Button } from "@/components/ui/button";
import { FieldGroup } from "@/components/ui/field";
import type { Preferences } from "@/app/preferences";

export function Section({
  title,
  icon: Icon,
  children,
}: {
  title: string;
  icon: LucideIcon;
  children: ReactNode;
}) {
  return (
    <section className="group-pane">
      <h2>
        <Icon aria-hidden />
        {title}
      </h2>
      <FieldGroup>{children}</FieldGroup>
    </section>
  );
}
export function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="option-row">
      <span>{label}</span>
      {children}
    </div>
  );
}
export function InputMeter({
  profile,
  report,
}: {
  profile: Preferences;
  report: (s: string) => void;
}) {
  const [testing, test] = useState(false);
  const [level, setLevel] = useState(0);
  useEffect(() => {
    if (!testing) return;
    let active = true,
      stream: MediaStream | undefined,
      ctx: AudioContext | undefined,
      frame = 0;
    const stop = () => test(false);
    const timeout = setTimeout(stop, 8000);
    window.addEventListener("blur", stop);
    async function open() {
      const input = await navigator.mediaDevices.getUserMedia({
        audio: {
          deviceId: profile.microphone
            ? { exact: profile.microphone }
            : undefined,
          noiseSuppression: profile.noise,
        },
      });
      if (!active) {
        input.getTracks().forEach((t) => t.stop());
        return;
      }
      stream = input;
      navigator.mediaDevices.dispatchEvent(new Event("devicechange"));
      ctx = new AudioContext();
      await ctx.resume();
      if (!active) return;
      const node = ctx.createAnalyser();
      node.fftSize = 512;
      ctx.createMediaStreamSource(input).connect(node);
      const data = new Float32Array(node.fftSize);
      function tick() {
        node.getFloatTimeDomainData(data);
        const rms = Math.sqrt(
          data.reduce((sum, x) => sum + x * x, 0) / data.length,
        );
        setLevel(Math.min(1, Math.max(0, 1 + Math.log10(rms) / 3)));
        frame = requestAnimationFrame(tick);
      }
      tick();
    }
    void open().catch(() => {
      if (active) {
        report(
          "No se pudo abrir el micrófono. Revisa los permisos y el dispositivo.",
        );
        stop();
      }
    });
    return () => {
      active = false;
      clearTimeout(timeout);
      window.removeEventListener("blur", stop);
      cancelAnimationFrame(frame);
      stream?.getTracks().forEach((t) => t.stop());
      void ctx?.close();
    };
  }, [testing, profile.microphone, profile.noise]);
  const pct = Math.round((testing ? level : 0) * 100);
  return (
    <Row label="Nivel de entrada:">
      <div className="voice-meter-row">
        <div
          className="voice-meter-track"
          role="meter"
          aria-label="Nivel de entrada"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={pct}
        >
          <div className="voice-meter-fill" style={{ width: `${pct}%` }} />
          {testing && <i className="voice-meter-thumb" style={{ left: `${pct}%` }} />}
        </div>
        <small className="meter-state">{testing ? "(Activo)" : "(En espera)"}</small>
        <Button variant="outline" size="sm" onClick={() => test(!testing)}>
          {testing ? "Detener" : "Probar"}
        </Button>
      </div>
    </Row>
  );
}
export function ShortcutEditor({
  value,
  update,
  saved,
}: {
  saved: Preferences;
  value: string;
  update: (v: string) => void;
}) {
  const [capture, setCapture] = useState(false);
  useEffect(() => {
    if (!capture || !isTauri()) return;
    const sub = listen<number>("shortcut:existing", (e) => {
      update([saved.talk_key, saved.bar_key, saved.settings_key, saved.confirm_key, saved.clipboard_key, saved.pause_key, saved.capture_area_key][e.payload]);
      setCapture(false);
    });
    void invoke("edit_shortcut", { active: true });
    return () => {
      void invoke("edit_shortcut", { active: false });
      void sub.then((off) => off());
    };
  }, [capture, saved]);
  return (
    <div className="actions">
      <Keys keys={value} />
      <Button
        variant="outline"
        onBlur={() => setCapture(false)}
        onClick={() => setCapture(true)}
        onKeyDown={(e) => {
          if (!capture || e.key === "Tab") return;
          e.preventDefault();
          e.stopPropagation();
          if (e.key === "Escape") {
            setCapture(false);
            return;
          }
          if (
            !(e.ctrlKey || e.altKey) ||
            !/^(Key[A-Z]|Digit[0-9]|Space|Enter|F([1-9]|1[0-2]))$/.test(e.code)
          )
            return;
          update(
            [
              e.ctrlKey && "Ctrl",
              e.altKey && "Alt",
              e.shiftKey && "Shift",
              e.code,
            ]
              .filter(Boolean)
              .join("+"),
          );
          setCapture(false);
        }}
      >
        {capture ? "Pulsa las teclas…" : "Cambiar"}
      </Button>
    </div>
  );
}
export function Keys({ keys }: { keys: string }) {
  return (
    <span className="key-set">
      {keys
        .replace("Space", "Espacio")
        .replace("Key", "")
        .replace("Digit", "")
        .split(/[ +]/)
        .map((k, i) => (
          <span key={i}>
            {i > 0 && (k === "Esc" ? " · " : " + ")}
            <kbd>{k}</kbd>
          </span>
        ))}
    </span>
  );
}
