import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, m } from "motion/react";
import appIcon from "@/assets/brand/aresdive-app-icon.svg";
import { Command, CommandEmpty, CommandInput, CommandItem, CommandList } from "@/components/ui/command";
import { variants } from "@/motion/tokens";

const HISTORY_KEY = "aresdive.command-history";
const MAX_HISTORY = 6;

function readHistory(): string[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(HISTORY_KEY) ?? "[]");
    return Array.isArray(raw) ? raw.filter((item): item is string => typeof item === "string").slice(0, MAX_HISTORY) : [];
  } catch {
    return [];
  }
}

export function CommandBar() {
  const inputRef = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState(false);
  const [value, setValue] = useState("");
  const [history, setHistory] = useState(readHistory);
  const [error, setError] = useState("");
  const [sending, setSending] = useState(false);

  useEffect(() => {
    let unlistenShow: (() => void) | undefined;
    let unlistenHide: (() => void) | undefined;
    let mounted = true;
    void Promise.all([
      listen("command-bar:show", () => {
        setError("");
        setValue("");
        setOpen(true);
        requestAnimationFrame(() => inputRef.current?.focus());
      }),
      listen("command-bar:hide", () => setOpen(false)),
    ]).then(([show, hide]) => {
      if (mounted) {
        unlistenShow = show;
        unlistenHide = hide;
      } else {
        show();
        hide();
      }
    });
    void getCurrentWindow().isVisible().then((visible) => {
      if (mounted && visible) {
        setOpen(true);
        requestAnimationFrame(() => inputRef.current?.focus());
      }
    }).catch(() => undefined);
    return () => {
      mounted = false;
      unlistenShow?.();
      unlistenHide?.();
    };
  }, []);

  function close() {
    setError("");
    setOpen(false);
  }

  async function submit(text: string) {
    const task = text.trim();
    if (!task || sending) return;
    setSending(true);
    setError("");
    try {
      await invoke("start_task", { text: task });
      const next = [task, ...history.filter((item) => item !== task)].slice(0, MAX_HISTORY);
      setHistory(next);
      try {
        localStorage.setItem(HISTORY_KEY, JSON.stringify(next));
      } catch {
        // The history is optional; a storage restriction must not block the task.
      }
      await invoke("show_dashboard");
      close();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSending(false);
    }
  }

  return (
    <div className="command-host" onMouseDown={(event) => event.target === event.currentTarget && close()}>
      <AnimatePresence onExitComplete={() => void invoke("hide_command_bar").catch(() => undefined)}>
        {open && (
          <m.section
            className="command-card"
            variants={variants.floatIn}
            initial="hidden"
            animate="visible"
            exit="exit"
            role="dialog"
            aria-label="Barra de comandos de AresDive"
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                close();
              }
              if (event.key === "Enter" && !event.shiftKey) {
                event.preventDefault();
                void submit(value);
              }
            }}
          >
            <div className="command-brand-row">
              <img className="command-brand" src={appIcon} alt="" />
              <div className="command-title">
                <strong>¿Qué quieres hacer?</strong>
                <span>AresDive · simulación local</span>
              </div>
              <button className="icon-button" type="button" onClick={close} aria-label="Cerrar barra de comandos">
                <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 4 8 8M12 4l-8 8" /></svg>
              </button>
            </div>

            <Command shouldFilter={false}>
              <CommandInput
                ref={inputRef}
                autoComplete="off"
                placeholder="Escribe una tarea…"
                value={value}
                onValueChange={(next) => { setValue(next); setError(""); }}
                aria-label="Describe una tarea para AresDive"
                disabled={sending}
              />
              <CommandList>
                {history.length > 0 && <div className="command-list-heading">Tareas recientes</div>}
                {history.map((item) => (
                  <CommandItem key={item} value={item} onSelect={() => void submit(item)}>
                    <span className="recent-dot" aria-hidden="true" />
                    <span>{item}</span>
                  </CommandItem>
                ))}
                <CommandEmpty>Escribe una tarea y pulsa Enter para empezar.</CommandEmpty>
              </CommandList>
            </Command>

            {error && <p className="command-error" role="alert">{error}</p>}
            <div className="command-footer">
              <span>{sending ? <><span className="ad-spinner" aria-hidden="true" /> Iniciando…</> : "Solo simulación · no se controlan aplicaciones"}</span>
              <kbd>Esc</kbd><span className="shortcut-label">cerrar</span>
              <button className="command-submit" type="button" onClick={() => void submit(value)} disabled={sending || !value.trim()}>
                {sending ? "Iniciando" : "Empezar"}<kbd>↵</kbd>
              </button>
            </div>
          </m.section>
        )}
      </AnimatePresence>
    </div>
  );
}
