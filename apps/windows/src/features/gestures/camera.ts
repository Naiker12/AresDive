// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export async function openCamera(video: HTMLVideoElement, deviceId: string, signal: AbortSignal) {
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: false, video: {
      deviceId: deviceId ? { exact: deviceId } : undefined,
      width: { ideal: 640 }, height: { ideal: 480 }, frameRate: { ideal: 30, max: 30 },
    },
  });
  const close = () => {
    stream.getTracks().forEach(track => track.stop());
    if (video.srcObject === stream) video.srcObject = null;
  };
  if (signal.aborted) return close();
  signal.addEventListener("abort", close, { once: true });
  video.srcObject = stream;
  await video.play();
  return stream.getVideoTracks()[0];
}
