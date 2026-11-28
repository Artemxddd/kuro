/** Эквалайзер и анализатор спектра на Web Audio */

export const EQ_FREQS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const EQ_LABELS = ["32", "64", "125", "250", "500", "1к", "2к", "4к", "8к", "16к"];

export interface EqSettings {
  enabled: boolean;
  preset: string;
  /** Предусиление, дБ */
  preamp: number;
  /** Усиление каждой полосы, дБ (−12…+12) */
  bands: number[];
}

export const EQ_PRESETS: Record<string, { name: string; bands: number[]; preamp?: number }> = {
  flat: { name: "Ровно", bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
  bass: { name: "Больше баса", bands: [6, 5, 4, 2, 0, 0, 0, 0, 0, 0], preamp: -3 },
  bassboost: { name: "Бас-буст", bands: [10, 9, 7, 3, 0, -1, -1, 0, 0, 0], preamp: -6 },
  hiphop: { name: "Хип-хоп", bands: [5, 4, 2, 3, -1, -1, 1, 0, 1, 2], preamp: -3 },
  electronic: { name: "Электроника", bands: [5, 4, 1, 0, -2, 1, 0, 1, 4, 5], preamp: -3 },
  rock: { name: "Рок", bands: [4, 3, 2, 0, -1, -1, 1, 2, 3, 4], preamp: -3 },
  pop: { name: "Поп", bands: [-1, 0, 2, 3, 3, 2, 0, -1, -1, -1], preamp: -2 },
  vocal: { name: "Вокал", bands: [-2, -2, -1, 1, 3, 4, 3, 1, 0, -1], preamp: -2 },
  acoustic: { name: "Акустика", bands: [3, 3, 2, 1, 1, 1, 2, 2, 2, 1], preamp: -2 },
  treble: { name: "Больше высоких", bands: [0, 0, 0, 0, 0, 1, 2, 4, 5, 6], preamp: -3 },
  night: { name: "Ночь", bands: [-3, -2, 0, 1, 2, 2, 1, 0, -2, -4] },
};

export function defaultEq(): EqSettings {
  return { enabled: true, preset: "flat", preamp: 0, bands: [...EQ_PRESETS.flat.bands] };
}

class AudioEngine {
  private ctx: AudioContext | null = null;
  private pre: GainNode | null = null;
  private filters: BiquadFilterNode[] = [];
  analyser: AnalyserNode | null = null;

  /** Подключает элемент audio к цепочке: предусиление → 10 фильтров → анализатор → выход */
  attach(audio: HTMLAudioElement) {
    if (this.ctx) return;
    const ctx = new AudioContext();
    const src = ctx.createMediaElementSource(audio);
    this.pre = ctx.createGain();
    this.filters = EQ_FREQS.map((f, i) => {
      const b = ctx.createBiquadFilter();
      b.type = i === 0 ? "lowshelf" : i === EQ_FREQS.length - 1 ? "highshelf" : "peaking";
      b.frequency.value = f;
      b.Q.value = 1.1;
      return b;
    });
    this.analyser = ctx.createAnalyser();
    this.analyser.fftSize = 2048;
    this.analyser.smoothingTimeConstant = 0.8;
    let node: AudioNode = src;
    for (const n of [this.pre, ...this.filters, this.analyser]) {
      node.connect(n);
      node = n;
    }
    node.connect(ctx.destination);
    this.ctx = ctx;
  }

  /** Браузер приостанавливает звук, пока не было действий пользователя */
  resume() {
    if (this.ctx?.state === "suspended") this.ctx.resume().catch(() => {});
  }

  apply(eq: EqSettings) {
    if (!this.ctx || !this.pre) return;
    const t = this.ctx.currentTime;
    const on = eq.enabled;
    // Пока звук не играет, контекст на паузе и плавный переход не идёт: ставим значения сразу
    const set = (p: AudioParam, v: number) => {
      if (this.ctx!.state === "running") p.setTargetAtTime(v, t, 0.03);
      else p.value = v;
    };
    set(this.pre.gain, on ? Math.pow(10, eq.preamp / 20) : 1);
    this.filters.forEach((f, i) => set(f.gain, on ? (eq.bands[i] ?? 0) : 0));
  }

  /** Амплитуды спектра (0..255) в логарифмической шкале частот, `count` полос */
  spectrum(count: number): number[] {
    const a = this.analyser;
    if (!a || !this.ctx) return new Array(count).fill(0);
    const data = new Uint8Array(a.frequencyBinCount);
    a.getByteFrequencyData(data);
    const nyq = this.ctx.sampleRate / 2;
    const out: number[] = [];
    for (let i = 0; i < count; i++) {
      const f0 = 30 * Math.pow(16000 / 30, i / count);
      const f1 = 30 * Math.pow(16000 / 30, (i + 1) / count);
      const b0 = Math.floor((f0 / nyq) * data.length);
      const b1 = Math.max(b0 + 1, Math.floor((f1 / nyq) * data.length));
      let m = 0;
      for (let b = b0; b < b1 && b < data.length; b++) m = Math.max(m, data[b]);
      out.push(m);
    }
    return out;
  }

  /** Частотная характеристика эквалайзера (дБ) для рисования кривой */
  response(freqs: Float32Array<ArrayBuffer>): Float32Array {
    const total = new Float32Array(freqs.length);
    if (!this.filters.length) return total;
    const mag = new Float32Array(new ArrayBuffer(freqs.length * 4));
    const ph = new Float32Array(new ArrayBuffer(freqs.length * 4));
    for (const f of this.filters) {
      f.getFrequencyResponse(freqs, mag, ph);
      for (let i = 0; i < freqs.length; i++) total[i] += 20 * Math.log10(mag[i] || 1);
    }
    return total;
  }
}

export const engine = new AudioEngine();
