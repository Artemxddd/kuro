/**
 * Проверки разметки текста песни: node scripts/lyrics-align.test.ts
 *
 * Разбираем LRC (в том числе enhanced LRC с метками слов), считаем время
 * слов пропорционально и сопоставляем слова текста с распознанной речью.
 */
import {
  alignLines,
  fillGaps,
  groupIntoLines,
  matchSpeech,
  normalizeWord,
  parseLrc,
  splitWords,
} from "../src/lib/align.ts";

let failed = 0;

function check(name: string, condition: boolean) {
  if (condition) {
    console.log(`  ok   ${name}`);
  } else {
    failed++;
    console.log(`  FAIL ${name}`);
  }
}

function near(a: number, b: number, eps = 0.05) {
  return Math.abs(a - b) <= eps;
}

console.log("Разметка текста песни");

// ---------------- Обычный LRC ----------------
{
  const lrc = "[00:10.50]Первая строка\n[00:14.00]Вторая строка\n[00:18.25]Третья";
  const lines = parseLrc(lrc);
  check("три строки разобраны", lines.length === 3);
  check("время первой строки", near(lines[0].t, 10.5));
  check("время третьей строки", near(lines[2].t, 18.25));
  check("текст сохранён", lines[1].text === "Вторая строка");
}

// Смещение в начале файла
{
  const lines = parseLrc("[offset:+500]\n[00:10.00]Строка");
  check("смещение времени применено", near(lines[0].t, 10.5));
}

// Несколько меток времени на одной строке
{
  const lines = parseLrc("[00:05.00][00:30.00]Припев");
  check("строка с двумя метками", lines.length === 2);
  check("вторая метка тоже на месте", near(lines[1].t, 30));
}

// ---------------- Enhanced LRC: метки слов ----------------
{
  const lrc = "[00:12.00]<00:12.00>Hello <00:12.40>world <00:13.10>again";
  const lines = parseLrc(lrc);
  check("слова разобраны", lines[0].words?.length === 3);
  check("текст собран из слов", lines[0].text === "Hello world again");
  check("время первого слова", near(lines[0].words![0].t, 12.0));
  check("время второго слова", near(lines[0].words![1].t, 12.4));
  check("время третьего слова", near(lines[0].words![2].t, 13.1));
}

// ---------------- Пропорциональная разметка ----------------
{
  const lines = alignLines(parseLrc("[00:00.00]aa bbb\n[00:04.00]cccc"));
  check("слова добавлены", lines[0].words?.length === 2);
  check("первое слово в начале строки", near(lines[0].words![0].t, 0));
  check("второе слово позже первого", lines[0].words![1].t > lines[0].words![0].t);
  // «bbb» длиннее «aa», поэтому начинается позже середины
  check("длинное слово начинается позже", lines[0].words![1].t > 1.0);
  check("время не выходит за следующую строку", lines[0].words![1].t < 4);
}

// ---------------- Сопоставление с распознаванием речи ----------------
{
  const words = ["Hello", "brave", "world"];
  const speech = [
    { text: "Hello", start: 1.0, end: 1.4 },
    { text: "brave", start: 1.5, end: 2.0 },
    { text: "new", start: 2.1, end: 2.3 },
    { text: "world", start: 2.4, end: 3.0 },
  ];
  const times = matchSpeech(words, speech);
  check("первое слово найдено", near(times[0]!, 1.0));
  check("второе слово найдено", near(times[1]!, 1.5));
  check("лишнее слово речи пропущено", near(times[2]!, 2.4));
}

// Опечатка в распознавании: слово всё равно сопоставляется
{
  const words = ["Hello", "world"];
  const speech = [
    { text: "hallo", start: 0.5, end: 0.9 },
    { text: "world", start: 1.0, end: 1.4 },
  ];
  const times = matchSpeech(words, speech);
  check("похожее слово сопоставлено", times[0] != null);
  check("второе слово на месте", near(times[1]!, 1.0));
}

// Пропуски заполняются по соседям
{
  const filled = fillGaps([null, 10, null, null, 20], 5, 25);
  check("пропуск перед первой меткой заполнен", near(filled[0], 5));
  check("известная метка не сдвинулась", near(filled[1], 10));
  check("пропуск между метками заполнен", filled[2] > 10 && filled[2] < 20);
  check("известная метка на месте", near(filled[4], 20));
}

// ---------------- Строки из распознавания ----------------
{
  const speech = [
    { text: "one", start: 0.0, end: 0.4 },
    { text: "two", start: 0.5, end: 0.9 },
    { text: "three", start: 3.0, end: 3.4 },
  ];
  const lines = groupIntoLines(speech, 1.1);
  check("пауза делит текст на строки", lines.length === 2);
  check("первая строка собрана", lines[0].text === "one two");
  check("вторая строка собрана", lines[1].text === "three");
  check("в словах есть время", lines[0].words.length === 2);
}

// ---------------- Мелкие помощники ----------------
{
  check("слово без знаков", normalizeWord("World!") === "world");
  check("слова со пробелами", splitWords("a b  c").length === 3);
}

if (failed) {
  console.log(`\nПровалено проверок: ${failed}`);
  process.exit(1);
}
console.log("\nВсе проверки пройдены");
