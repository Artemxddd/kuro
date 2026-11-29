"""Кладёт ключ подписи Android в секреты репозитория GitHub.

GitHub принимает значение секрета только зашифрованным (libsodium sealed box)
ключом репозитория, поэтому нужен и публичный ключ, и шифрование.

Токен берётся из того же помощника, которым авторизуется git push
(Git Credential Manager), — gh при этом устанавливать не нужно.

Запуск: python scripts/upload-android-secrets.py [owner/repo]
"""

import base64
import json
import os
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request

from nacl.encoding import Base64Encoder
from nacl.public import PublicKey, SealedBox

API = "https://api.github.com"


def git_token():
    """Достаёт токен из помощника git (git credential fill)."""
    payload = "protocol=https\nhost=github.com\n\n"
    with tempfile.NamedTemporaryFile("w", suffix=".in", delete=False, encoding="ascii") as f:
        f.write(payload)
        path_in = f.name
    path_out = path_in + ".out"
    try:
        with open(path_out, "wb") as out:
            subprocess.run(
                ["git", "credential", "fill"],
                stdin=open(path_in, "rb"),
                stdout=out,
                stderr=subprocess.DEVNULL,
                check=False,
            )
        with open(path_out, encoding="utf-8", errors="replace") as f:
            text = f.read()
    finally:
        for p in (path_in, path_out):
            if os.path.exists(p):
                os.remove(p)
    for line in text.splitlines():
        if line.startswith("password="):
            return line[len("password="):].strip()
    return None


def request(method, url, token, payload=None):
    data = json.dumps(payload).encode() if payload is not None else None
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("User-Agent", "kuro-release")
    req.add_header("Accept", "application/vnd.github+json")
    req.add_header("Authorization", f"Bearer {token}")
    req.add_header("X-GitHub-Api-Version", "2022-11-28")
    if data is not None:
        req.add_header("Content-Type", "application/json")
    with urllib.request.urlopen(req, timeout=60) as resp:
        return resp.status


def main():
    repo = sys.argv[1] if len(sys.argv) > 1 else "Artemxddd/kuro"
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

    keystore = os.path.join(root, "apk", "keystore", "kuro-release.jks")
    pass_file = os.path.join(root, "apk", "keystore", "password.txt")
    if not os.path.exists(keystore):
        sys.exit(f"Ключ не найден: {keystore}")

    password = os.environ.get("KURO_KEYSTORE_PASS")
    if not password and os.path.exists(pass_file):
        with open(pass_file, encoding="utf-8") as f:
            password = f.read().strip()
    if not password:
        sys.exit("Не задан пароль: KURO_KEYSTORE_PASS или apk/keystore/password.txt")

    token = git_token()
    if not token:
        sys.exit("Токен не найден: выполните git push, чтобы авторизоваться.")

    with open(keystore, "rb") as f:
        base64_key = base64.b64encode(f.read()).decode()

    # Публичный ключ репозитория и его идентификатор.
    req = urllib.request.Request(f"{API}/repos/{repo}/actions/secrets/public-key")
    req.add_header("User-Agent", "kuro-release")
    req.add_header("Accept", "application/vnd.github+json")
    req.add_header("Authorization", f"Bearer {token}")
    with urllib.request.urlopen(req, timeout=60) as resp:
        pub = json.loads(resp.read())
    key_id = pub["key_id"]
    sealed_box = SealedBox(PublicKey(pub["key"], encoder=Base64Encoder))

    secrets = {
        "ANDROID_KEY_BASE64": base64_key,
        "ANDROID_KEY_PASSWORD": password,
        "ANDROID_KEY_ALIAS": "kuro",
    }

    failed = False
    for name, value in secrets.items():
        sealed = sealed_box.encrypt(value.encode("utf-8"))
        payload = {
            "encrypted_value": base64.b64encode(sealed).decode(),
            "key_id": key_id,
            "visibility": "all",
        }
        try:
            code = request(
                "PUT",
                f"{API}/repos/{repo}/actions/secrets/{name}",
                token,
                payload,
            )
            print(f"  {name} — загружен (HTTP {code})")
        except urllib.error.HTTPError as exc:
            failed = True
            print(f"  {name} — ошибка HTTP {exc.code}")
    print()
    if failed:
        sys.exit(1)
    print("  Секреты загружены. Следующий запуск релиза соберёт APK.")


if __name__ == "__main__":
    main()
