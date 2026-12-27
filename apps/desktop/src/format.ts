// Numbers, times, and lists written the way the app's language writes them:
// "12.5 ms" and "5%" in English, "12,5 ms" and "%5" in Turkish.

import { language, t } from "./i18n";

const numbers = new Map<string, Intl.NumberFormat>();

function numberFormat(key: string, options: Intl.NumberFormatOptions): Intl.NumberFormat {
  const id = `${language()}|${key}`;
  let format = numbers.get(id);
  if (!format) {
    format = new Intl.NumberFormat(language(), options);
    numbers.set(id, format);
  }
  return format;
}

/** A number with exactly `digits` decimals. */
export function num(value: number, digits = 0): string {
  return numberFormat(`n${digits}`, { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(value);
}

/** A time in milliseconds with its unit, such as "12.5 ms". */
export function ms(value: number, digits = 0): string {
  return t("{value} ms", { value: num(value, digits) });
}

/** A share given as 0 to 100, with the percent sign where the language puts it. */
export function percent(value: number, digits = 0): string {
  return numberFormat(`p${digits}`, { style: "percent", minimumFractionDigits: digits, maximumFractionDigits: digits }).format(value / 100);
}

/** The time of day of `at`, with seconds. */
export function clock(at: number | Date): string {
  return new Intl.DateTimeFormat(language(), { hour: "2-digit", minute: "2-digit", second: "2-digit" }).format(at);
}

/** The time of day of `at`, to the minute. */
export function shortClock(at: number | Date): string {
  return new Intl.DateTimeFormat(language(), { hour: "2-digit", minute: "2-digit" }).format(at);
}

/** The date and time of `at`, for a copied report. */
export function dateTime(at: number | Date): string {
  return new Intl.DateTimeFormat(language(), { dateStyle: "medium", timeStyle: "medium" }).format(at);
}

/** "A", "A and B", "A, B, and C", in the app's language. */
export function list(names: string[]): string {
  return new Intl.ListFormat(language(), { style: "long", type: "conjunction" }).format(names);
}

const UNITS = ["B", "KB", "MB", "GB"];

/** A size in bytes in the largest unit that keeps it above 1. */
export function bytes(value: number): string {
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < UNITS.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${num(size, unit === 0 || size >= 100 ? 0 : 1)} ${UNITS[unit]}`;
}
