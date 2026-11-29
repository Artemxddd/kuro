"""Переводит lock-файлы с зеркала npmmirror на официальный registry.npmjs.org
и проверяет, что tarball'ы по новым адресам совпадают по контрольной сумме.

Запуск: python scripts/fix-lockfile-registry.py [--check]
"""

import base64
import hashlib
import json
import sys
import urllib.request

MIRROR = "https://registry.npmmirror.com/"
NPMJS = "https://registry.npmjs.org/"
LOCKFILES = ["package-lock.json", "apk/package-lock.json"]
SAMPLE = 6


def rewrite(path):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    count = text.count(MIRROR)
    if count:
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(text.replace(MIRROR, NPMJS))
    return count


def packages_of(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f).get("packages", {})


def check_sample(path, limit):
    """Скачивает несколько tarball'ов с npmjs и сверяет sha512 с lock-файлом."""
    ok = bad = 0
    entries = [
        (name, meta)
        for name, meta in packages_of(path).items()
        if name and meta.get("resolved") and meta.get("integrity")
    ]
    # Берём равномерно по списку, чтобы попали и вложенные, и корневые пакеты.
    step = max(1, len(entries) // limit)
    for name, meta in entries[::step][:limit]:
        url = meta["resolved"]
        if not url.startswith(NPMJS):
            continue
        try:
            with urllib.request.urlopen(url, timeout=60) as resp:
                data = resp.read()
        except Exception as exc:  # noqa: BLE001
            print(f"  ОШИБКА загрузки {name}: {exc}")
            bad += 1
            continue
        algo, expected = meta["integrity"].split("-", 1)
        got = base64.b64encode(hashlib.new(algo, data).digest()).decode()
        if got == expected:
            print(f"  ok   {name}")
            ok += 1
        else:
            print(f"  РАСХОЖДЕНИЕ {name}: {url}")
            print(f"       ожидалось {expected}")
            print(f"       получено  {got}")
            bad += 1
    return ok, bad


def main():
    check_only = "--check" in sys.argv
    total = 0
    for path in LOCKFILES:
        if not check_only:
            count = rewrite(path)
            print(f"{path}: заменено ссылок — {count}")
            total += count
        else:
            print(f"{path}: ссылок на зеркало осталось — "
                  f"{open(path, encoding='utf-8').read().count(MIRROR)}")

    print()
    print("Проверка целостности (скачивание с registry.npmjs.org):")
    ok = bad = 0
    for path in LOCKFILES:
        print(f"  {path}")
        o, b = check_sample(path, SAMPLE)
        ok += o
        bad += b
    print()
    print(f"Совпало: {ok}, расхождений: {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
