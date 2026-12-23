// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { FilesetResolver, GestureRecognizer } from "@mediapipe/tasks-vision";

async function load() {
  const base = new URL("/mediapipe/", self.location.href).href;
  const files = await FilesetResolver.forVisionTasks(base.slice(0, -1), true);
  return GestureRecognizer.createFromOptions(files, {
    baseOptions: { modelAssetPath: base + "gesture_recognizer.task", delegate: "CPU" },
    runningMode: "VIDEO", numHands: 1,
  });
}

const model = load();
model.then(() => self.postMessage({ ready: true })).catch(() => self.postMessage({ error: true }));

self.onmessage = async ({ data: { bitmap, time } }) => {
  try {
    const result = (await model).recognizeForVideo(bitmap, time);
    const best = result.gestures[0]?.[0];
    self.postMessage({
      time, points: result.landmarks[0] ?? [],
      label: best?.score >= 0.6 ? best.categoryName : "None",
    });
  } catch {
    self.postMessage({ error: true });
  } finally {
    bitmap.close();
  }
};
