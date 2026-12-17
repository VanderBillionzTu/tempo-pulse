/**
 * 音频模块：BGM 从应用数据目录加载（bgm.mp3 / bgm.m4a / bgm.wav，无文件则静音），
 * 射击、命中、爆炸、跳跃、受伤与结束音效使用 Web Audio 现场合成。
 */

import { convertFileSrc } from "@tauri-apps/api/core";

export class GameAudio {
  private ctx: AudioContext | null = null;
  private bgm: HTMLAudioElement | null = null;
  private noiseBuffer: AudioBuffer | null = null;
  private muted = false;
  private paused = false;
  private destroyed = false;

  /** 首次用户交互后解锁音频上下文与 BGM 自动播放 */
  unlock() {
    if (this.destroyed) return;
    if (!this.ctx) {
      this.ctx = new AudioContext();
    }
    if (this.ctx.state === "suspended") {
      void this.ctx.resume();
    }
    if (this.bgm && this.bgm.paused && !this.paused && !this.muted) {
      void this.bgm.play().catch(() => {});
    }
  }

  /** 按外部已探测到的路径加载 BGM；无路径或加载失败保持静音 */
  async loadBgm(bgmPath: string | null): Promise<boolean> {
    if (!bgmPath || this.destroyed) return false;

    const audio = new Audio(convertFileSrc(bgmPath));
    audio.loop = true;
    audio.volume = 0.65;

    const loaded = await new Promise<HTMLAudioElement | null>((resolve) => {
      const done = (val: HTMLAudioElement | null) => {
        audio.oncanplaythrough = null;
        audio.onerror = null;
        resolve(val);
      };
      audio.oncanplaythrough = () => done(audio);
      audio.onerror = () => done(null);
      audio.load();
    });

    if (!loaded || this.destroyed) {
      audio.pause();
      return false;
    }

    this.bgm = loaded;
    this.bgm.muted = this.muted;
    if (!this.muted && !this.paused) {
      void loaded.play().catch(() => {});
    }
    return true;
  }

  setPaused(paused: boolean) {
    this.paused = paused;
    if (!this.bgm) return;
    if (paused) {
      this.bgm.pause();
    } else if (!this.muted && !this.destroyed) {
      void this.bgm.play().catch(() => {});
    }
  }

  setMuted(muted: boolean) {
    this.muted = muted;
    if (this.bgm) {
      this.bgm.muted = muted;
      if (!muted && !this.paused && this.bgm.paused && !this.destroyed) {
        void this.bgm.play().catch(() => {});
      }
    }
  }

  isMuted() {
    return this.muted;
  }

  /** 单个合成音（durMs 单位为毫秒） */
  private beep(
    type: OscillatorType,
    fromHz: number,
    toHz: number,
    durMs: number,
    gain: number,
    delayMs = 0,
  ) {
    if (!this.ctx || this.muted || this.destroyed) return;
    const t0 = this.ctx.currentTime + delayMs / 1000;
    const durSec = Math.max(0.01, durMs / 1000);
    const osc = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(fromHz, t0);
    osc.frequency.exponentialRampToValueAtTime(Math.max(20, toHz), t0 + durSec);
    g.gain.setValueAtTime(gain, t0);
    g.gain.exponentialRampToValueAtTime(0.0008, t0 + durSec);
    osc.connect(g).connect(this.ctx.destination);
    osc.start(t0);
    osc.stop(t0 + durSec + 0.02);
  }

  /** 短促像素噪声（用于爆炸质感） */
  private noise(durMs: number, gain: number) {
    if (!this.ctx || this.muted || this.destroyed) return;
    if (!this.noiseBuffer) {
      const len = Math.round(this.ctx.sampleRate * 0.25);
      const buf = this.ctx.createBuffer(1, len, this.ctx.sampleRate);
      const ch = buf.getChannelData(0);
      for (let i = 0; i < len; i++) {
        ch[i] = Math.random() * 2 - 1;
      }
      this.noiseBuffer = buf;
    }
    const t0 = this.ctx.currentTime;
    const durSec = Math.max(0.02, durMs / 1000);
    const src = this.ctx.createBufferSource();
    src.buffer = this.noiseBuffer;

    const filter = this.ctx.createBiquadFilter();
    filter.type = "lowpass";
    filter.frequency.setValueAtTime(900, t0);
    filter.frequency.exponentialRampToValueAtTime(160, t0 + durSec);

    const g = this.ctx.createGain();
    g.gain.setValueAtTime(gain, t0);
    g.gain.exponentialRampToValueAtTime(0.0008, t0 + durSec);

    src.connect(filter).connect(g).connect(this.ctx.destination);
    src.start(t0);
    src.stop(t0 + durSec + 0.02);
  }

  shoot() {
    this.beep("square", 820, 220, 55, 0.055);
  }

  hit() {
    this.beep("triangle", 420, 140, 75, 0.09);
  }

  hurt() {
    this.beep("sawtooth", 240, 62, 260, 0.13);
    this.noise(120, 0.08);
  }

  jump() {
    this.beep("square", 230, 520, 110, 0.055);
  }

  explode() {
    this.beep("square", 170, 42, 190, 0.09);
    this.noise(170, 0.11);
  }

  gameover() {
    this.beep("square", 392, 330, 160, 0.1, 0);
    this.beep("square", 330, 262, 180, 0.1, 170);
    this.beep("sawtooth", 262, 110, 360, 0.12, 360);
  }

  destroy() {
    this.destroyed = true;
    this.bgm?.pause();
    this.bgm = null;
    this.noiseBuffer = null;
    void this.ctx?.close().catch(() => {});
    this.ctx = null;
  }
}
