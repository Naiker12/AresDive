// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Download, RotateCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { LuminousOrb } from "../command-bar/LuminousOrb";
import "./updater.css";

export interface UpdateInfo {
  checked: boolean;
  current: string;
  latest: string | null;
  available?: boolean;
  url?: string;
  name?: string;
  size?: number;
  sha256?: string;
  notes?: string;
  message?: string;
}

interface UpdateProgress {
  stage: "downloading" | "verifying" | "installing" | "error";
  downloaded: number;
  total: number;
  percent: number;
  message: string;
}

function formatMb(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/**
 * Mandatory blocking update overlay: when a newer GitHub Release exists,
 * prevents interacting with the app until the verified NSIS update downloads and installs.
 * Silently stays out of the way when offline or up to date.
 */
export function UpdateGate({ initialUpdate }: { initialUpdate?: UpdateInfo | null } = {}) {
  const [update, setUpdate] = useState<UpdateInfo | null>(initialUpdate ?? null);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (initialUpdate?.available && initialUpdate.url && initialUpdate.name && initialUpdate.sha256) {
      setUpdate(initialUpdate);
      setError("");
    }
  }, [initialUpdate]);

  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    if (initialUpdate === undefined) {
      void invoke<UpdateInfo>("check_updates")
        .then((res) => {
          if (active && res.available && res.url && res.name && res.sha256) {
            setUpdate(res);
          }
        })
        .catch(() => {
          // Offline or unreachable GitHub API: allow normal local usage.
        });
    }

    let disposeAvailable: (() => void) | undefined;
    void listen<UpdateInfo>("update:available", (e) => {
      const res = e.payload;
      if (active && res?.available && res.url && res.name && res.sha256) {
        setUpdate(res);
      }
    }).then((fn) => {
      if (active) disposeAvailable = fn;
      else fn();
    });

    let dispose: (() => void) | undefined;
    void listen<UpdateProgress>("update:progress", (e) => {
      if (active) setProgress(e.payload);
    }).then((fn) => {
      if (active) dispose = fn;
      else fn();
    });

    return () => {
      active = false;
      disposeAvailable?.();
      dispose?.();
    };
  }, [initialUpdate === undefined]);

  if (!update || !update.available) return null;

  async function startUpdate() {
    if (!update?.url || !update.name || !update.sha256) return;
    setError("");
    setInstalling(true);
    setProgress({
      stage: "downloading",
      downloaded: 0,
      total: update.size ?? 0,
      percent: 0,
      message: "Iniciando descarga…",
    });
    try {
      await invoke("install_update", {
        url: update.url,
        name: update.name,
        sha256: update.sha256,
        size: update.size ?? 0,
      });
    } catch (err) {
      setError(String(err));
      setInstalling(false);
      setProgress(null);
    }
  }

  return (
    <div
      className="update-gate-overlay"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="update-gate-title"
    >
      <div className="update-gate-card">
        <LuminousOrb mood={error ? "error" : installing ? "working" : "confirming"} size={44} />
        <h2 id="update-gate-title">Actualización disponible</h2>
        <span className="update-gate-version">
          v{update.current} → v{update.latest}
        </span>
        <p className="update-gate-desc">
          Hay una nueva versión de AresDive. Actualiza ahora para seguir usando la aplicación con
          las últimas mejoras y correcciones de seguridad.
        </p>

        {update.notes?.trim() && (
          <div className="update-gate-notes">{update.notes.trim()}</div>
        )}

        {installing && progress && (
          <div className="update-gate-progress-wrap" aria-live="polite">
            <div className="update-gate-bar">
              <div
                className="update-gate-bar-fill"
                style={{ width: `${Math.min(100, Math.max(0, progress.percent))}%` }}
              />
            </div>
            <div className="update-gate-meta">
              <span>{progress.message}</span>
              <span>
                {progress.total > 0
                  ? `${formatMb(progress.downloaded)} / ${formatMb(progress.total)}`
                  : `${progress.percent}%`}
              </span>
            </div>
          </div>
        )}

        {error && <div className="update-gate-error">{error}</div>}

        <Button
          onClick={() => void startUpdate()}
          disabled={installing}
          style={{ width: "100%" }}
        >
          {installing ? (
            <>
              <RotateCw size={14} style={{ marginRight: 6 }} />
              Actualizando…
            </>
          ) : (
            <>
              <Download size={14} style={{ marginRight: 6 }} />
              {error ? "Reintentar actualización" : "Actualizar ahora"}
            </>
          )}
        </Button>
      </div>
    </div>
  );
}
