// Tiếng Việt — hiểu thời gian trong câu kiểu:
//   "họp team lúc 15h30", "gọi mẹ 8h tối", "nộp báo cáo sau 30 phút",
//   "uống thuốc 2 tiếng nữa", "đi chợ sáng mai", "trả sách thứ 6", "sinh nhật Lan 20/12"
// Trả về nội dung việc (đã bỏ phần thời gian) và hạn nhắc (epoch ms) nếu có.

import type { ParsedTask } from "./common";

// Ranh giới từ (\b không dùng được với chữ có dấu).
const B = String.raw`(?<=^|[\s,.;!?(])`;
const E = String.raw`(?=$|[\s,.;!?)])`;

const NUM = String.raw`(\d+(?:[.,]\d+)?|nửa|một|hai|ba|năm|mười|mười lăm)`;
const UNIT = String.raw`(phút|ph|p|giờ|tiếng|h)`;
// "(?<!tuần\s+)": "thứ 2 tuần sau 10h" không phải "sau 10 tiếng"
const REL_BEFORE = new RegExp(`${B}(?<!tuần\\s+)(?:sau|trong)\\s+${NUM}\\s*${UNIT}(?:\\s+nữa)?${E}`, "i");
const REL_AFTER = new RegExp(`${B}${NUM}\\s*${UNIT}\\s+nữa${E}`, "i");

const PERIOD = "(sáng|trưa|chiều|tối|đêm)";
// 15h, 15h30, 8 giờ 30 phút, 8h rưỡi, 9h kém 15, 15:30 + buổi (tuỳ chọn)
const TIME = new RegExp(
  `${B}(?:(?:vào\\s+)?lúc\\s+)?(\\d{1,2})\\s*(?:(?:h|giờ)\\s*(\\d{1,2}|rưỡi|kém\\s*\\d{1,2})?\\s*(?:phút|p)?|:(\\d{2}))(?:\\s+${PERIOD})?${E}`,
  "i",
);
const PERIOD_DAY = new RegExp(`${B}${PERIOD}\\s+(nay|mai|mốt)${E}`, "i");
// Chữ thường để không bắt nhầm tên người như "chị Mai" (riêng đầu câu thì "Mai ..." = ngày mai).
const DAY = new RegExp(`${B}(ngày mai|mai|hôm nay|ngày kia|ngày mốt|mốt)${E}`);
const DAY_AT_START = /^\s*(Mai|Ngày mai|Hôm nay|Ngày kia|Ngày mốt|Mốt)(?=\s)/;
const WEEKDAY = new RegExp(
  `${B}(?:vào\\s+)?(?:thứ\\s*(hai|ba|tư|năm|sáu|bảy|bẩy|[2-7])|(chủ\\s*nhật|cn))(?:\\s+(tuần\\s+(?:sau|tới)))?${E}`,
  "i",
);
const DATE = new RegExp(`${B}(?:ngày\\s+)?(\\d{1,2})\\/(\\d{1,2})(?:\\/(\\d{2,4}))?${E}`);
const PREFIX = /^\s*nhắc\s+(?:(?:tôi|mình|em|anh|chị|tớ|tao)\s+)?(?:là\s+)?/i;

const WORD_NUM: Record<string, number> = {
  nửa: 0.5, một: 1, hai: 2, ba: 3, năm: 5, mười: 10, "mười lăm": 15,
};
const WEEKDAY_NUM: Record<string, number> = {
  // ISO: thứ 2 = 1 ... chủ nhật = 7
  hai: 1, ba: 2, tư: 3, năm: 4, sáu: 5, bảy: 6, bẩy: 6,
  "2": 1, "3": 2, "4": 3, "5": 4, "6": 5, "7": 6,
};
const PERIOD_DEFAULT_HOUR: Record<string, number> = {
  sáng: 8, trưa: 12, chiều: 15, tối: 20, đêm: 22,
};

function toNumber(s: string): number {
  const w = WORD_NUM[s.toLowerCase()];
  return w ?? parseFloat(s.replace(",", "."));
}

/** Giờ 12 tiếng + buổi → giờ 24 tiếng. */
function applyPeriod(hour: number, period: string | undefined): number {
  switch (period?.toLowerCase()) {
    case "chiều":
    case "tối":
      return hour < 12 ? hour + 12 : hour;
    case "đêm":
      return hour >= 7 && hour < 12 ? hour + 12 : hour === 12 ? 0 : hour;
    case "trưa":
      return hour <= 4 ? hour + 12 : hour;
    case "sáng":
      return hour === 12 ? 0 : hour;
    default:
      return hour;
  }
}

const isoDow = (d: Date) => ((d.getDay() + 6) % 7) + 1; // T2 = 1 ... CN = 7

function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

function addDays(d: Date, n: number): Date {
  const r = new Date(d);
  r.setDate(r.getDate() + n);
  return r;
}

