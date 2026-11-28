import type { Playlist } from "../types";
import { readJson, writeJson } from "../storage";

/** Простое хранилище в localStorage: провайдеры без аккаунта держат плейлисты здесь */
export { readJson, writeJson } from "../storage";

/**
 * Плейлисты сервиса, у которого нет своей учётной записи (SoundCloud).
 * Хранятся в браузере под ключом «<id>.playlists».
 */
export class LocalPlaylists {
  constructor(private providerId: string) {}

  private get key() {
    return `${this.providerId}.playlists`;
  }

  async list(): Promise<Playlist[]> {
    return readJson<Playlist[]>(this.key, []);
  }

  private async save(list: Playlist[]) {
    writeJson(this.key, list);
  }

  async create(name: string): Promise<Playlist> {
    const list = await this.list();
    const pl: Playlist = {
      id: crypto.randomUUID(),
      providerId: this.providerId,
      name,
      trackIds: [],
      updatedAt: Date.now(),
    };
    list.push(pl);
    await this.save(list);
    return pl;
  }

  async rename(id: string, name: string) {
    const list = await this.list();
    const p = list.find((x) => x.id === id);
    if (p) {
      p.name = name;
      p.updatedAt = Date.now();
      await this.save(list);
    }
  }

  async remove(id: string) {
    await this.save((await this.list()).filter((p) => p.id !== id));
  }

  async setTracks(id: string, trackIds: string[]) {
    const list = await this.list();
    const p = list.find((x) => x.id === id);
    if (p) {
      p.trackIds = trackIds;
      p.updatedAt = Date.now();
      await this.save(list);
    }
  }
}
