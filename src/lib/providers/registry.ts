import type { MusicProvider } from "./provider";
import { LocalProvider } from "./local";
import { YandexProvider } from "./yandex.svelte";
import { SoundCloudProvider } from "./soundcloud.svelte";
import { SpotifyProvider } from "./spotify.svelte";
import { YtMusicProvider, ytProviderRef } from "./ytmusic.svelte";

export { ytAccount } from "./ytmusic.svelte";

export const yandex = new YandexProvider();
export const soundcloud = new SoundCloudProvider();
export const spotify = new SpotifyProvider();
export const ytmusic = new YtMusicProvider();
// Провайдер нужен модулю аккаунта, чтобы чистить данные при выходе
ytProviderRef.current = ytmusic;

/** Все подключаемые сервисы. Новый адаптер достаточно добавить в этот список. */
export const providers: MusicProvider[] = [new LocalProvider(), yandex, soundcloud, spotify, ytmusic];

/** Сервисы, для которых адаптер ещё предстоит написать (показываются на странице «Сервисы») */
export const plannedProviders = [
  { name: "ВКонтакте", note: "С сентября 2026 ВК закрыл аудио для сторонних приложений. Музыку можно перенести в Яндекс: «Яндекс Музыка» → «Импорт из ВК»." },
];

export function getProvider(id: string): MusicProvider {
  const p = providers.find((x) => x.id === id);
  if (!p) throw new Error(`Сервис ${id} не подключён`);
  return p;
}