function cleanText(s: string): string {
  const t = s
    .replace(/\s+/g, " ")
    .replace(/(?:^|\s)(?:vào lúc|vào|lúc)\s*$/i, "")
    .replace(/^[\s,.;:-]+|[\s,;:-]+$/g, "")
    .trim();
  return t.charAt(0).toUpperCase() + t.slice(1);
}

export function parseVi(input: string, now: Date = new Date()): ParsedTask {
  let s = input.replace(PREFIX, "");
  const take = (re: RegExp): RegExpExecArray | null => {
    const m = re.exec(s);
    if (m) s = s.slice(0, m.index) + " " + s.slice(m.index + m[0].length);
    return m;
  };

  // 1) Thời gian tương đối: "sau 30 phút", "2 tiếng nữa"
  const rel = take(REL_BEFORE) ?? take(REL_AFTER);
  if (rel) {
    const n = toNumber(rel[1]);
    const unit = rel[2].toLowerCase();
    const minutes = unit.startsWith("p") ? n : n * 60;
    return { text: cleanText(s), due: now.getTime() + Math.round(minutes * 60_000) };
  }

  // 2) Thời gian tuyệt đối: ngày + giờ
  let periodHint: string | undefined;
  let dayOffset: number | null = null;
  let base: Date | null = null; // ngày cụ thể (thứ / dd/mm)

  const pd = take(PERIOD_DAY);
  if (pd) {
    periodHint = pd[1];
    dayOffset = { nay: 0, mai: 1, mốt: 2 }[pd[2].toLowerCase()] ?? 0;
  }
  const day = take(DAY) ?? take(DAY_AT_START);
  if (day) {
    dayOffset =
      { "hôm nay": 0, mai: 1, "ngày mai": 1, "ngày kia": 2, "ngày mốt": 2, mốt: 2 }[day[1].toLowerCase()] ?? 0;
  }
  const wd = take(WEEKDAY);
  if (wd) {
    const target = wd[2] ? 7 : WEEKDAY_NUM[wd[1].toLowerCase()];
    const today = startOfDay(now);
    if (wd[3]) {
      // "thứ 2 tuần sau": ngày đó trong tuần kế tiếp (tuần tính từ thứ 2)
      const nextMonday = addDays(today, 8 - isoDow(today));
      base = addDays(nextMonday, target - 1);
    } else {
      const delta = (target - isoDow(today) + 7) % 7;
      base = addDays(today, delta); // delta = 0 (hôm nay) sẽ xử lý ở dưới nếu giờ đã qua
    }
  }
  const dm = take(DATE);
  if (dm) {
    const d = +dm[1], m = +dm[2];
    let y = dm[3] ? +dm[3] : now.getFullYear();
    if (y < 100) y += 2000;
    if (d >= 1 && d <= 31 && m >= 1 && m <= 12) {
      base = new Date(y, m - 1, d);
      if (!dm[3] && base < startOfDay(now)) base = new Date(y + 1, m - 1, d);
    }
  }

  let hour: number | null = null;
  let minute = 0;
  let period = periodHint;
  const tm = take(TIME);
  if (tm) {
    const h = +tm[1];
    let mi = 0;
    let hh = h;
    const minPart = tm[2]?.toLowerCase();
    if (minPart === "rưỡi") mi = 30;
    else if (minPart?.startsWith("kém")) {
      mi = 60 - +minPart.replace(/\D/g, "");
      hh = h - 1;
    } else if (minPart) mi = +minPart;
    else if (tm[3]) mi = +tm[3];
    period = tm[4] ?? periodHint;
    if (hh >= 0 && hh <= 23 && mi >= 0 && mi <= 59) {
      hour = applyPeriod(hh, period);
      minute = mi;
    }
  }

  if (hour === null && dayOffset === null && base === null && !period) {
    return { text: cleanText(input.replace(PREFIX, "")), due: null };
  }

  const explicitDay = dayOffset !== null || base !== null;
  let date = base ?? addDays(startOfDay(now), dayOffset ?? 0);
  if (hour === null) {
    hour = period ? PERIOD_DEFAULT_HOUR[period.toLowerCase()] : 9;
  }
  const at = (d: Date, h: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate(), h, minute);
  let due = at(date, hour);

  if (due <= now) {
    if (!explicitDay && !period && hour < 12 && at(date, hour + 12) > now) {
      // "4h" nói lúc 14:00 nghĩa là 16:00
      due = at(date, hour + 12);
    } else if (!explicitDay || (wd && !wd[3] && !dm)) {
      // Giờ đã qua: chuyển sang ngày mai (hoặc thứ đó tuần sau)
      date = addDays(date, wd ? 7 : 1);
      due = at(date, hour);
    }
  }
  return { text: cleanText(s), due: due.getTime() };
}
