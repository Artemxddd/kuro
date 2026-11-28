// Собирает примечания к релизу из CHANGELOG.md.
//
// Использование:
//   node scripts/release-notes.mjs 1.16.0            — вывод в консоль
//   node scripts/release-notes.mjs 1.16.0 out.md      — запись в файл
//
// Берёт все разделы CHANGELOG, в заголовке которых есть эта версия:
// «## 1.16.0 — 2026-11-13» и «## KURO Mobile 1.16.0 — 2026-11-14»
// попадут в один релиз, потому что версия одна и та же.

import { readFileSync, writeFileSync } from 'node:fs'
import { join, dirname, isAbsolute, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')

const version = process.argv[2]
if (!version) {
  console.error('Укажите версию: node scripts/release-notes.mjs 1.16.0 [файл]')
  process.exit(1)
}

const changelog = readFileSync(join(root, 'CHANGELOG.md'), 'utf8')
const lines = changelog.split(/\r?\n/)

// Заголовок раздела: «## 1.16.0 — 2026-11-13» или «## KURO Mobile 1.16.0 — ...»
const heading = /^##\s+(.*)$/
const sections = []
let current = null

for (const line of lines) {
  const m = line.match(heading)
  if (m) {
    if (current) sections.push(current)
    current = { title: m[1], body: [] }
    continue
  }
  if (current) current.body.push(line)
}
if (current) sections.push(current)

const wanted = sections.filter((s) => {
  // Версия должна быть отдельным словом: «1.16.0» не ловит «1.1.60».
  return new RegExp(`(?<![\\d.])${version.replace(/\./g, '\\.')}(?![\\d.])`).test(s.title)
})

if (!wanted.length) {
  console.error(`В CHANGELOG.md нет раздела для версии ${version}`)
  process.exit(1)
}

const out = wanted
  .map((s) => `## ${s.title}\n${s.body.join('\n').trim()}`)
  .join('\n\n---\n\n')

const target = process.argv[3]
if (target) {
  // Путь может быть абсолютным — тогда берём его как есть, иначе — от корня.
  const file = isAbsolute(target) ? target : resolve(root, target)
  writeFileSync(file, out + '\n', 'utf8')
  console.log(`Записано: ${file}`)
} else {
  console.log(out)
}
