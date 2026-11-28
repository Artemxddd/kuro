import type { Track } from "./types";
import { searchSoundCloud } from "./providers/soundcloud.svelte";
import { searchYtMusic } from "./providers/ytmusic.svelte";
import { searchSpotify } from "./providers/spotify.svelte";
import { soundcloud, spotify } from "./providers/registry";

/** Источники, которые ищутся в общем поиске */
export interface RemoteSource {
  id: string;
  name: string;
  /** Готов ли источник к поиску (нужен вход или нет) */
  ready: () => boolean;
  search: (query: string) => Promise<Track[]>;
}

export const remoteSources: RemoteSource[] = [
  {
    id: "soundcloud",
    name: "SoundCloud",
    ready: () => true,
    search: async (q) => {
      const tracks = await searchSoundCloud(q, 20);
      soundcloud.remember(tracks);
      return tracks;
    },
  },
  {
    id: "ytmusic",
    name: "YouTube Music",
    ready: () => true,
    search: (q) => searchYtMusic(q, 20),
  },
  {
    id: "spotify",
    name: "Spotify",
    ready: () => spotify.isConnected(),
    search: (q) => searchSpotify(q),
  },
];

export interface RemoteResults {
  source: RemoteSource;
  tracks: Track[];
  error: string;
  loading: boolean;
}

/** Ищет во всех готовых источниках сразу */
export async function searchAll(query: string): Promise<RemoteResults[]> {
  const sources = remoteSources.filter((s) => s.ready());
  const settled = await Promise.all(
    sources.map(async (source) => {
      try {
        const tracks = await source.search(query);
        return { source, tracks, error: "", loading: false };
      } catch (e) {
        return { source, tracks: [] as Track[], error: String(e), loading: false };
      }
    }),
  );
  return settled;
}
