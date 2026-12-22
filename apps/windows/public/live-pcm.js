// The Web Audio context resamples microphone input to 16 kHz.
class LivePcm extends AudioWorkletProcessor {
  constructor() {
    super();
    this.samples = new Int16Array(1600);
    this.used = 0;
  }
  process(inputs) {
    const channel = inputs[0]?.[0];
    if (!channel) return true;
    for (const sample of channel) {
      this.samples[this.used++] = Math.max(-32768, Math.min(32767, Math.round(sample * 32768)));
      if (this.used === this.samples.length) {
        const bytes = this.samples.buffer;
        this.port.postMessage(bytes, [bytes]);
        this.samples = new Int16Array(1600);
        this.used = 0;
      }
    }
    return true;
  }
}
registerProcessor("live-pcm", LivePcm);
