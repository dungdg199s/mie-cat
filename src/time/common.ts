// Phần dùng chung cho các bộ hiểu giờ: kiểu kết quả và cách ghép ngày + giờ thành mốc thời gian.

export interface ParsedTask {
  /** Nội dung việc, đã bỏ phần thời gian */
  text: string;
  /** epoch ms, hoặc null nếu câu không có thời gian */
  due: number | null;
}

/** Những gì một bộ hiểu giờ tìm được trong câu. */
export interface Parts {
  /** 0 = hôm nay, 1 = mai, 2 = ngày kia */
  dayOffset: number | null;
  /** Ngày cụ thể (tháng 1–12) */
  date: { m: number; d: number; y?: number } | null;
  /** Thứ: 1 = thứ Hai … 7 = Chủ Nhật */
  weekday: number | null;
  /** "thứ 2 tuần sau" */
  nextWeek: boolean;
  /** Giờ 0–23 nếu có */
  hour: number | null;
  minute: number;
  /** Đã biết sáng/chiều (am/pm, 下午...) → không tự đoán thêm 12 giờ */
  ampmKnown: boolean;
  /** Chỉ có buổi mà không có giờ (VD "sáng mai") → giờ mặc định */
  defaultHour: number | null;
}

export const emptyParts = (): Parts => ({
  dayOffset: null,
  date: null,
  weekday: null,
  nextWeek: false,
  hour: null,
  minute: 0,
  ampmKnown: false,
  defaultHour: null,
});

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
const addDays = (d: Date, n: number) => {
  const r = new Date(d);
  r.setDate(r.getDate() + n);
  return r;
};
const isoDow = (d: Date) => ((d.getDay() + 6) % 7) + 1;

/** Ghép các phần thành epoch ms; null nếu không có gì về thời gian. */
export function resolve(p: Parts, now: Date): number | null {
  if (p.hour === null && p.dayOffset === null && !p.date && p.weekday === null && p.defaultHour === null) return null;

  const today = startOfDay(now);
  let base: Date | null = null;
  if (p.date) {
    let y = p.date.y ?? now.getFullYear();
    if (y < 100) y += 2000;
    base = new Date(y, p.date.m - 1, p.date.d);
    if (p.date.y === undefined && base < today) base = new Date(y + 1, p.date.m - 1, p.date.d);
  } else if (p.weekday !== null) {
    if (p.nextWeek) {
      const nextMonday = addDays(today, 8 - isoDow(today));
      base = addDays(nextMonday, p.weekday - 1);
    } else {
      base = addDays(today, (p.weekday - isoDow(today) + 7) % 7);
    }
  }
  const explicitDay = base !== null || p.dayOffset !== null;
  let date = base ?? addDays(today, p.dayOffset ?? 0);
  const hour = p.hour ?? p.defaultHour ?? 9;
  const at = (d: Date, h: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate(), h, p.minute);
  let due = at(date, hour);

  if (due <= now) {
    if (!explicitDay && !p.ampmKnown && p.hour !== null && hour < 12 && at(date, hour + 12) > now) {
      // "4" lúc đang 14:00 nghĩa là 16:00
      due = at(date, hour + 12);
    } else if (!explicitDay || (p.weekday !== null && !p.nextWeek && !p.date)) {
      date = addDays(date, p.weekday !== null ? 7 : 1);
      due = at(date, hour);
    }
  }
  return due.getTime();
}

/** Bỏ đoạn khớp `re` khỏi chuỗi (thay bằng khoảng trắng) và trả về kết quả khớp. */
export function taker(state: { s: string }) {
  return (re: RegExp): RegExpExecArray | null => {
    const m = re.exec(state.s);
    if (m) state.s = state.s.slice(0, m.index) + " " + state.s.slice(m.index + m[0].length);
    return m;
  };
}

export function tidy(s: string, extra?: RegExp): string {
  let t = s.replace(/\s+/g, " ");
  if (extra) t = t.replace(extra, " ");
  t = t
    .replace(/\s+/g, " ")
    .replace(/^[\s,.;:、，。・-]+|[\s,;:、，。・-]+$/g, "")
    .trim();
  return t.charAt(0).toUpperCase() + t.slice(1);
}
