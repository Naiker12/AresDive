// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useRef, useState, type KeyboardEvent } from "react";
import { Send } from "lucide-react";
import { Button } from "@/components/ui/button";
import { navigateHistoryDown, navigateHistoryUp, pushHistory } from "./history";

// Called by CommandBar so the draft and history survive the input being hidden.
export function useCommandInput(onSend: (value: string) => void) {
  const [value, setValue] = useState("");
  const history = useRef<string[]>([]);
  const index = useRef<number | null>(null);
  const draft = useRef("");
  const inputRef = useRef<HTMLInputElement>(null);
  function send() {
    const text = value.trim();
    if (!text) return;
    setValue("");
    history.current = pushHistory(history.current, text);
    index.current = null;
    draft.current = "";
    onSend(text);
  }
  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      const navigate = e.key === "ArrowUp" ? navigateHistoryUp : navigateHistoryDown;
      const next = navigate(history.current, index.current, value, draft.current);
      index.current = next.index;
      draft.current = next.draft;
      setValue(next.value);
    } else if (e.key === "Escape" && value) {
      e.stopPropagation();
      index.current = null;
      draft.current = "";
      setValue("");
    }
  }
  return { value, setValue, inputRef, send, onKeyDown };
}

export function CommandInput({ input, busy, error, clearError }: {
  input: ReturnType<typeof useCommandInput>;
  busy: boolean;
  error: string;
  clearError: () => void;
}) {
  return <form className="launcher-text-form" onSubmit={e => {
    e.preventDefault();
    if (!busy) input.send();
  }}>
    <input ref={input.inputRef} type="text" className="launcher-text-input"
      aria-label="Escribir orden para AresDive" placeholder={error || "Controla tu ordenador"}
      spellCheck={false} autoComplete="off" maxLength={4096} value={input.value}
      onChange={e => { clearError(); input.setValue(e.target.value); }} onKeyDown={input.onKeyDown} />
    {input.value.trim().length > 0 && <Button type="submit" variant="ghost" size="icon"
      className="launcher-text-send" aria-label="Enviar orden" disabled={busy}>
      <Send size={13} />
    </Button>}
  </form>;
}
