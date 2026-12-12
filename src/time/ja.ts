// 日本語 — "15時半にチーム会議"、"30分後に母に電話"、"明日の朝ジム"、
// "金曜に本を返す"、"来週の月曜10時にデモ"、"12月20日 花子の誕生日"
import { emptyParts, resolve, taker, tidy, type ParsedTask } from "./common";

const REL = /(\d+(?:\.\d+)?)\s*(分|時間)\s*後/;
const REL_HALF = /半時間後|30分後/;
const PERIOD = "(午前|午後|朝|昼|夕方|夜|今夜|今晩|明朝)";
// 午後3時半 / 15時30分 / 15:30 / 夜8時
const TIME = new RegExp(`${PERIOD}?\\s*(\\d{1,2})\\s*(?:時|:|:)\\s*(半|\\d{1,2}\\s*分?)?`);
const PERIOD_ONLY = new RegExp(`${PERIOD}(?:に|の)?`);
const DAY = /(明後日|あさって|明日|あした|あす|今日|きょう)(?:の)?/;
const WEEKDAY = /(来週|今週)?(?:の)?([月火水木金土日])曜(?:日)?/;
const DATE = /(?:(\d{4})年)?(\d{1,2})月(\d{1,2})日/;
const WD: Record<string, number> = { 月: 1, 火: 2, 水: 3, 木: 4, 金: 5, 土: 6, 日: 7 };

function applyPeriod(h: number, period: string | undefined): number {
  if (!period) return h;
  if (/午後|夕方|夜|今夜|今晩/.test(period)) return h < 12 ? h + 12 : h;
  if (period === "昼") return h <= 3 ? h + 12 : h;
  return period === "午前" && h === 12 ? 0 : h;
}

export function parseJa(input: string, now: Date = new Date()): ParsedTask {
  const st = { s: input };
  const take = taker(st);
  // 時間表現を抜いた後に残る助詞(〜に、〜までに、〜の)を片付ける
  const clean = () =>
    tidy(st.s.replace(/^\s*(?:まで)?に\s*|^\s*の\s*|\s*(?:まで)?に\s*$/g, "").replace(/\s+(?:まで)?に\s+/g, " "), /(?:と)?(?:リマインド|通知)して$/);

  if (take(REL_HALF)) return { text: clean(), due: now.getTime() + 30 * 60_000 };
  const rel = take(REL);
  if (rel) {
    const minutes = rel[2] === "分" ? +rel[1] : +rel[1] * 60;
    return { text: clean(), due: now.getTime() + Math.round(minutes * 60_000) };
  }

  const p = emptyParts();
  const day = take(DAY);
  if (day) p.dayOffset = { 今日: 0, きょう: 0, 明日: 1, あした: 1, あす: 1, 明後日: 2, あさって: 2 }[day[1]] ?? 0;
  const wd = take(WEEKDAY);
  if (wd) {
    p.weekday = WD[wd[2]];
    p.nextWeek = wd[1] === "来週";
  }
  const dt = take(DATE);
  if (dt) p.date = { m: +dt[2], d: +dt[3], y: dt[1] ? +dt[1] : undefined };

  const tm = take(TIME);
  let period: string | undefined;
  if (tm) {
    period = tm[1];
    const h = +tm[2];
    const part = tm[3]?.replace(/\s|分/g, "");
    const mi = part === "半" ? 30 : part ? +part : 0;
    if (h >= 0 && h <= 23 && mi <= 59) {
      p.hour = applyPeriod(h, period);
      p.minute = mi;
      p.ampmKnown = !!period || p.hour >= 13;
    }
  } else {
    const po = take(PERIOD_ONLY);
    if (po) period = po[1];
  }
  if (period) {
    if (/今夜|今晩/.test(period)) p.dayOffset ??= 0;
    if (period === "明朝") p.dayOffset ??= 1;
    if (p.hour === null) p.defaultHour = /朝|午前|明朝/.test(period) ? 8 : period === "昼" ? 12 : /午後/.test(period) ? 15 : /夕方/.test(period) ? 18 : 20;
  }

  return { text: clean() || tidy(input), due: resolve(p, now) };
}
