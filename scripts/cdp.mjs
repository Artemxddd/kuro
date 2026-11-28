// Отладка интерфейса через Chrome DevTools Protocol.
//
// Запуск приложения с переменной окружения
//   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"
// открывает WebView2 на порту отладки. Этот скрипт подключается к нему,
// собирает сообщения консоли и выполняет произвольные выражения в странице.
//
// Запуск: node scripts/cdp.mjs [выражение ...]
//   без аргументов — только сообщения консоли (5 секунд наблюдения)

const PORT = process.env.CDP_PORT || "9222";
const WATCH_MS = Number(process.env.CDP_WATCH_MS || 5000);

async function target() {
  const res = await fetch(`http://127.0.0.1:${PORT}/json/list`);
  const list = await res.json();
  const pages = list.filter((t) => t.type === "page" && t.webSocketDebuggerUrl);
  const match = process.env.CDP_URL_MATCH;
  const title = process.env.CDP_TITLE;
  const page = title
    ? pages.find((t) => t.title === title)
    : match
      ? pages.find((t) => t.url.includes(match))
      : pages[pages.length - 1];
  if (!page) throw new Error("страница WebView2 не найдена");
  return page;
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

const logs = [];

function fmtArg(a) {
  if (a === undefined || a === null) return String(a);
  if (a.value !== undefined) return typeof a.value === "string" ? a.value : JSON.stringify(a.value);
  if (a.description) return a.description;
  if (a.preview) {
    try {
      return JSON.stringify(a.preview.properties?.map((p) => `${p.name}:${p.value}`) ?? a.preview);
    } catch {
      /* ignore */
    }
  }
  return a.type;
}

async function main() {
  const page = await target();
  const ws = await connect(page.webSocketDebuggerUrl);

  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      pending.get(msg.id)(msg);
      pending.delete(msg.id);
      return;
    }
    if (msg.method === "Runtime.consoleAPICalled") {
      const args = (msg.params.args || []).map(fmtArg).join(" ");
      logs.push(`[${msg.params.type}] ${args}`);
    } else if (msg.method === "Runtime.exceptionThrown") {
      const d = msg.params.exceptionDetails;
      logs.push(`[exception] ${d.text} ${d.exception?.description || ""}`.trim());
    } else if (msg.method === "Log.entryAdded") {
      const e = msg.params.entry;
      logs.push(`[log:${e.level}] ${e.text}`);
    }
  };

  await send(ws, "Runtime.enable");
  await send(ws, "Log.enable");
  await send(ws, "Page.enable");

  // Сеть: по CDP_NETWORK=1 показываем запросы к прокси stream:// и их коды
  const net = process.env.CDP_NETWORK === "1";
  if (net) await send(ws, "Network.enable");
  const netSeen = new Map();
  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.method === "Network.requestWillBeSent") {
      netSeen.set(msg.params.requestId, msg.params.request.url);
    } else if (msg.method === "Network.responseReceived") {
      const url = netSeen.get(msg.params.requestId) || "";
      if (url.includes("stream.localhost")) {
        console.log(
          `  [сеть] ${msg.params.response.status} ${msg.params.response.mimeType} ${url.slice(0, 110)}`
        );
      }
    } else if (msg.method === "Network.loadingFailed") {
      const url = netSeen.get(msg.params.requestId) || "";
      if (url.includes("stream.localhost")) {
        console.log(`  [сеть] ОШИБКА ${msg.params.errorText} ${url.slice(0, 110)}`);
      }
    }
  });

  const expressions = process.argv.slice(2);
  if (expressions.length === 0) {
    await new Promise((r) => setTimeout(r, WATCH_MS));
  }

  for (const expr of expressions) {
    // Настоящий ввод мышью: `mouse x1 y1 x2 y2 [шагов]`
    // Зажать в первой точке, провести во вторую, отпустить.
    if (expr.startsWith("mouse ")) {
      const n = expr
        .slice(6)
        .trim()
        .split(/\s+/)
        .map(Number);
      const [x1, y1, x2, y2, steps = 12, holdMs = 0, modifiers = 0] = n;
      await send(ws, "Input.dispatchMouseEvent", {
        type: "mouseMoved",
        x: x1,
        y: y1,
        buttons: 0,
      });
      await send(ws, "Input.dispatchMouseEvent", {
        type: "mousePressed",
        x: x1,
        y: y1,
        button: "left",
        buttons: 1,
        clickCount: 1,
        modifiers,
      });
      for (let i = 1; i <= steps; i++) {
        const k = i / steps;
        await send(ws, "Input.dispatchMouseEvent", {
          type: "mouseMoved",
          x: Math.round(x1 + (x2 - x1) * k),
          y: Math.round(y1 + (y2 - y1) * k),
          button: "left",
          buttons: 1,
          modifiers,
        });
        await new Promise((r) => setTimeout(r, 20));
      }
      if (holdMs > 0) await new Promise((r) => setTimeout(r, holdMs));
      await send(ws, "Input.dispatchMouseEvent", {
        type: "mouseReleased",
        x: x2,
        y: y2,
        button: "left",
        buttons: 0,
        clickCount: 1,
        modifiers,
      });
      console.log(`МЫШЬ ${x1},${y1} → ${x2},${y2}`);
      continue;
    }

    // Снимок окна: `shot путь/к/файлу.png`
    if (expr.startsWith("shot ")) {
      const path = expr.slice(5).trim();
      const r = await send(ws, "Page.captureScreenshot", { format: "png" });
      const data = r.result?.data;
      if (data) {
        const { writeFileSync } = await import("node:fs");
        writeFileSync(path, Buffer.from(data, "base64"));
        console.log(`СНИМОК ${path}`);
      } else {
        console.log("СНИМОК не удалось");
      }
      continue;
    }

    // Наведение без нажатия: `hover x y`
    if (expr.startsWith("hover ")) {
      const n = expr
        .slice(6)
        .trim()
        .split(/\s+/)
        .map(Number);
      const [x, y] = n;
      await send(ws, "Input.dispatchMouseEvent", { type: "mouseMoved", x, y, buttons: 0 });
      console.log(`НАВЕДЕНИЕ ${x},${y}`);
      continue;
    }

    // Одиночный клик: `click x y [модификаторы]` (2 — Ctrl, 8 — Shift)
    if (expr.startsWith("click ")) {
      const n = expr
        .slice(6)
        .trim()
        .split(/\s+/)
        .map(Number);
      const [x, y, modifiers = 0] = n;
      await send(ws, "Input.dispatchMouseEvent", { type: "mouseMoved", x, y, buttons: 0 });
      await send(ws, "Input.dispatchMouseEvent", {
        type: "mousePressed",
        x,
        y,
        button: "left",
        buttons: 1,
        clickCount: 1,
        modifiers,
      });
      await send(ws, "Input.dispatchMouseEvent", {
        type: "mouseReleased",
        x,
        y,
        button: "left",
        buttons: 0,
        clickCount: 1,
        modifiers,
      });
      console.log(`КЛИК ${x},${y}`);
      continue;
    }

    const r = await send(ws, "Runtime.evaluate", {
      expression: expr,
      returnByValue: true,
      awaitPromise: true,
    });
    const res = r.result?.result;
    if (r.result?.exceptionDetails) {
      console.log(`EXPR ${expr}\n  ОШИБКА: ${r.result.exceptionDetails.text} ${r.result.exceptionDetails.exception?.description || ""}`);
    } else {
      console.log(`EXPR ${expr}\n  = ${JSON.stringify(res?.value ?? res?.description ?? null)}`);
    }
  }

  if (logs.length && process.env.CDP_NO_LOGS !== "1") {
    console.log("\n--- сообщения консоли ---");
    for (const l of logs) console.log(l);
  } else {
    console.log("\n--- сообщений консоли нет ---");
  }
  ws.close();
}

main().catch((e) => {
  console.error("СБОЙ: " + e.message);
  process.exit(1);
});
