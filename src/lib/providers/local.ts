import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type { Playlist, Track } from "../types";
import type { MusicProvider, StreamRef } from "./provider";
import { settings } from "../settings.svelte";
import { readJson, writeJson } from "../storage";

interface TrackInfo {
  path: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
}

const LIBRARY_KEY = "local.library";
const PLAYLISTS_KEY = "local.playlists";

/** Музыка из папок на компьютере. Плейлисты хранятся внутри приложения. */
export class LocalProvider implements MusicProvider {
  readonly id = "local";
  readonly name = "Файлы на компьютере";
  readonly description = "MP3, FLAC, OGG, M4A, WAV из выбранных папок";

  private coverCache = new Map<string, string | null>();

  isConnected() {
    return true;
  }

  async getLibrary(): Promise<Track[]> {
    return readJson<Track[]>(LIBRARY_KEY, []);
  }

  async refreshLibrary(): Promise<Track[]> {
    const seen = new Set<string>();
    const tracks: Track[] = [];
    for (const folder of settings.folders) {
      const found = await invoke<TrackInfo[]>("scan_folder", { path: folder });
      for (const t of found) {
        if (seen.has(t.path)) continue;
        seen.add(t.path);
        tracks.push({ id: t.path, providerId: this.id, path: t.path, title: t.title, artist: t.artist, album: t.album, duration: t.duration });
      }
    }
    writeJson(LIBRARY_KEY, tracks);
    return tracks;
  }

  async getStream(track: Track): Promise<StreamRef> {
    // Через протокол stream:// ядра: с ним работает эквалайзер
    return { url: convertFileSrc(`f:${track.path ?? track.id}`, "stream"), kind: "direct" };
  }

  async getCover(track: Track): Promise<string | null> {
    const key = track.path ?? track.id;
    if (this.coverCache.has(key)) return this.coverCache.get(key)!;
    const cover = await invoke<string | null>("get_cover", { path: key }).catch(() => null);
    if (this.coverCache.size > 200) this.coverCache.clear();
    this.coverCache.set(key, cover);
    return cover;
  }

  async listPlaylists(): Promise<Playlist[]> {
    return readJson<Playlist[]>(PLAYLISTS_KEY, []);
  }

  private async save(list: Playlist[]) {
    writeJson(PLAYLISTS_KEY, list);
  }

  async createPlaylist(name: string): Promise<Playlist> {
    const list = await this.listPlaylists();
    const pl: Playlist = { id: crypto.randomUUID(), providerId: this.id, name, trackIds: [], updatedAt: Date.now() };
    list.push(pl);
    await this.save(list);
    return pl;
  }

  async renamePlaylist(id: string, name: string) {
    const list = await this.listPlaylists();
    const pl = list.find((p) => p.id === id);
    if (pl) {
      pl.name = name;
      pl.updatedAt = Date.now();
      await this.save(list);
    }
  }

  async deletePlaylist(id: string) {
    await this.save((await this.listPlaylists()).filter((p) => p.id !== id));
  }

  async setPlaylistTracks(id: string, trackIds: string[]) {
    const list = await this.listPlaylists();
    const pl = list.find((p) => p.id === id);
    if (pl) {
      pl.trackIds = trackIds;
      pl.updatedAt = Date.now();
      await this.save(list);
    }
  }
}
