/**
 * Живая проверка внешних источников: текст песни и музыкальные сервисы.
 * Запуск: npm run smoke
 *
 * Скрипт ходит по тем же адресам, что и ядро плеера, и печатает, что
 * работает, а что нет. Нужен, когда сервис меняет API: видно сразу,
 * какой источник отвалился.
 */

const UA =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

const results = [];

async function check(name, fn) {
  const started = Date.now();
  try {
    const detail = await fn();
    results.push({ name, ok: true, detail });
    console.log(`  OK    ${name.padEnd(28)} ${detail ?? ""}  (${Date.now() - started} мс)`);
  } catch (e) {
    results.push({ name, ok: false, detail: String(e.message ?? e) });
    console.log(`  FAIL  ${name.padEnd(28)} ${e.message ?? e}`);
  }
}

async function getJson(url, headers = {}) {
  const res = await fetch(url, { headers: { "User-Agent": UA, ...headers } });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

console.log("");
console.log("  Проверка внешних источников");
console.log("  --------------------------");

// --- Текст песни -------------------------------------------------------

await check("LRCLIB (текст с метками)", async () => {
  const j = await getJson(
    "https://lrclib.net/api/get?artist_name=Daft+Punk&track_name=Get+Lucky&duration=367",
  );
  if (!j.syncedLyrics && !j.plainLyrics) throw new Error("текст не найден");
  const kind = j.syncedLyrics ? "синхронизированный" : "обычный";
  return `${kind}, ${(j.syncedLyrics ?? j.plainLyrics).split("\n").length} строк`;
});

await check("lyrics.ovh (архив текстов)", async () => {
  const j = await getJson("https://api.lyrics.ovh/v1/Daft%20Punk/Get%20Lucky");
  if (!j.lyrics) throw new Error("текст не найден");
  return `${j.lyrics.split("\n").length} строк`;
});

await check("Genius (поиск)", async () => {
  const url = "https://genius.com/api/search/multi?per_page=5&q=daft%20punk";
  // Cloudflare режет клиентов по отпечатку TLS: rustls и WebView2 не проходят,
  // а системный curl из Windows 10/11 — проходит. В плеере используется он же.
  const { execFileSync } = await import("node:child_process");
  const out = execFileSync(
    "curl",
    ["-s", "-L", "--max-time", "20", "-A", UA, "-H", "Accept: text/html,application/json", url],
    { encoding: "utf8", timeout: 40000 },
  );
  if (!out.trimStart().startsWith("{")) throw new Error("пришёл HTML-челлендж вместо JSON");
  const j = JSON.parse(out);
  const hits = j?.response?.sections?.[0]?.hits?.length ?? 0;
  if (!hits) throw new Error("ничего не найдено");
  return `найдено ${hits} (через curl)`;
});

// --- SoundCloud --------------------------------------------------------

/** То же, что grab_after в soundcloud.rs: значение после «client_id» */
function grabAfter(hay, needle, minLen, maxLen) {
  let from = 0;
  while (from <= hay.length) {
    const p = hay.indexOf(needle, from);
    if (p < 0) return null;
    let i = p + needle.length;
    while (i < hay.length && ' \t:= "\'`'.includes(hay[i])) i++;
    const beg = i;
    while (i < hay.length && /[A-Za-z0-9]/.test(hay[i])) i++;
    const s = hay.slice(beg, i);
    if (s.length >= minLen && s.length <= maxLen) return s;
    from = p + needle.length;
  }
  return null;
}

/** Адреса JS-бандлов SoundCloud со страницы — как script_urls в soundcloud.rs */
function scriptUrls(html) {
  const out = [];
  let from = 0;
  while (true) {
    const p = html.indexOf("https://", from);
    if (p < 0) break;
    const rest = html.slice(p);
    const end = rest.search(/["'\s<>()\,;\\]/);
    const url = end < 0 ? rest : rest.slice(0, end);
    if (url.includes("/assets/") && url.endsWith(".js") && !out.includes(url)) out.push(url);
    from = p + 8;
  }
  return out;
}

let scClientId = null;

await check("SoundCloud (client_id)", async () => {
  const html = await (await fetch("https://soundcloud.com/", { headers: { "User-Agent": UA } })).text();
  const urls = scriptUrls(html);
  if (!urls.length) throw new Error("не нашёл JS-бандлы на странице");
  for (const src of urls) {
    const js = await (await fetch(src, { headers: { "User-Agent": UA } })).text();
    const id = grabAfter(js, "client_id", 20, 64);
    if (id) {
      scClientId = id;
      return `ключ найден, бандлов проверено: ${urls.length}`;
    }
  }
  throw new Error(`ключ не нашёлся в ${urls.length} бандлах`);
});

await check("SoundCloud (поиск)", async () => {
  if (!scClientId) throw new Error("пропущено: нет client_id");
  const j = await getJson(
    `https://api-v2.soundcloud.com/search/tracks?q=daft%20punk&limit=5&client_id=${scClientId}`,
  );
  const n = j?.collection?.length ?? 0;
  if (!n) throw new Error("каталог ответил пустым списком");
  return `найдено ${n}`;
});

// --- YouTube Music ------------------------------------------------------

const INNERTUBE_KEY = "AIzaSyC9XL3ZjWddXya6X74dJoCTL-WEYFDNX30";
const INNERTUBE_CTX = { clientName: "WEB_REMIX", clientVersion: "1.20240101.01.00" };

async function innertube(endpoint, body) {
  const res = await fetch(`https://music.youtube.com/youtubei/v1/${endpoint}?key=${INNERTUBE_KEY}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", "User-Agent": UA },
    body: JSON.stringify({ context: { client: INNERTUBE_CTX }, ...body }),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

/** Рекурсивный сбор элементов треков — как collect_items в ytmusic.rs */
function collectItems(node, out = []) {
  if (Array.isArray(node)) {
    for (const item of node) collectItems(item, out);
  } else if (node && typeof node === "object") {
    for (const [k, v] of Object.entries(node)) {
      if (k === "musicResponsiveListItemRenderer") out.push(v);
      else collectItems(v, out);
    }
  }
  return out;
}

await check("YouTube Music (поиск)", async () => {
  const j = await innertube("search", { query: "daft punk" });
  const items = collectItems(j?.contents);
  if (!items.length) throw new Error("каталог ответил без треков");
  return `найдено ${items.length}`;
});

await check("YouTube Music (ссылка на аудио)", async () => {
  const j = await innertube("player", { videoId: "dQw4w9WgXcQ" });
  const status = j?.playabilityStatus?.status ?? "неизвестно";
  if (status === "OK") return "InnerTube отдал ссылку";
  // Ожидаемый сценарий: YouTube требует подтверждение, запасной путь — yt-dlp
  const { execFileSync } = await import("node:child_process");
  try {
    const out = execFileSync(
      "python",
      ["-m", "yt_dlp", "-g", "-f", "bestaudio", "--no-playlist", "--no-warnings",
       "https://music.youtube.com/watch?v=dQw4w9WgXcQ"],
      { encoding: "utf8", timeout: 90000 },
    );
    const link = out.trim().split("\n")[0] ?? "";
    if (!link.startsWith("http")) throw new Error("yt-dlp не вернул ссылку");
    return `InnerTube: ${status}, но yt-dlp отдал ссылку`;
  } catch {
    throw new Error(`InnerTube: ${status}, и yt-dlp не сработал`);
  }
});

// --- Итог --------------------------------------------------------------

const failed = results.filter((r) => !r.ok);
console.log("");
console.log(`  Проверено: ${results.length}, из них не работает: ${failed.length}`);
if (failed.length) {
  console.log("  Не работает: " + failed.map((f) => f.name).join(", "));
}
console.log("");

process.exit(failed.length ? 1 : 0);
