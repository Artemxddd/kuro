/**
 * Предпросмотр мобильного интерфейса KURO в браузере.
 *
 * Настоящее ядро в браузере не работает, поэтому скрипт подменяет вызовы
 * Tauri подставными данными: видно, как выглядит экран с настоящими
 * треками, плейлистами и текстом песни.
 *
 * Запуск:
 *   cd apk && npm run dev            (в отдельном окне)
 *   node scripts/preview.mjs http://localhost:1425/ ../docs/img/mobile
 */
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const BASE = process.argv[2] || "http://localhost:1425/";
const OUT = process.argv[3] || "../docs/img/mobile";
const PORT = 9333;
const CHROME =
  process.env.CHROME_PATH || "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe";
const W = 390;
const H = 844;

/** Подставные данные: треки, плейлисты и текст песни */
const MOCK = `
(() => {
  const tracks = [
    { id: "1", providerId: "ytmusic", title: "Кино", artist: "Монеточка", album: "90-е", duration: 214, cover: "" },
    { id: "2", providerId: "soundcloud", title: "Every You Every Me", artist: "Ruslan", album: "EP", duration: 198, cover: "" },
    { id: "3", providerId: "ytmusic", title: "Дыхание", artist: "Ruslan", album: "Полдень", duration: 231, cover: "" },
    { id: "4", providerId: "soundcloud", title: "Northern Lights", artist: "Emmie", album: "Late Night", duration: 245, cover: "" },
    { id: "5", providerId: "ytmusic", title: "Правила игры", artist: "Zemfira", album: "Прости меня", duration: 262, cover: "" },
    { id: "6", providerId: "ytmusic", title: "Space Oddity", artist: "Daft Punk", album: "Discovery", duration: 321, cover: "" },
  ];
  const sc = (t) => ({ ...t, providerId: "soundcloud", permalink: "", playable: true });
  const yt = (t) => ({ ...t, providerId: "ytmusic", permalink: "" });
  const ya = (t) => ({ ...t, providerId: "yandex" });

  const handlers = {
    app_info: () => ({ name: "KURO", version: "1.16.0", tagline: "" }),
    sc_account: () => ({ connected: true, id: "1", username: "anti", permalink: "", avatar: null }),
    ytmusic_account: () => ({ connected: true, name: "user@gmail.com", avatar: null }),
    spotify_me: () => ({ id: "s", name: "AntiMage", email: "a@b.c", product: "free", image: null }),
    yandex_set_token: () => ({ uid: 1, login: "anti", name: "AntiMage", hasPlus: false }),
    sc_liked: () => [sc(tracks[1]), sc(tracks[3]), sc(tracks[0])],
    ytmusic_liked: () => [yt(tracks[4]), yt(tracks[5])],
    yandex_liked_tracks: () => [ya(tracks[2])],
    spotify_library: () => [],
    sc_playlists: () => [
      { id: "11", title: "Ночной эфир", count: 24, cover: "" },
      { id: "12", title: "Дорога", count: 13, cover: "" },
    ],
    ytmusic_playlists: () => [{ id: "VL21", title: "Мой микс", count: 31 }],
    yandex_playlists: () => [{ kind: 7, title: "Избранное", revision: 1, tracks: [ya(tracks[0]), ya(tracks[2])] }],
    spotify_playlists: () => [],
    sc_playlist_tracks: () => [sc(tracks[3]), sc(tracks[1])],
    yt_playlist: () => [yt(tracks[5]), yt(tracks[4])],
    spotify_playlist_tracks: () => [],
    yt_search: () => [yt(tracks[0]), yt(tracks[2]), yt(tracks[5])],
    sc_search: () => [sc(tracks[1]), sc(tracks[3])],
    spotify_search: () => [],
    yandex_search_many: () => [{ query: "test", tracks: [ya(tracks[2])] }],
    sc_resolve: () => ({ kind: "direct", url: "https://example.com/a.mp3" }),
    yt_resolve: () => ({ url: "https://example.com/b.m4a", via: "innertube" }),
    yandex_stream_url: () => "https://example.com/c.mp3",
    spotify_preview: () => "https://example.com/d.mp3",
    get_lyrics: () => ({
      synced: "[00:04.00]Мы вышли в поле, где трава по колено\\n[00:09.50]И ветер треплет нам одеяло\\n[00:15.20]Город остался где-то позади\\n[00:21.00]И небо выше нас на полметра\\n[00:27.40]Здесь начинается наше лето\\n[00:33.00]И всё, что было, уже не про нас\\n[00:39.50]Мы просто слышим эти песни\\n[00:45.00]И едем дальше в поля",
      plain: null,
      source: "LRCLIB",
      tried: [],
    }),
  };

  window.__TAURI_INTERNALS__ = {
    transformCallback: (cb) => {
      const id = Math.random().toString(36).slice(2);
      window["_" + id] = cb;
      return id;
    },
    convertFileSrc: (p) => p,
    invoke: async (cmd) => {
      const h = handlers[cmd];
      if (!h) return null;
      return h();
    },
  };
})();
`;

function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
}

async function cdpTargets() {
  const res = await fetch(`http://127.0.0.1:${PORT}/json/list`);
  return res.json();
}

