// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//
// Muted-by-default WebAudio AudioWorkletProcessor driven by Rust/WASM `qualia-audio`
// (`SpatialListener::from_pga_motor_blades`, `FlutterQacSynthesizer`, and spatial `.qac` cues).
// Zero synthesis or AudioContext side effects occur until explicit user unmute opt-in.

const SERENE_CEILING_LINEAR = 0.70794576; // -3.0 dBFS ITU-R BS.1770 serene peak ceiling
const RING_CAPACITY = 4096; // Power-of-two stereo ring (~85 ms @ 48 kHz)
const RING_MASK = RING_CAPACITY - 1;

class QualiaAudioProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.muted = true;
    this.gain = 1.0;
    this.ringL = new Float32Array(RING_CAPACITY);
    this.ringR = new Float32Array(RING_CAPACITY);
    this.readIdx = 0;
    this.writeIdx = 0;
    this.lastL = 0.0;
    this.lastR = 0.0;

    this.port.onmessage = (event) => {
      const msg = event && event.data;
      if (!msg || typeof msg !== "object") {
        return;
      }
      if (msg.type === "mute") {
        this.muted = Boolean(msg.muted);
        if (this.muted) {
          this.readIdx = this.writeIdx;
        }
        return;
      }
      if (msg.type === "gain" && typeof msg.gain === "number" && Number.isFinite(msg.gain)) {
        this.gain = Math.max(0.0, Math.min(1.0, msg.gain));
        return;
      }
      if (msg.type === "reset") {
        this.readIdx = 0;
        this.writeIdx = 0;
        this.ringL.fill(0.0);
        this.ringR.fill(0.0);
        return;
      }
      if (msg.type === "pcm" && msg.left && msg.right) {
        const left = msg.left;
        const right = msg.right;
        const len = Math.min(left.length | 0, right.length | 0);
        for (let i = 0; i < len; i += 1) {
          const nextWrite = (this.writeIdx + 1) & RING_MASK;
          if (nextWrite === this.readIdx) {
            this.readIdx = (this.readIdx + 1) & RING_MASK;
          }
          const sl = Number.isFinite(left[i]) ? left[i] : 0.0;
          const sr = Number.isFinite(right[i]) ? right[i] : 0.0;
          this.ringL[this.writeIdx] = sl;
          this.ringR[this.writeIdx] = sr;
          this.writeIdx = nextWrite;
        }
      }
    };
  }

  process(_inputs, outputs) {
    const output = outputs[0];
    if (!output || output.length === 0) {
      return true;
    }
    const chL = output[0];
    const chR = output.length > 1 ? output[1] : null;
    const n = chL.length;

    if (this.muted || this.gain <= 0.0) {
      for (let i = 0; i < n; i += 1) {
        this.lastL *= 0.85;
        this.lastR *= 0.85;
        chL[i] = Math.abs(this.lastL) < 1e-6 ? 0.0 : this.lastL;
        if (chR) {
          chR[i] = Math.abs(this.lastR) < 1e-6 ? 0.0 : this.lastR;
        }
      }
      return true;
    }

    for (let i = 0; i < n; i += 1) {
      let l = 0.0;
      let r = 0.0;
      if (this.readIdx !== this.writeIdx) {
        l = this.ringL[this.readIdx] * this.gain;
        r = this.ringR[this.readIdx] * this.gain;
        this.readIdx = (this.readIdx + 1) & RING_MASK;
      } else {
        // Gentle decay on buffer underrun to prevent clicks.
        l = this.lastL * 0.92;
        r = this.lastR * 0.92;
      }
      if (Math.abs(l) > SERENE_CEILING_LINEAR) {
        l = SERENE_CEILING_LINEAR * Math.tanh(l / SERENE_CEILING_LINEAR);
      }
      if (Math.abs(r) > SERENE_CEILING_LINEAR) {
        r = SERENE_CEILING_LINEAR * Math.tanh(r / SERENE_CEILING_LINEAR);
      }
      chL[i] = l;
      if (chR) {
        chR[i] = r;
      }
      this.lastL = l;
      this.lastR = r;
    }
    return true;
  }
}

registerProcessor("qualia-audio-processor", QualiaAudioProcessor);
