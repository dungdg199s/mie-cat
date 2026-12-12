// Hiểu thời gian trong câu, 4 ngôn ngữ. Thử ngôn ngữ đang chọn trước, rồi các ngôn ngữ còn lại
// (người dùng có thể gõ lẫn), lấy kết quả đầu tiên tìm được thời gian.
import { getLang, type Lang } from "./i18n";
import type { ParsedTask } from "./time/common";
import { parseEn } from "./time/en";
import { parseJa } from "./time/ja";
import { parseVi } from "./time/vi";
import { parseZh } from "./time/zh";

export type { ParsedTask } from "./time/common";
export { formatDue } from "./ui";

const PARSERS: Record<Lang, (input: string, now: Date) => ParsedTask> = {
  en: parseEn,
  vi: parseVi,
  zh: parseZh,
  ja: parseJa,
};

export function parseTask(input: string, now: Date = new Date(), lang: Lang = getLang()): ParsedTask {
  const order = [lang, ...(Object.keys(PARSERS) as Lang[]).filter((l) => l !== lang)];
  let first: ParsedTask | null = null;
  for (const l of order) {
    const r = PARSERS[l](input, now);
    if (r.due !== null) return r;
    first ??= r;
  }
  return first!;
}