function connect(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    ws.onopen = () => resolve(ws);
    ws.onerror = (e) => reject(new Error("WebSocket: " + (e.message || "ошибка")));
  });
}

let nextId = 1;
const pending = new Map();

function send(ws, method, params = {}) {
  const id = nextId++;
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve) => pending.set(id, resolve));
}

async function main() {
  mkdirSync(OUT, { recursive: true });

  // Запускаем браузер на размер телефона
  const profile = join(process.env.TEMP || ".", "kuro-mobile-preview");
  const child = spawn(
    CHROME,
    [
      "--headless=new",
      `--remote-debugging-port=${PORT}`,
      `--user-data-dir=${profile}`,
      `--window-size=${W},${H}`,
      "--hide-scrollbars",
      "--force-device-scale-factor=2",
      "--no-first-run",
      "--no-default-browser-check",
      "--disable-gpu",
      "about:blank",
    ],
    { detached: false, stdio: "ignore" },
  );

  // Ждём, пока браузер поднимет порт отладки
  let page = null;
  for (let i = 0; i < 40; i++) {
    await sleep(500);
    try {
      const list = await cdpTargets();
      page = list.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
      if (page) break;
    } catch {
      /* браузер ещё не поднялся */
    }
  }
  if (!page) {
    child.kill();
    throw new Error("Браузер не поднял порт отладки");
  }

  const ws = await connect(page.webSocketDebuggerUrl);
  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      pending.get(msg.id)(msg);
      pending.delete(msg.id);
    }
  });

  await send(ws, "Page.enable");
  await send(ws, "Runtime.enable");
  await send(ws, "Emulation.setDeviceMetricsOverride", {
    width: W,
    height: H,
    deviceScaleFactor: 2,
    mobile: true,
  });
  await send(ws, "Emulation.setUserAgentOverride", {
    userAgent:
      "Mozilla/5.0 (Linux; Android 13; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36",
  });

  // Подмена ядра должна быть на странице до запуска приложения
  await send(ws, "Page.addScriptToEvaluateOnNewDocument", { source: MOCK });
  await send(ws, "Page.navigate", { url: BASE });
  await sleep(2500);

  const shot = async (name) => {
    const r = await send(ws, "Page.captureScreenshot", { format: "png" });
    const data = r.result?.data;
    if (!data) {
      console.log("СНИМОК не удался:", name);
      return;
    }
    const file = join(OUT, `${name}.png`);
    writeFileSync(file, Buffer.from(data, "base64"));
    console.log("СНИМОК", file);
  };

  const click = async (x, y) => {
    await send(ws, "Input.dispatchMouseEvent", { type: "mouseMoved", x, y, buttons: 0 });
    await send(ws, "Input.dispatchMouseEvent", {
      type: "mousePressed",
      x,
      y,
      button: "left",
      buttons: 1,
      clickCount: 1,
    });
    await send(ws, "Input.dispatchMouseEvent", {
      type: "mouseReleased",
      x,
      y,
      button: "left",
      buttons: 0,
      clickCount: 1,
    });
    await sleep(700);
  };

  const evaluate = async (expr) => {
    const r = await send(ws, "Runtime.evaluate", { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.result?.exceptionDetails) {
      console.log("ОШИБКА:", r.result.exceptionDetails.text);
      return null;
    }
    return r.result?.result?.value;
  };

  // 1. Главная
  await shot("01-glavnaya");

  // 2. Поиск: вкладка снизу
  await click(146, 812);
  await shot("02-poisk");

  // вводим запрос и ищем
  await evaluate(`(() => { const i = document.querySelector('input[type=search]'); if (i) { const s = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype,'value').set; s.call(i,'Ruslan'); i.dispatchEvent(new Event('input',{bubbles:true})); } return !!i; })()`);
  await sleep(300);
  await evaluate(`(() => { const b = [...document.querySelectorAll('button')].find(x => x.getAttribute('aria-label') === 'Найти'); if (b) b.click(); return !!b; })()`);
  await sleep(900);
  await shot("03-poisk-rezultat");

  // 3. Плейлисты
  await click(243, 812);
  await shot("04-pleylisty");

  // 4. Сервисы
  await click(341, 812);
  await shot("05-servisy");

  // 5. Полный плеер: возвращаемся на главную, запускаем подборку и жмём мини-плеер
  await click(48, 812);
  await sleep(500);
  await evaluate(`(() => { const b = [...document.querySelectorAll('button')].find(x => x.textContent.trim() === 'Играть'); if (b) b.click(); return !!b; })()`);
  await sleep(1200);
  await shot("06a-mini-pleer");
  await evaluate(`(() => { const b = [...document.querySelectorAll('button')].find(x => x.getAttribute('aria-label') === 'Открыть плеер'); if (b) b.click(); return !!b; })()`);
  await sleep(900);
  await shot("06-pleer");

  // 6. Текст песни во весь экран
  await evaluate(`(() => { const b = [...document.querySelectorAll('button')].find(x => x.getAttribute('aria-label') === 'Текст во весь экран'); if (b) b.click(); return !!b; })()`);
  await sleep(800);
  await shot("07-tekst-pesni");

  ws.close();
  child.kill();
}

main().catch((e) => {
  console.error("СБОЙ: " + e.message);
  process.exit(1);
});
