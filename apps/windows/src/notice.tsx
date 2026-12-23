// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { AlertCircle, AlertTriangle, CheckCircle2, Info, MicOff, X } from "lucide-react";
import "./notice.css";

export type NoticeKind = "info" | "success" | "warning" | "error" | "live";
export type NoticeActionId =
  | "open-settings:voice"
  | "open-settings:models"
  | "retry-voice"
  | "resume-session"
  | "stop-session"
  | "switch-back-provider"
  | "confirm-exit";

export type NoticePayload = {
  text: string;
  action: NoticeActionId | null;
  secondary_action?: NoticeActionId | null;
  kind: NoticeKind;
  key?: string | null;
  duration_ms: number;
};

const ACTION_KEYS: Record<NoticeActionId, string> = {
  "retry-voice": "notice_retry_voice",
  "resume-session": "notice_resume_session",
  "stop-session": "notice_stop_session",
  "open-settings:voice": "notice_configure_voice",
  "open-settings:models": "notice_configure_models",
  "switch-back-provider": "notice_switch_back",
  "confirm-exit": "notice_confirm_exit",
};

export function Notice() {
  const { t } = useTranslation();
  const [notice, setNotice] = useState<NoticePayload | null>(null);
  const hovering = useRef(false);
  const timer = useRef<number | undefined>(undefined);

  const dismiss = (id = "close", expected = notice) => {
    if (!expected) return;
    window.clearTimeout(timer.current);
    // Rust validates the displayed notice and emits the next state, including clear.
    void invoke("notice_action", { id, expected }).catch(() => {
      if (expected.duration_ms > 0) arm(expected);
    });
  };

  const arm = (payload: NoticePayload | null) => {
    window.clearTimeout(timer.current);
    if (hovering.current || !payload || payload.duration_ms <= 0) return;
    timer.current = window.setTimeout(() => dismiss("close", payload), payload.duration_ms);
  };

  useEffect(() => {
    let active = true;
    let receivedEvent = false;
    let unShow: (() => void) | undefined;
    let unClear: (() => void) | undefined;

    void listen<NoticePayload>("notice:show", ({ payload }) => {
      if (!active) return;
      receivedEvent = true;
      setNotice(payload);
      arm(payload);
    }).then((dispose) => {
      if (!active) {
        dispose();
        return;
      }
      unShow = dispose;
      void invoke<NoticePayload | null>("notice_ready").then((value) => {
        if (active && !receivedEvent && value) {
          setNotice(value);
          arm(value);
        }
      });
    });

    void listen("notice:clear", () => {
      if (!active) return;
      window.clearTimeout(timer.current);
      receivedEvent = true;
      hovering.current = false;
      setNotice(null);
    }).then((dispose) => {
      if (!active) {
        dispose();
        return;
      }
      unClear = dispose;
    });

    return () => {
      active = false;
      unShow?.();
      unClear?.();
      window.clearTimeout(timer.current);
    };
  }, []);

  if (!notice) return null;

  const urgent = notice.kind === "error" || notice.kind === "warning";

  return (
    <div
      className="notice-pill"
      data-kind={notice.kind}
      role={urgent ? "alert" : "status"}
      aria-live={urgent ? "assertive" : "polite"}
      tabIndex={0}
      onMouseEnter={() => { hovering.current = true; window.clearTimeout(timer.current); }}
      onMouseLeave={() => { hovering.current = false; arm(notice); }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          dismiss();
        } else if (e.key === "Enter" && notice.action && e.target === e.currentTarget) {
          dismiss(notice.action);
        }
      }}
    >
      <span className="notice-lead">
        <span className="notice-icon" aria-hidden="true">
          {notice.kind === "live" ? (
            <span className="notice-wave"><i /><i /><i /></span>
          ) : notice.action === "retry-voice" ? (
            <MicOff size={13} />
          ) : notice.kind === "error" ? (
            <AlertCircle size={13} />
          ) : notice.kind === "warning" ? (
            <AlertTriangle size={13} />
          ) : notice.kind === "success" ? (
            <CheckCircle2 size={13} />
          ) : (
            <Info size={13} />
          )}
        </span>
        <button
          type="button"
          className="notice-close"
          aria-label={t("notice_close")}
          onClick={() => dismiss()}
        >
          <X size={13} />
        </button>
      </span>
      <span className="notice-text" title={notice.text}>
        {notice.text}
      </span>
      {notice.secondary_action && (
        <button
          type="button"
          className="notice-action notice-action--secondary"
          onClick={() => dismiss(notice.secondary_action!)}
        >
          {t(ACTION_KEYS[notice.secondary_action])}
        </button>
      )}
      {notice.action && (
        <button
          type="button"
          className="notice-action"
          onClick={() => dismiss(notice.action!)}
        >
          {t(ACTION_KEYS[notice.action])}
        </button>
      )}
    </div>
  );
}
