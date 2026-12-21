import { useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { RefreshCw, Terminal } from "lucide-react";
import { Button } from "@/components/ui/button";

export type DetectedAgent = {
  id: string;
  name: string;
  kind: "server" | "cli";
  endpoint: string | null;
  path: string | null;
  status: "active" | "installed";
};

interface LocalAgentsSectionProps {
  onUseServer: (name: string, endpoint: string) => void;
}

export function LocalAgentsSection({ onUseServer }: LocalAgentsSectionProps) {
  const [agents, setAgents] = useState<DetectedAgent[]>([]);
  const [loading, setLoading] = useState(false);

  const scan = useCallback(async () => {
    if (!isTauri()) return;
    setLoading(true);
    try {
      const list = await invoke<DetectedAgent[]>("detect_local_agents");
      setAgents(Array.isArray(list) ? list : []);
    } catch {
      setAgents([]);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void scan();
  }, [scan]);

  return (
    <div style={{ display: "grid", gap: 8, marginTop: 10 }}>
      <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
        <span style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 12, fontWeight: 600 }}>
          <Terminal size={13} />
          Agentes locales detectados
        </span>
        <Button type="button" variant="outline" size="sm" onClick={() => void scan()} disabled={loading}>
          <RefreshCw size={12} className={loading ? "ad-spin" : undefined} />
          {loading ? "Buscando…" : "Actualizar"}
        </Button>
      </div>
      {agents.length === 0 ? (
        <p style={{ margin: 0, fontSize: 11.5, color: "var(--muted-foreground)" }}>
          No se detectaron servidores ni agentes locales activos en este equipo.
        </p>
      ) : (
        <div style={{ display: "grid", gap: 6 }}>
          {agents.map((agent) => (
            <div
              key={agent.id}
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 8,
                padding: "6px 10px",
                borderRadius: 8,
                border: "1px solid var(--border)",
                background: "var(--secondary)",
                fontSize: 11.5,
              }}
            >
              <div style={{ minWidth: 0, display: "grid", gap: 1 }}>
                <strong>
                  {agent.name}{" "}
                  <span style={{ fontWeight: 400, color: "var(--muted-foreground)" }}>
                    · {agent.status === "active" ? "Activo" : "Instalado"}
                  </span>
                </strong>
                <span
                  style={{
                    color: "var(--muted-foreground)",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                    fontSize: 10.5,
                  }}
                  title={agent.endpoint ?? agent.path ?? ""}
                >
                  {agent.endpoint ?? agent.path ?? ""}
                </span>
              </div>
              {agent.kind === "server" && agent.endpoint ? (
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  onClick={() => onUseServer(agent.name, agent.endpoint!)}
                >
                  Usar
                </Button>
              ) : (
                <span style={{ fontSize: 10.5, color: "var(--muted-foreground)", flex: "none" }}>
                  CLI detectado
                </span>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
