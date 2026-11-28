import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import type { PlayerCommand, PlayerState, RepeatMode, Track } from "./types";
import { getProvider, yandex, ytmusic, soundcloud, spotify } from "./providers/registry";
import { applyNative, settings, saveSettings, widgetAppearance } from "./settings.svelte";
import { engine } from "./audio";
import { lyrics } from "./lyrics.svelte";
import { storeKey } from "./storage";
import { cache } from "./cache.svelte";
import { mix } from "./mix.svelte";

const SESSION_KEY = "session.v1";

function shuffled<T>(arr: T[]): T[] {
  const a = [...arr];
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

const sameTrack = (a: Track | null | undefined, b: Track | null | undefined) =>
  !!a && !!b && a.id === b.id && a.providerId === b.providerId;

/**
 * Плеер живёт в основном окне (оно не уничтожается, а прячется в трей).
 * Виджет только показывает состояние и шлёт команды через события.
 */
class Player {
  queue = $state<Track[]>([]);
  index = $state(-1);
  playing = $state(false);
  position = $state(0);
  duration = $state(0);
  volume = $state(settings.volume);
  muted = $state(false);
  repeat = $state<RepeatMode>("off");
  shuffle = $state(false);
  cover = $state<string | null>(null);
  error = $state<string | null>(null);
  /** Сейчас играет трек из офлайн-кэша */
  offline = $state(false);
  /** Таймер сна: выкл / до времени / после текущего трека */
  sleepMode = $state<"off" | "time" | "track">("off");
  sleepUntil = $state(0);

  current = $derived(this.index >= 0 ? (this.queue[this.index] ?? null) : null);
  liked = $derived(this.current?.providerId === "yandex" ? yandex.likes.includes(this.current.id) : false);
  canLike = $derived(this.current?.providerId === "yandex" && !!yandex.account);

  /** Точное время воспроизведения: событие timeupdate срабатывает слишком редко для подсветки слов */
  get live() {
    return this.audio.currentTime || this.position;
  }

  private original: Track[] = [];
  private audio = new Audio();
  /** Проигрыватель HLS (SoundCloud), живёт только пока играет такой поток */
  private hls: import("hls.js").default | null = null;
  private lastBroadcast = 0;
  private lastSave = 0;
  private lastCommand = { action: "", at: 0 };
  private failures = 0;
  private fading = false;
  private sleepTimer: ReturnType<typeof setTimeout> | undefined;
  private resumeAt = 0;
  /** Пользователь хочет, чтобы играло (а не просто загружен трек после перезапуска) */
  private wantPlay = false;

  /** Меняет состояние «играет» и сообщает ядру: от этого зависит, показывать ли виджет при наведении */
  private setPlaying(value: boolean) {
    if (this.playing === value) return;
    this.playing = value;
    invoke("set_player_playing", { playing: value }).catch(() => {});
  }

  async init() {
    const a = this.audio;
    // Звук идёт через протокол stream:// с CORS, поэтому его можно пропускать через эквалайзер
    a.crossOrigin = "anonymous";
    a.preload = "auto";
    engine.attach(a);
    engine.apply(settings.eq);
    a.volume = this.volume;
    a.addEventListener("play", () => {
      engine.resume();
      this.setPlaying(true);
      // Трек начал играть — запоминаем его в истории: по ней «Мой эфир»
      // понимает, что слушают сейчас
      if (this.current) mix.record(this.current);
      this.broadcast();
    });
    a.addEventListener("pause", () => { if (!this.fading) { this.setPlaying(false); this.broadcast(); this.saveSession(); } });
    a.addEventListener("loadedmetadata", () => {
      this.duration = a.duration || this.current?.duration || 0;
      if (this.resumeAt) {
        a.currentTime = Math.min(this.resumeAt, Math.max(0, this.duration - 1));
        this.position = a.currentTime;
        this.resumeAt = 0;
      }
      this.broadcast();
    });
    a.addEventListener("timeupdate", () => {
      this.position = a.currentTime;
      if (Date.now() - this.lastBroadcast > 500) this.broadcast();
      if (Date.now() - this.lastSave > 5000) this.saveSession();
    });
    a.addEventListener("playing", () => { this.failures = 0; this.error = null; });
    a.addEventListener("ended", () => this.onEnded());
    a.addEventListener("error", () => this.onError());

    await listen<PlayerCommand>("player-command", (e) => this.handle(e.payload));
    await listen<string>("hotkey", (e) => {
      this.handle({ action: e.payload } as PlayerCommand);
      if (settings.widget.showOnHotkey) invoke("show_widget");
    });
    // Булавка на виджете: закрепить/открепить
    await listen<boolean>("widget-pin", (e) => {
      settings.widget.pinned = e.payload;
      saveSettings();
      applyNative();
    });
    // Виджет выключили кнопкой на нём самом или включили снова из трея / горячей клавишей
    await listen<boolean>("widget-enabled", (e) => {
      settings.widget.enabled = e.payload;
      saveSettings();
      applyNative();
    });
    await listen("widget-ready", () => {
      emit("widget-settings", widgetAppearance());
      this.broadcast();
    });

    const ms = navigator.mediaSession;
    if (ms) {
      ms.setActionHandler("play", () => this.handle({ action: "play-pause" }));
      ms.setActionHandler("pause", () => this.handle({ action: "play-pause" }));
      ms.setActionHandler("nexttrack", () => this.handle({ action: "next" }));
      ms.setActionHandler("previoustrack", () => this.handle({ action: "prev" }));
    }
    if (settings.playback.resume) this.restoreSession();
    await applyNative();
  }

  snapshot(): PlayerState {
    return {
      track: this.current ? $state.snapshot(this.current) : null,
      cover: this.cover,
      playing: this.playing,
      position: this.position,
      duration: this.duration,
      volume: this.volume,
      muted: this.muted,
      repeat: this.repeat,
      shuffle: this.shuffle,
      liked: this.liked,
      canLike: this.canLike,
      offline: this.offline,
      lyric: settings.widget.showLyrics ? lyrics.lineAt(this.position) : "",
    };
  }

  broadcast() {
    this.lastBroadcast = Date.now();
    emit("player-state", this.snapshot());
  }

  /** Команда из виджета, горячей клавиши или интерфейса */
  handle(cmd: PlayerCommand) {
    // Защита от двойного срабатывания (медиаклавиша + системная панель)
    const now = Date.now();
    if (cmd.action !== "volume" && cmd.action !== "seek") {
      if (this.lastCommand.action === cmd.action && now - this.lastCommand.at < 200) return;
      this.lastCommand = { action: cmd.action, at: now };
    }
    switch (cmd.action) {
      case "play-pause": return this.togglePlay();
      case "next": return this.next(true);
      case "prev": return this.prev();
      case "toggle-repeat": return this.cycleRepeat();
      case "toggle-shuffle": return this.toggleShuffle();
      case "toggle-mute": return this.toggleMute();
      case "toggle-like": return this.toggleLike();
      case "volume-up": return this.setVolume(this.volume + 0.05);
      case "volume-down": return this.setVolume(this.volume - 0.05);
      case "volume": return this.setVolume(cmd.value);
      case "seek": return this.seek(cmd.value);
    }
  }

  // ---------- Очередь ----------

  /** Начать играть список треков с указанного */
  playList(tracks: Track[], start = 0) {
    if (!tracks.length) return;
    this.original = [...tracks];
    const first = tracks[start];
    if (this.shuffle) {
      this.queue = [first, ...shuffled(tracks.filter((_, i) => i !== start))];
      this.index = 0;
    } else {
      this.queue = [...tracks];
      this.index = start;
    }
    this.load(true);
  }

  jumpTo(i: number) {
    if (i < 0 || i >= this.queue.length) return;
    this.index = i;
    this.load(true);
  }

  /** Поставить трек сразу после текущего */
  playNext(track: Track) {
    if (!this.current) return this.playList([track]);
    const q = this.queue.filter((t, i) => i <= this.index || !sameTrack(t, track));
    q.splice(this.index + 1, 0, track);
    this.queue = q;
    this.original.push(track);
    this.saveSession();
  }

  /** Добавить трек в конец очереди */
  enqueue(track: Track) {
    if (!this.current) return this.playList([track]);
    this.queue = [...this.queue, track];
    this.original.push(track);
    this.saveSession();
  }

  removeAt(i: number) {
    if (i === this.index) return this.next(true);
    const q = [...this.queue];
    q.splice(i, 1);
    this.queue = q;
    if (i < this.index) this.index--;
    this.saveSession();
  }

  /** Убрать всё, что идёт после текущего трека */
  clearUpcoming() {
    this.queue = this.queue.slice(0, this.index + 1);
    this.saveSession();
  }

  // ---------- Воспроизведение ----------

  private async load(autoplay: boolean) {
    const track = this.current;
    if (!track) return;
    this.wantPlay = autoplay;
    this.position = 0;
    this.duration = track.duration;
    this.cover = track.cover ?? null;
    lyrics.load(track);
    try {
      const provider = getProvider(track.providerId);
      // Сохранённый трек играет с диска — интернет не нужен
      const local = cache.urlFor(track);
      if (local) {
        this.detachHls();
        this.audio.src = local;
        this.offline = true;
      } else {
        this.offline = false;
        const stream = await provider.getStream(track);
        if (stream.kind === "hls") {
          await this.attachHls(stream.url);
        } else {
          this.detachHls();
          this.audio.src = stream.url;
        }
      }
      this.audio.volume = this.volume;
      if (autoplay) await this.audio.play().catch(() => {});
      provider.getCover?.(track).then((c) => {
        if (sameTrack(this.current, track)) {
          this.cover = c;
          this.updateMediaSession();
          this.broadcast();
        }
      });
    } catch (e) {
      this.error = String(e);
    }
    this.updateMediaSession();
    this.broadcast();
    this.saveSession();
    if (autoplay && settings.widget.showOnTrackChange) invoke("show_widget");
  }

  /** Поток с манифестом HLS: играет через hls.js (MediaSource) */
  private async attachHls(url: string) {
    this.detachHls();
    try {
      const { default: Hls } = await import("hls.js");
      if (!Hls.isSupported()) {
        // Встроенной поддержки HLS в WebView2 нет, но на всякий случай пробуем напрямую
        this.audio.src = url;
        return;
      }
      const hls = new Hls({ enableWorker: true, lowLatencyMode: false });
      hls.on(Hls.Events.ERROR, (_e, data) => {
        if (data.fatal) this.error = `Не удалось воспроизвести поток: ${data.details}`;
      });
      hls.loadSource(url);
      hls.attachMedia(this.audio);
      this.hls = hls;
    } catch (e) {
      this.error = String(e);
    }
  }

  /** Отключает hls.js, когда играет обычный файл */
  private detachHls() {
    if (!this.hls) return;
    try {
      this.hls.destroy();
    } catch {
      /* уже уничтожен */
    }
    this.hls = null;
  }

  private updateMediaSession() {
    const t = this.current;
    if (!navigator.mediaSession || !t) return;
    navigator.mediaSession.metadata = new MediaMetadata({
      title: t.title,
      artist: t.artist,
      album: t.album,
      artwork: this.cover ? [{ src: this.cover }] : [],
    });
  }

  /** Плавно меняет громкость элемента audio */
  private fade(from: number, to: number, ms: number) {
    return new Promise<void>((resolve) => {
      const start = performance.now();
      const step = (now: number) => {
        const k = Math.min(1, (now - start) / ms);
        this.audio.volume = Math.max(0, Math.min(1, from + (to - from) * k));
        if (k < 1) requestAnimationFrame(step);
        else resolve();
      };
      requestAnimationFrame(step);
    });
  }

  async togglePlay() {
    if (!this.current) {
      if (this.queue.length) { this.index = 0; this.load(true); }
      return;
    }
    const smooth = settings.playback.smoothPause && !this.muted;
    if (this.audio.paused) {
      this.wantPlay = true;
      if (smooth) this.audio.volume = 0;
      await this.audio.play().catch(() => {});
      if (smooth) await this.fade(0, this.volume, 220);
    } else if (smooth) {
      this.fading = true;
      this.setPlaying(false);
      this.broadcast();
      await this.fade(this.audio.volume, 0, 200);
      this.audio.pause();
      this.audio.volume = this.volume;
      this.fading = false;
      this.saveSession();
    } else {
      this.audio.pause();
    }
  }

  next(manual: boolean) {
    if (!this.queue.length) return;
    if (this.index < this.queue.length - 1) {
      this.index++;
    } else if (manual || this.repeat === "all") {
      this.index = 0;
    } else {
      this.audio.pause();
      this.audio.currentTime = 0;
      return;
    }
    this.load(true);
  }

  prev() {
    if (!this.queue.length) return;
    // Как в большинстве плееров: если трек играет дольше 3 секунд, он начинается сначала
    if (this.audio.currentTime > 3 || (this.index === 0 && this.repeat !== "all")) {
      this.seek(0);
      return;
    }
    this.index = this.index > 0 ? this.index - 1 : this.queue.length - 1;
    this.load(true);
  }

  private onEnded() {
    if (this.sleepMode === "track") {
      this.setSleep("off");
      this.audio.currentTime = 0;
      return;
    }
    if (this.repeat === "one") {
      this.audio.currentTime = 0;
      this.audio.play().catch(() => {});
    } else {
      this.next(false);
    }
  }

  private onError() {
    if (!this.current || !this.audio.src) return;
    this.error = `Не удалось воспроизвести: ${this.current.title}`;
    this.failures++;
    // Пропускаем битый файл, но не уходим в бесконечный цикл и не запускаем музыку сами после перезапуска
    if (this.wantPlay && this.failures < this.queue.length) setTimeout(() => this.next(false), 800);
  }

  seek(sec: number) {
    if (!this.current) return;
    const d = this.duration || this.audio.duration || 0;
    this.audio.currentTime = Math.max(0, Math.min(sec, d || sec));
    this.position = this.audio.currentTime;
    this.broadcast();
  }

  setVolume(v: number) {
    this.volume = Math.round(Math.max(0, Math.min(1, v)) * 100) / 100;
    if (!this.fading) this.audio.volume = this.volume;
    if (this.volume > 0 && this.muted) this.toggleMute();
    settings.volume = this.volume;
    saveSettings();
    this.broadcast();
  }

  toggleMute() {
    this.muted = !this.muted;
    this.audio.muted = this.muted;
    this.broadcast();
  }

  cycleRepeat() {
    this.repeat = this.repeat === "off" ? "all" : this.repeat === "all" ? "one" : "off";
    this.broadcast();
    this.saveSession();
  }

  toggleShuffle() {
    const cur = this.current;
    this.shuffle = !this.shuffle;
    if (cur) {
      if (this.shuffle) {
        this.queue = [cur, ...shuffled(this.original.filter((t) => !sameTrack(t, cur)))];
        this.index = 0;
      } else {
        this.queue = [...this.original];
        this.index = Math.max(0, this.original.findIndex((t) => sameTrack(t, cur)));
      }
    }
    this.broadcast();
    this.saveSession();
  }

  // ---------- Лайки (Яндекс Музыка, YouTube Music, SoundCloud, Spotify) ----------

  /** Ставит или снимает отметку «Мне нравится» (в отличие от toggle — не переключает) */
  async setLike(track: Track, like: boolean) {
    try {
      if (track.providerId === "yandex") await yandex.setLiked(track, like);
      else if (track.providerId === "ytmusic") await ytmusic.setLiked(track, like);
      else if (track.providerId === "soundcloud") await soundcloud.setLiked(track, like);
      else if (track.providerId === "spotify") await spotify.setLiked(track, like);
      else return;
    } catch (e) {
      this.error = String(e);
      return;
    }
    // Если включено — любимые треки сами уходят в оффлайн-кэш
    if (settings.cacheLikes) {
      if (like) void cache.add(track);
      else void cache.remove(track);
    }
    this.broadcast();
  }

  async toggleLike(track: Track | null = this.current) {
    if (!track) return;
    await this.setLike(track, !this.isLiked(track));
  }

  /** Отмечен ли трек как «Мне нравится» */
  isLiked(track: Track): boolean {
    if (track.providerId === "yandex") return yandex.likes.includes(track.id);
    if (track.providerId === "ytmusic") return ytmusic.likes.includes(track.id);
    if (track.providerId === "soundcloud") return soundcloud.likes.includes(track.id);
    if (track.providerId === "spotify") return spotify.liked.includes(track.id);
    return false;
  }

  // ---------- Таймер сна ----------

  setSleep(mode: "off" | "track" | number) {
    clearTimeout(this.sleepTimer);
    if (mode === "off" || mode === "track") {
      this.sleepMode = mode;
      this.sleepUntil = 0;
      return;
    }
    this.sleepMode = "time";
    this.sleepUntil = Date.now() + mode * 60_000;
    this.sleepTimer = setTimeout(async () => {
      this.sleepMode = "off";
      if (this.audio.paused) return;
      // Плавно затихаем за 8 секунд и ставим на паузу
      this.fading = true;
      await this.fade(this.audio.volume, 0, 8000);
      this.audio.pause();
      this.audio.volume = this.volume;
      this.fading = false;
      this.setPlaying(false);
      this.broadcast();
    }, mode * 60_000);
  }

  // ---------- Сессия ----------

  private saveSession() {
    if (!settings.playback.resume) return;
    this.lastSave = Date.now();
    try {
      localStorage.setItem(
        storeKey(SESSION_KEY),
        JSON.stringify({
          queue: $state.snapshot(this.queue),
          original: this.original,
          index: this.index,
          position: this.audio.currentTime || this.position,
          shuffle: this.shuffle,
          repeat: this.repeat,
        }),
      );
    } catch {
      /* очередь слишком большая для localStorage: не страшно */
    }
  }

  private restoreSession() {
    try {
      const s = JSON.parse(localStorage.getItem(storeKey(SESSION_KEY)) ?? "null");
      if (!s?.queue?.length || s.index < 0) return;
      this.queue = s.queue;
      this.original = s.original?.length ? s.original : s.queue;
      this.index = Math.min(s.index, s.queue.length - 1);
      this.shuffle = !!s.shuffle;
      this.repeat = s.repeat ?? "off";
      this.resumeAt = s.position ?? 0;
      this.position = this.resumeAt;
      this.load(false);
    } catch {
      /* повреждённая сессия: начинаем с чистого листа */
    }
  }
}

export const player = new Player();
