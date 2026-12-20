import type { Meta, StoryObj } from "@storybook/react-vite";
import { Square, X } from "lucide-react";
import { AgentMark } from "@/components/agent-mark";
import type { ProviderStatusState } from "@/actions";

interface BubblePreviewProps {
  state: "idle" | "working" | "paused" | "session";
  providerState: ProviderStatusState;
  label: string;
}

function BubblePreview({ state, providerState, label }: BubblePreviewProps) {
  const markState = state === "session" ? "listening" : state;
  return (
    <div style={{ padding: 24, display: "flex", alignItems: "center", gap: 12 }}>
      <section className="command-card launcher launcher-bubble" aria-label={label}>
        <div
          className="bubble-content"
          data-state={state}
          data-session={state === "session" ? "listening" : "off"}
          data-provider-state={providerState}
        >
          <button type="button" className="bubble-open" aria-label={label}>
            <AgentMark state={markState} />
            <span className="bubble-status" aria-hidden="true" />
          </button>
          <button
            type="button"
            className="bubble-close"
            aria-label={state === "session" ? "Detener sesión" : "Cerrar AresDive"}
          >
            {state === "session" ? <Square size={10} /> : <X size={12} />}
          </button>
        </div>
      </section>
      <span style={{ fontSize: 12, color: "var(--muted-foreground)" }}>{label}</span>
    </div>
  );
}

const meta = {
  title: "AresDive/Bubble",
  component: BubblePreview,
  parameters: { layout: "centered" },
} satisfies Meta<typeof BubblePreview>;

export default meta;
type Story = StoryObj<typeof meta>;

export const IdleConnected: Story = {
  args: { state: "idle", providerState: "connected", label: "En reposo · conectado" },
};

export const Working: Story = {
  args: { state: "working", providerState: "local", label: "Trabajando · local" },
};

export const PausedDown: Story = {
  args: { state: "paused", providerState: "down", label: "En pausa · sin conexión" },
};

export const LiveSession: Story = {
  args: { state: "session", providerState: "connected", label: "Sesión de escucha activa" },
};
