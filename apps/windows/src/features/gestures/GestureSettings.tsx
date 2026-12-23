// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Row } from "../settings/controls";

export function GestureSettings() {
  const [devices, setDevices] = useState<MediaDeviceInfo[]>([]);
  const [error, setError] = useState("");
  const [camera, setCamera] = useState("");
  const [zone, setZone] = useState(70);
  const [pinch, setPinch] = useState(25);
  useEffect(() => {
    const refresh = () => navigator.mediaDevices?.enumerateDevices()
      .then(list => setDevices(list.filter(d => d.kind === "videoinput"))).catch(() => setError("No se detectó la cámara."));
    void refresh();
    navigator.mediaDevices?.addEventListener("devicechange", refresh);
    return () => navigator.mediaDevices?.removeEventListener("devicechange", refresh);
  }, []);
  async function enable(enabled: boolean) {
    setError("");
    try {
      if (enabled) localStorage.setItem("gesture-options", JSON.stringify({ camera, zone, pinch }));
      await invoke("gesture_window", { enabled });
    } catch { setError("No se pudo cambiar el control por gestos."); }
  }
  return <>
    <Row label="Cámara para gestos">
      <select aria-label="Cámara para gestos" value={camera} onChange={e => setCamera(e.target.value)}>
        <option value="">Predeterminada</option>
        {devices.filter(d => d.deviceId).map((d, i) => <option key={d.deviceId} value={d.deviceId}>{d.label || "Cámara " + (i+1)}</option>)}
      </select>
    </Row>
    <Row label={`Zona útil · ${zone}%`}><input aria-label="Zona útil" type="range" min="50" max="100" value={zone} onChange={e => setZone(+e.target.value)} /></Row>
    <Row label={`Umbral de pellizco · ${pinch}%`}><input aria-label="Umbral de pellizco" type="range" min="15" max="40" value={pinch} onChange={e => setPinch(+e.target.value)} /></Row>
    <Row label="Control local por gestos">
      <Button size="sm" onClick={() => void enable(true)}>Activar</Button>
      <Button size="sm" variant="outline" onClick={() => void enable(false)}>Apagar</Button>
    </Row>
    <small role="status">{error || "La cámara solo se usa en este equipo. Apaga y vuelve a activar para aplicar cambios."}</small>
  </>;
}
