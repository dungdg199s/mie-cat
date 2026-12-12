// 简体中文 — "下午3点半开会"、"30分钟后给妈妈打电话"、"明天早上去健身"、
// "周五还书"、"下周一上午10点演示"、"12月20日小兰生日"、"提醒我……"
import { emptyParts, resolve, taker, tidy, type ParsedTask } from "./common";

const CN: Record<string, number> = { 零: 0, 一: 1, 两: 2, 二: 2, 三: 3, 四: 4, 五: 5, 六: 6, 七: 7, 八: 8, 九: 9, 十: 10, 半: 0.5 };
/** "3" / "十一" / "两" / "半" → số */
function cnNum(s: string): number {
  if (/^\d+(\.\d+)?$/.test(s)) return parseFloat(s);
  if (s === "十") return 10;
  if (s.startsWith("十")) return 10 + (CN[s[1]] ?? 0);
  if (s.length === 2 && s[1] === "十") return (CN[s[0]] ?? 0) * 10;
  if (s.length === 3 && s[1] === "十") return (CN[s[0]] ?? 0) * 10 + (CN[s[2]] ?? 0);
  return CN[s] ?? NaN;
}

const N = "(\\d+(?:\\.\\d+)?|[零一二两三四五六七八九十半]{1,3})";
const REL = new RegExp(`(?:过)?${N}\\s*(分钟|分|个?小时|个?钟头)(?:以?后|之后)`);
const REL_HALF = /半\s*(?:个)?小时(?:以?后|之后)/;
const PERIOD = "(凌晨|早上|早晨|上午|中午|下午|傍晚|晚上|今晚|明早|明晚)";
// 下午3点半 / 3点15分 / 15:30 / 晚上8点
const TIME = new RegExp(`${PERIOD}?\\s*${N}\\s*(?:点|點|时|:|:)\\s*(半|一刻|三刻|\\d{1,2}\\s*分?)?`);
const PERIOD_ONLY = new RegExp(PERIOD);
const DAY = /(大后天|后天|明天|今天|明日|今日)/;
const WEEKDAY = /(下个?|这个?|本)?(?:周|星期|礼拜)([一二三四五六日天])/;
const DATE = /(?:(\d{4})年)?(\d{1,2})月(\d{1,2})[日号]?/;
const PREFIX = /^\s*(?:请)?提醒我(?:一下)?/;
const WD: Record<string, number> = { 一: 1, 二: 2, 三: 3, 四: 4, 五: 5, 六: 6, 日: 7, 天: 7 };

function applyPeriod(h: number, period: string | undefined): number {
  if (!period) return h;
  if (/下午|傍晚|晚上|今晚|明晚/.test(period)) return h < 12 ? h + 12 : h;
  if (period === "中午") return h <= 3 ? h + 12 : h;
  return h === 12 && /凌晨/.test(period) ? 0 : h;
}

export function parseZh(input: string, now: Date = new Date()): ParsedTask {
  const st = { s: input.replace(PREFIX, "") };
  const take = taker(st);
  const clean = () => tidy(st.s, /^\s*(?:在|于)|(?:的时候|时)\s*$/g);

  const half = take(REL_HALF);
  if (half) return { text: clean(), due: now.getTime() + 30 * 60_000 };
  const rel = take(REL);
  if (rel) {
    const n = cnNum(rel[1]);
    if (!isNaN(n)) {
      const minutes = rel[2].startsWith("分") ? n : n * 60;
      return { text: clean(), due: now.getTime() + Math.round(minutes * 60_000) };
    }
  }

  const p = emptyParts();
  const day = take(DAY);
  if (day) p.dayOffset = { 今天: 0, 今日: 0, 明天: 1, 明日: 1, 后天: 2, 大后天: 3 }[day[1]] ?? 0;
  const wd = take(WEEKDAY);
  if (wd) {
    p.weekday = WD[wd[2]];
    p.nextWeek = /下/.test(wd[1] ?? "");
  }
  const dt = take(DATE);
  if (dt) p.date = { m: +dt[2], d: +dt[3], y: dt[1] ? +dt[1] : undefined };

  const tm = take(TIME);
  let period: string | undefined;
  if (tm) {
    period = tm[1];
    let h = cnNum(tm[2]);
    let mi = 0;
    const part = tm[3]?.replace(/\s|分/g, "");
    if (part === "半") mi = 30;
    else if (part === "一刻") mi = 15;
    else if (part === "三刻") mi = 45;
    else if (part) mi = +part;
    if (!isNaN(h) && h >= 0 && h <= 24 && mi <= 59) {
      if (h === 24) h = 0;
      p.hour = applyPeriod(h, period);
      p.minute = mi;
      p.ampmKnown = !!period || p.hour >= 13;
    }
  } else {
    const po = take(PERIOD_ONLY);
    if (po) period = po[1];
  }
  if (period) {
    if (/今晚/.test(period)) p.dayOffset ??= 0;
    if (/明早|明晚/.test(period)) p.dayOffset ??= 1;
    if (p.hour === null) p.defaultHour = /凌晨/.test(period) ? 6 : /早|上午/.test(period) ? 8 : period === "中午" ? 12 : /下午/.test(period) ? 15 : 20;
  }

  return { text: clean() || tidy(input), due: resolve(p, now) };
}
