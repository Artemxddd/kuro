/**
 * Хранилище настроек и данных сервисов.
 *
 * Раньше данные привязывались к локальному профилю: ключ выглядел как
 * `settings.v1:acc_xxx`. Локальных профилей больше нет — данные одни и те же
 * для всех, поэтому ключи стали обычными. Старые ключи переносятся один раз
 * при первом запуске, чтобы не потерять настройки, плейлисты и вход в
 * сервисы.
 */

/** Ключ в localStorage */
export function storeKey(key: string): string {
  return key;
}

/** Ключи старых профилей: `что-то:acc_xxx` или `что-то:guest` */
const LEGACY_SCOPE = /:(acc_[A-Za-z0-9_+\-]+|guest)$/;

/**
 * Переносит данные старых локальных профилей в общие ключи.
 * Профиль с наибольшим числом записей считается текущим.
 */
export function migrateLegacyScope() {
  const groups = new Map<string, [string, string][]>();
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i);
    if (!key) continue;
    const m = LEGACY_SCOPE.exec(key);
    if (!m) continue;
    const base = key.slice(0, key.length - m[0].length);
    const scope = m[1];
    if (!groups.has(scope)) groups.set(scope, []);
    groups.get(scope)!.push([base, key]);
  }
  for (const [, pairs] of [...groups.entries()].sort((a, b) => b[1].length - a[1].length)) {
    for (const [base, from] of pairs) {
      if (localStorage.getItem(base) !== null) continue;
      const value = localStorage.getItem(from);
      if (value !== null) localStorage.setItem(base, value);
    }
  }
}

// Перенос сразу при загрузке этого модуля: он читается всеми, кто берёт данные
// из localStorage, — так что к моменту их чтения старые ключи уже на месте.
migrateLegacyScope();

/** Читает значение из localStorage, не падая на битых данных */
export function readJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(storeKey(key));
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

/** Сохраняет значение в localStorage */
export function writeJson(key: string, value: unknown) {
  try {
    localStorage.setItem(storeKey(key), JSON.stringify(value));
  } catch (e) {
    console.warn("Не удалось сохранить", key, e);
  }
}

/** Убирает ключ из localStorage */
export function removeKey(key: string) {
  localStorage.removeItem(storeKey(key));
}
