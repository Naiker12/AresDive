import type { Meta, StoryObj } from "@storybook/react-vite";
import { CheckCircle2, Clock3, Pin, X } from "lucide-react";
import "@/actions.css";
import type { ProviderStatusState } from "@/actions";

interface ActionsPreviewProps {
  activity: string;
  providerState: ProviderStatusState;
  providerLabel: string;
  pinned?: boolean;
  showConfirmation?: boolean;
}

function ActionsPreview({
  activity,
  providerState,
  providerLabel,
  pinned = false,
  showConfirmation = false,
}: ActionsPreviewProps) {
  return (
    <div style={{ width: 390, height: 360 }}>
      <section className="actions-window" aria-label="Vista previa de ventana de acciones">
        <header>
          <div>
            <strong>{activity}</strong>
            <small>AresDive · Automático · notepad.exe</small>
            <div className="provider-chip-row">
              <button type="button" className="provider-chip" data-state={providerState}>
                <span className="provider-dot" aria-hidden="true" />
                <span>{providerLabel}</span>
              </button>
              <button type="button" className="provider-chip-btn">
                Probar ahora
              </button>
            </div>
          </div>
          <div className="actions-header-btns">
            <button
              type="button"
              className="actions-pin"
              data-pinned={pinned}
              aria-label={pinned ? "Desfijar ventana" : "Fijar ventana"}
            >
              <Pin size={14} />
            </button>
            <button type="button" aria-label="Cerrar">
              <X size={16} />
            </button>
          </div>
        </header>
        <div className="actions-body">
          <blockquote>Abre el bloc de notas y escribe un resumen.</blockquote>
          {showConfirmation && (
            <div className="actions-decision">
              <strong>Confirmación requerida · 18 s</strong>
              <code>type &quot;Resumen del día&quot;</code>
              <div>
                <button type="button">Aprobar</button>
                <button type="button">Cancelar</button>
              </div>
            </div>
          )}
          <ul className="actions-steps">
            <li data-status="done">
              <span className="step-icon" aria-hidden="true">
                <CheckCircle2 size={12} />
              </span>
              <span>
                <strong>Observar ventana</strong>
                <small>Completado</small>
              </span>
            </li>
            <li data-status="running">
              <span className="step-icon" aria-hidden="true">
                <Clock3 size={12} />
              </span>
              <span>
                <strong>Escribir texto</strong>
                <code>type &quot;Resumen del día&quot;</code>
              </span>
            </li>
          </ul>
        </div>
      </section>
    </div>
  );
}

const meta = {
  title: "AresDive/Actions window",
  component: ActionsPreview,
  parameters: { layout: "centered" },
} satisfies Meta<typeof ActionsPreview>;

export default meta;
type Story = StoryObj<typeof meta>;

export const ConfirmationPending: Story = {
  args: {
    activity: "Esperando confirmación",
    providerState: "connected",
    providerLabel: "Google Gemini · gemini-2.5-flash · 420 ms",
    showConfirmation: true,
    pinned: true,
  },
};

export const ProviderSlow: Story = {
  args: {
    activity: "Ejecutando acción",
    providerState: "slow",
    providerLabel: "Google Gemini · Respuesta lenta",
  },
};

export const LocalProvider: Story = {
  args: {
    activity: "Listo",
    providerState: "local",
    providerLabel: "Ollama · local",
  },
};
