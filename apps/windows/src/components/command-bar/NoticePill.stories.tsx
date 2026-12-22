import type { Meta, StoryObj } from "@storybook/react-vite";
import { X } from "lucide-react";
import "@/notice.css";
import type { NoticeKind } from "@/notice";

interface NoticePreviewProps {
  kind: NoticeKind;
  text: string;
  actionLabel?: string;
  secondaryActionLabel?: string;
}

function NoticePreview({ kind, text, actionLabel, secondaryActionLabel }: NoticePreviewProps) {
  const urgent = kind === "error" || kind === "warning";
  return (
    <div style={{ padding: 24, maxWidth: 400 }}>
      <div
        className="notice-pill"
        data-kind={kind}
        role={urgent ? "alert" : "status"}
        aria-live={urgent ? "assertive" : "polite"}
      >
        {kind === "live" ? (
          <span className="notice-wave" aria-hidden="true">
            <i />
            <i />
            <i />
          </span>
        ) : (
          <button type="button" className="notice-close" aria-label="Cerrar aviso">
            <X size={14} />
          </button>
        )}
        <span className="notice-text" title={text}>
          {text}
        </span>
        {secondaryActionLabel && (
          <button type="button" className="notice-action notice-action--secondary">
            {secondaryActionLabel}
          </button>
        )}
        {actionLabel && (
          <button type="button" className="notice-action">
            {actionLabel}
          </button>
        )}
      </div>
    </div>
  );
}

const meta = {
  title: "AresDive/Notice pill",
  component: NoticePreview,
  parameters: { layout: "centered" },
} satisfies Meta<typeof NoticePreview>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Info: Story = {
  args: { kind: "info", text: "Listo · Modo automático" },
};

export const Success: Story = {
  args: { kind: "success", text: "Abriendo Bloc de notas y escribiendo" },
};

export const Warning: Story = {
  args: {
    kind: "warning",
    text: "Anthropic no respondió · usando OpenAI",
    actionLabel: "Volver al principal",
  },
};

export const ErrorWithRetry: Story = {
  args: {
    kind: "error",
    text: "Micrófono no disponible",
    secondaryActionLabel: "Configurar voz",
    actionLabel: "Reintentar",
  },
};

export const LiveWorking: Story = {
  args: {
    kind: "live",
    text: "Pensando…",
  },
};
