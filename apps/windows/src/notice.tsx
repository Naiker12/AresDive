import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { X } from "lucide-react";
import "./notice.css";

type NoticePayload = { text: string; action: "open-settings:voice" | "open-settings:models" };
export function Notice() {
  const [notice, setNotice] = useState<NoticePayload | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const dismiss = (id = "close") => { window.clearTimeout(timer.current); setNotice(null); void invoke("notice_action", { id }); };
  const arm = () => { window.clearTimeout(timer.current); timer.current = window.setTimeout(() => dismiss(), 10000); };
  useEffect(() => {
    let active = true; let unlisten: (() => void) | undefined;
    void listen<NoticePayload>("notice:show", ({ payload }) => { setNotice(payload); arm(); }).then(dispose => {
      if (!active) { dispose(); return; }
      unlisten = dispose;
      void invoke<NoticePayload | null>("notice_ready").then(value => { if (active && value) { setNotice(value); arm(); } });
    });
    return () => { active = false; unlisten?.(); window.clearTimeout(timer.current); };
  }, []);
  if (!notice) return null;
  return <div className="notice-pill" role="alert" onMouseEnter={() => window.clearTimeout(timer.current)} onMouseLeave={arm} onKeyDown={e => { if (e.key === "Escape") dismiss(); }}>
    <button className="notice-close" aria-label="Cerrar aviso" onClick={() => dismiss()}><X size={15}/></button>
    <span title={notice.text}>{notice.text}</span>
    <button className="notice-action" onClick={() => dismiss(notice.action)}>{notice.action === "open-settings:voice" ? "Configurar voz" : "Configurar modelo"}</button>
  </div>;
}
