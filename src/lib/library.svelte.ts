import type { Playlist, Track } from "./types";
import { providers, getProvider, yandex, spotify, ytAccount, ytmusic, soundcloud } from "./providers/registry";
import { readJson, writeJson } from "./storage";

/** Ключи треков, которые пользователь убрал из библиотеки */
const REMOVED_KEY = "library.removed";

/** Библиотека и плейлисты всех подключённых сервисов */
class Library {
  tracks = $state<Track[]>([]);
  playlists = $state<Playlist[]>([]);
  scanning = $state(false);
  error = $state<string | null>(null);
  /** Ключи треков, убранных из библиотеки: они не появляются снова при синхронизации */
  removed = $state<string[]>(readJson<string[]>(REMOVED_KEY, []));

  private byKey = $derived(new Map(this.tracks.map((t) => [`${t.providerId}:${t.id}`, t])));
  /** Треки, найденные в каталоге сервиса (поиск, исполнители, альбомы), которых нет в библиотеке */
  private known = new Map<string, Track>();
  private removedSet = $derived(new Set(this.removed));

  remember(tracks: Track[]) {
    for (const t of tracks) this.known.set(`${t.providerId}:${t.id}`, t);
  }

  async init() {
    const all: Track[] = [];
    const lists: Playlist[] = [];
    for (const p of providers) {
      all.push(...(await p.getLibrary()));
      lists.push(...(await p.listPlaylists()));
    }
    this.tracks = all.filter((t) => !this.removedSet.has(`${t.providerId}:${t.id}`));
    this.playlists = lists;
    // Яндекс: проверяем сохранённый вход и подтягиваем свежие данные, не блокируя запуск
    if (yandex.isConnected()) {
      yandex.restore().then((ok) => {
        if (ok) this.refresh("yandex");
      });
    }
    // Spotify: тот же порядок — сначала восстанавливаем токен, потом синхронизация
    spotify.watch();
    if (spotify.isConnected()) {
      spotify.restore().then((ok) => {
        if (ok) this.refresh("spotify");
      });
    }
    // YouTube Music: аккаунт подхватывается при входе, данные забираем сразу
    if (ytAccount.account) {
      this.refresh("ytmusic");
    }
    // SoundCloud: так же — если аккаунт подключён, забираем «Мне нравится»
    if (soundcloud.account?.connected) {
      this.refresh("soundcloud");
    }
  }

  /** Перечитать библиотеку: всех сервисов или одного */
  async refresh(only?: string) {
    this.scanning = true;
    this.error = null;
    const errors: string[] = [];
    const fresh = new Map<string, Track[]>();
    for (const p of providers) {
      if (only && p.id !== only) continue;
      if (!p.isConnected()) {
        fresh.set(p.id, []);
        continue;
      }
      try {
        fresh.set(p.id, await p.refreshLibrary());
      } catch (e) {
        errors.push(`${p.name}: ${e}`);
      }
    }
    // Треки сервисов, которые не обновлялись (или упали с ошибкой), остаются как были
    this.tracks = [
      ...this.tracks.filter((t) => !fresh.has(t.providerId)),
      ...[...fresh.values()].flat(),
    ].filter((t) => !this.removedSet.has(`${t.providerId}:${t.id}`));
    await this.reloadPlaylists();
    if (errors.length) this.error = errors.join("\n");
    this.scanning = false;
  }

  /** Убран ли трек из библиотеки */
  isRemoved(track: Track): boolean {
    return this.removedSet.has(`${track.providerId}:${track.id}`);
  }

  /**
   * Убирает треки из общей библиотеки
   *
   * Файл на диске и запись в аккаунте сервиса остаются на месте — исчезает
   * только сам трек в списке. Помеченные треки не возвращаются при
   * синхронизации.
   */
  removeTracks(tracks: Track[]) {
    if (!tracks.length) return;
    const keys = tracks.map((t) => `${t.providerId}:${t.id}`);
    this.removed = [...new Set([...this.removed, ...keys])];
    writeJson(REMOVED_KEY, this.removed);
    this.tracks = this.tracks.filter((t) => !keys.includes(`${t.providerId}:${t.id}`));
    // Убранный трек не должен всплывать и в поиске
    for (const k of keys) this.known.delete(k);
  }

  /** Убрать из памяти данные отключённого сервиса */
  forget(providerId: string) {
    this.tracks = this.tracks.filter((t) => t.providerId !== providerId);
    this.playlists = this.playlists.filter((p) => p.providerId !== providerId);
  }

  find(providerId: string, id: string) {
    const k = `${providerId}:${id}`;
    // Убранный из библиотеки трек больше не находится
    if (this.removedSet.has(k)) return undefined;
    return this.byKey.get(k) ?? this.known.get(k);
  }

  playlistTracks(pl: Playlist): Track[] {
    return pl.trackIds.map((id) => this.find(pl.providerId, id)).filter((t): t is Track => !!t);
  }

  private async reloadPlaylists() {
    const lists: Playlist[] = [];
    for (const p of providers) lists.push(...(await p.listPlaylists()));
    this.playlists = lists;
  }

  async createPlaylist(name: string, providerId = "local"): Promise<Playlist | null> {
    let created: Playlist | null = null;
    await this.guard(async () => {
      created = await getProvider(providerId).createPlaylist(name);
    });
    return created;
  }

  renamePlaylist(pl: Playlist, name: string) {
    return this.guard(() => getProvider(pl.providerId).renamePlaylist(pl.id, name));
  }

  deletePlaylist(pl: Playlist) {
    return this.guard(() => getProvider(pl.providerId).deletePlaylist(pl.id));
  }

  /** Выполняет операцию с плейлистом и показывает ошибку, если сервис её не принял */
  private async guard(fn: () => Promise<void>) {
    this.error = null;
    try {
      await fn();
    } catch (e) {
      this.error = String(e);
    }
    await this.reloadPlaylists();
  }

  addToPlaylist(pl: Playlist, track: Track) {
    if (track.providerId !== pl.providerId) {
      this.error = "Трек и плейлист из разных сервисов";
      return Promise.resolve();
    }
    if (pl.trackIds.includes(track.id)) return Promise.resolve();
    this.remember([track]);
    return this.guard(() => getProvider(pl.providerId).setPlaylistTracks(pl.id, [...pl.trackIds, track.id]));
  }

  removeFromPlaylist(pl: Playlist, track: Track) {
    return this.guard(() =>
      getProvider(pl.providerId).setPlaylistTracks(pl.id, pl.trackIds.filter((id) => id !== track.id)),
    );
  }

  moveInPlaylist(pl: Playlist, from: number, to: number) {
    const ids = [...pl.trackIds];
    if (to < 0 || to >= ids.length) return Promise.resolve();
    const [x] = ids.splice(from, 1);
    ids.splice(to, 0, x);
    return this.guard(() => getProvider(pl.providerId).setPlaylistTracks(pl.id, ids));
  }
}

export const library = new Library();
