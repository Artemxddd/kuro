import { invoke } from "@tauri-apps/api/core";

/**
 * Сеть: прокси и проверка доступности сервисов.
 *
 * Браузер ходит в интернет через системный прокси (его включает VPN), а
 * обычный HTTP-клиент — нет. Из-за этого YouTube и SoundCloud выглядят
 * недоступными, хотя в браузере открываются. Здесь прокси задаётся один раз
 * и применяется ко всем запросам приложения.
 */

const KEY = "net.proxy";
const COOKIES_KEY = "net.cookies";

export interface ProxyInfo {
  /** Прокси, который сейчас применяется */
  url: string | null;
  /** Прокси, найденный в настройках Windows */
  detected: string | null;
  /** Отвечает ли найденный прокси */
  detectedAlive: boolean;
}

export interface NetStatus {
  service: string;
  ok: boolean;
  note: string;
}

export const net = $state({
  /** Адрес прокси из настроек (пусто — прямые соединения) */
  url: localStorage.getItem(KEY) ?? "",
  /** Адрес, найденный в настройках Windows */
  detected: null as string | null,
  /** Отвечает ли найденный прокси */
  detectedAlive: false,
  /** Файл cookies (cookies.txt) для YouTube */
  cookies: localStorage.getItem(COOKIES_KEY) ?? "",
});

/** Применяет настройки сети при запуске приложения */
export async function initNetwork() {
  try {
    const info = await invoke<ProxyInfo>("proxy_info");
    net.detected = info.detected;
    net.detectedAlive = info.detectedAlive;
    const saved = localStorage.getItem(KEY) ?? "";
    if (saved) {
      // Пользователь выбрал прокси сам — применяем его
      net.url = saved;
      await invoke("proxy_set", { url: saved });
    } else if (info.url) {
      // Ядро уже подхватило системный прокси (VPN включён в Windows)
      net.url = info.url;
    }
    // Файл cookies для YouTube, если он был задан раньше
    const cookies = localStorage.getItem(COOKIES_KEY) ?? "";
    if (cookies) {
      await invoke("yt_cookies_set", { path: cookies });
    }
  } catch {
    /* сеть не настроена — работаем напрямую */
  }
}

/** Включает или выключает прокси */
export async function setProxy(url: string) {
  const value = url.trim();
  net.url = value;
  if (value) localStorage.setItem(KEY, value);
  else localStorage.removeItem(KEY);
  await invoke("proxy_set", { url: value || null });
}

/**
 * Задаёт файл cookies (cookies.txt) для YouTube
 *
 * Файл выгружается из браузера расширением «Get cookies.txt LOCALLY».
 * С ним YouTube перестаёт просить подтверждение «я не робот»: запросы
 * идут от имени вошедшего в Google пользователя.
 */
export async function setCookies(path: string) {
  const value = path.trim();
  net.cookies = value;
  if (value) localStorage.setItem(COOKIES_KEY, value);
  else localStorage.removeItem(COOKIES_KEY);
  await invoke("yt_cookies_set", { path: value || null });
}

/** Проверяет, отвечают ли сервисы, и объясняет, что мешает */
export async function checkNetwork(): Promise<NetStatus[]> {
  try {
    return await invoke<NetStatus[]>("net_check");
  } catch (e) {
    return [
      {
        service: "Проверка",
        ok: false,
        note: "Не удалось выполнить проверку: " + String(e),
      },
    ];
  }
}
