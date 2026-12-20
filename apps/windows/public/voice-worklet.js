/**
 * AudioWorkletProcessor that downsamples microphone input to 16 kHz mono PCM16
 * and posts fixed 20 ms (320-sample) frames to the main thread.
 */
class AresDiveVoiceProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.targetRate = 16000;
    this.frameSize = 320;
    this.ratio = sampleRate / this.targetRate;
    this.position = 0;
    this.buffer = new Int16Array(this.frameSize);
    this.offset = 0;
    this.prevSample = 0;
    this.running = true;
    this.port.onmessage = (event) => {
      if (event.data && event.data.type === "stop") {
        this.running = false;
      }
    };
  }

  process(inputs) {
    if (!this.running) return false;
    const input = inputs[0];
    if (!input || !input[0] || input[0].length === 0) return true;
    const channel = input[0];
    const len = channel.length;

    // Simple linear-interpolated resampling to 16 kHz mono.
    while (this.position < len) {
      const idx = Math.floor(this.position);
      const frac = this.position - idx;
      const a = idx === 0 ? this.prevSample : channel[idx - 1];
      const b = channel[idx];
      const sample = a + (b - a) * frac;
      const clamped = Math.max(-1, Math.min(1, sample));
      this.buffer[this.offset++] =
        clamped < 0 ? Math.round(clamped * 32768) : Math.round(clamped * 32767);

      if (this.offset >= this.frameSize) {
        const frame = this.buffer;
        this.port.postMessage(
          { type: "frame", pcm: frame.buffer },
          [frame.buffer],
        );
        this.buffer = new Int16Array(this.frameSize);
        this.offset = 0;
      }

      this.position += this.ratio;
    }

    this.prevSample = channel[len - 1];
    this.position -= len;
    return true;
  }
}

registerProcessor("aresdive-voice-processor", AresDiveVoiceProcessor);
