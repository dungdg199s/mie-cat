// English — "team meeting at 3:30pm", "call mom in 30 minutes", "gym tomorrow morning",
// "return book on friday", "demo next monday 10am", "Lan's birthday Dec 20", "remind me to ..."
import { emptyParts, resolve, taker, tidy, type ParsedTask } from "./common";

const B = String.raw`(?<=^|[\s,.;!?(])`;
const E = String.raw`(?=$|[\s,.;!?)])`;

const WORD_NUM: Record<string, number> = { a: 1, an: 1, one: 1, two: 2, three: 3, five: 5, ten: 10, fifteen: 15, twenty: 20, thirty: 30, "half an": 0.5, half: 0.5 };
const NUM = String.raw`(\d+(?:\.\d+)?|half an|half|an|a|one|two|three|five|ten|fifteen|twenty|thirty)`;
const UNIT = String.raw`(minutes?|mins?|m|hours?|hrs?|h)`;
const REL = new RegExp(`${B}(?:in|after)\\s+${NUM}\\s*${UNIT}${E}`, "i");
const REL_FROM_NOW = new RegExp(`${B}${NUM}\\s*${UNIT}\\s+from\\s+now${E}`, "i");

// 3pm, 3:30 pm, at 9, at 15:30, 15:30, noon, midnight
const TIME_AMPM = new RegExp(`${B}(?:at\\s+)?(\\d{1,2})(?::(\\d{2}))?\\s*(am|pm|a\\.m\\.|p\\.m\\.)(?=$|[\\s,.;!?)])`, "i");
const TIME_24 = new RegExp(`${B}(?:at\\s+)?(\\d{1,2}):(\\d{2})${E}`, "i");
const TIME_AT = new RegExp(`${B}at\\s+(\\d{1,2})${E}`, "i");
const NOON = new RegExp(`${B}(?:at\\s+)?(noon|midday|midnight)${E}`, "i");

const PERIOD = new RegExp(`${B}(this\\s+morning|this\\s+afternoon|this\\s+evening|tonight|(?:in\\s+the\\s+)?(morning|afternoon|evening|night))${E}`, "i");
const DAY = new RegExp(`${B}(day\\s+after\\s+tomorrow|tomorrow|today|tmr|tmrw)${E}`, "i");
const WEEKDAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const WEEKDAY = new RegExp(`${B}(?:on\\s+)?(next\\s+|this\\s+)?(mon|tue|tues|wed|thu|thur|thurs|fri|sat|sun)(?:day|nesday|sday|urday|rsday)?${E}`, "i");
const MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DATE_MD = new RegExp(`${B}(?:on\\s+)?(jan|feb|mar|apr|may|jun|jul|aug|sep|sept|oct|nov|dec)[a-z]*\\.?\\s+(\\d{1,2})(?:st|nd|rd|th)?(?:,?\\s+(\\d{4}))?${E}`, "i");
const DATE_DM = new RegExp(`${B}(?:on\\s+)?(\\d{1,2})(?:st|nd|rd|th)?\\s+(jan|feb|mar|apr|may|jun|jul|aug|sep|sept|oct|nov|dec)[a-z]*\\.?(?:\\s+(\\d{4}))?${E}`, "i");
const DATE_SLASH = new RegExp(`${B}(?:on\\s+)?(\\d{1,2})\\/(\\d{1,2})(?:\\/(\\d{2,4}))?${E}`);
const PREFIX = /^\s*remind\s+me\s+(?:to\s+|about\s+|that\s+)?/i;
const DANGLING = /(?:^|\s)(?:at|on|in|by)\s*$/i;

const num = (s: string) => WORD_NUM[s.toLowerCase()] ?? parseFloat(s);

export function parseEn(input: string, now: Date = new Date()): ParsedTask {
  const st = { s: input.replace(PREFIX, "") };
  const take = taker(st);

  const rel = take(REL) ?? take(REL_FROM_NOW);
  if (rel) {
    const n = num(rel[1]);
    const minutes = /^m/i.test(rel[2]) ? n : n * 60;
    return { text: tidy(st.s.replace(DANGLING, "")), due: now.getTime() + Math.round(minutes * 60_000) };
  }

  const p = emptyParts();
  const period = take(PERIOD);
  let periodName = "";
  if (period) {
    periodName = (period[2] ?? period[1]).toLowerCase();
    if (/^(this|tonight)/i.test(period[1])) p.dayOffset = 0;
  }
  const day = take(DAY);
  if (day) {
    const d = day[1].toLowerCase().replace(/\s+/g, " ");
    p.dayOffset = d === "today" ? 0 : d.startsWith("day after") ? 2 : 1;
  }
  const wd = take(WEEKDAY);
  if (wd) {
    p.weekday = WEEKDAYS.findIndex((w) => w.startsWith(wd[2].toLowerCase().slice(0, 3))) + 1;
    p.nextWeek = /^next/i.test(wd[1] ?? "");
  }
  const md = take(DATE_MD);
  const dm = md ? null : take(DATE_DM);
  if (md) p.date = { m: MONTHS.indexOf(md[1].toLowerCase().slice(0, 3)) + 1, d: +md[2], y: md[3] ? +md[3] : undefined };
  else if (dm) p.date = { m: MONTHS.indexOf(dm[2].toLowerCase().slice(0, 3)) + 1, d: +dm[1], y: dm[3] ? +dm[3] : undefined };
  else {
    const sl = take(DATE_SLASH);
    if (sl && +sl[1] <= 12 && +sl[2] <= 31) p.date = { m: +sl[1], d: +sl[2], y: sl[3] ? +sl[3] : undefined };
  }

  const ampm = take(TIME_AMPM);
  if (ampm) {
    let h = +ampm[1] % 12;
    if (/^p/i.test(ampm[3])) h += 12;
    p.hour = h;
    p.minute = ampm[2] ? +ampm[2] : 0;
    p.ampmKnown = true;
  } else {
    const noon = take(NOON);
    if (noon) {
      p.hour = /midnight/i.test(noon[1]) ? 0 : 12;
      p.ampmKnown = true;
    } else {
      const t24 = take(TIME_24) ?? take(TIME_AT);
      if (t24 && +t24[1] <= 23 && (!t24[2] || +t24[2] <= 59)) {
        p.hour = +t24[1];
        p.minute = t24[2] ? +t24[2] : 0;
        p.ampmKnown = p.hour >= 13;
      }
    }
  }
  if (periodName) {
    if (p.hour !== null && !p.ampmKnown && p.hour < 12 && /afternoon|evening|night|tonight/.test(periodName)) {
      p.hour += 12;
      p.ampmKnown = true;
    } else if (p.hour === null) {
      p.defaultHour = /morning/.test(periodName) ? 8 : /afternoon/.test(periodName) ? 15 : 20;
    }
  }

  const due = resolve(p, now);
  return { text: tidy(st.s.replace(DANGLING, "")) || tidy(input), due };
}
