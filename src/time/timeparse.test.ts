import { describe, expect, it } from "vitest";
import { parseTask } from "../timeparse";
import type { Lang } from "../i18n";

// "Now" is fixed: Friday 2026-12-11 14:00 local time.
const NOW = new Date(2026, 11, 11, 14, 0);

const fmt = (ms: number | null) => {
  if (ms === null) return "null";
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getDate()}/${d.getMonth() + 1} ${p(d.getHours())}:${p(d.getMinutes())}`;
};

type Case = [input: string, text: string, due: string];

const CASES: Record<Lang, Case[]> = {
  vi: [
    ["họp team lúc 15h30", "Họp team", "11/12 15:30"],
    ["gọi mẹ 8h tối", "Gọi mẹ", "11/12 20:00"],
    ["nộp báo cáo sau 30 phút", "Nộp báo cáo", "11/12 14:30"],
    ["uống thuốc 2 tiếng nữa", "Uống thuốc", "11/12 16:00"],
    ["đi chợ sáng mai", "Đi chợ", "12/12 08:00"],
    ["trả sách thứ 6", "Trả sách", "18/12 09:00"],
    ["sinh nhật Lan 20/12", "Sinh nhật Lan", "20/12 09:00"],
    ["nhắc tôi gọi chị Mai lúc 9h sáng mai", "Gọi chị Mai", "12/12 09:00"],
    ["họp 4h", "Họp", "11/12 16:00"],
    ["mua sữa", "Mua sữa", "null"],
    ["dọn nhà chủ nhật", "Dọn nhà", "13/12 09:00"],
    ["họp thứ 2 tuần sau 10h", "Họp", "14/12 10:00"],
    ["ăn trưa 12h", "Ăn trưa", "12/12 12:00"],
    ["xem phim 9h kém 15 tối", "Xem phim", "11/12 20:45"],
    ["mua 2 cái bánh", "Mua 2 cái bánh", "null"],
    ["gọi điện 15:00", "Gọi điện", "11/12 15:00"],
    ["nấu cơm sau nửa tiếng", "Nấu cơm", "11/12 14:30"],
    ["học bài 8h rưỡi tối nay", "Học bài", "11/12 20:30"],
    ["chạy bộ 6h sáng", "Chạy bộ", "12/12 06:00"],
    ["Mai đi khám răng 9h", "Đi khám răng", "12/12 09:00"],
    ["gặp chị Mai", "Gặp chị Mai", "null"],
    ["gửi mail sau 2h", "Gửi mail", "11/12 16:00"],
    ["review code 1,5 tiếng nữa", "Review code", "11/12 15:30"],
  ],
  en: [
    ["team meeting at 3:30pm", "Team meeting", "11/12 15:30"],
    ["call mom at 8pm", "Call mom", "11/12 20:00"],
    ["submit report in 30 minutes", "Submit report", "11/12 14:30"],
    ["take medicine in 2 hours", "Take medicine", "11/12 16:00"],
    ["groceries tomorrow morning", "Groceries", "12/12 08:00"],
    ["return book on friday", "Return book", "18/12 09:00"],
    ["Lan's birthday Dec 20", "Lan's birthday", "20/12 09:00"],
    ["remind me to call Mai at 9am tomorrow", "Call Mai", "12/12 09:00"],
    ["meeting at 4", "Meeting", "11/12 16:00"],
    ["buy milk", "Buy milk", "null"],
    ["clean the house sunday", "Clean the house", "13/12 09:00"],
    ["demo next monday 10am", "Demo", "14/12 10:00"],
    ["lunch at noon", "Lunch", "12/12 12:00"],
    ["call back 15:00", "Call back", "11/12 15:00"],
    ["cook dinner in half an hour", "Cook dinner", "11/12 14:30"],
    ["study tonight", "Study", "11/12 20:00"],
    ["run 6am", "Run", "12/12 06:00"],
    ["buy 2 cakes", "Buy 2 cakes", "null"],
    ["send email 1 hour from now", "Send email", "11/12 15:00"],
  ],
  zh: [
    ["下午3点半开会", "开会", "11/12 15:30"],
    ["晚上8点给妈妈打电话", "给妈妈打电话", "11/12 20:00"],
    ["30分钟后交报告", "交报告", "11/12 14:30"],
    ["两小时后吃药", "吃药", "11/12 16:00"],
    ["明天早上买菜", "买菜", "12/12 08:00"],
    ["周五还书", "还书", "18/12 09:00"],
    ["12月20日小兰生日", "小兰生日", "20/12 09:00"],
    ["提醒我明天上午9点给小麦打电话", "给小麦打电话", "12/12 09:00"],
    ["下周一上午10点演示", "演示", "14/12 10:00"],
    ["买牛奶", "买牛奶", "null"],
    ["15:00 回电话", "回电话", "11/12 15:00"],
    ["半小时后做饭", "做饭", "11/12 14:30"],
    ["今晚学习", "学习", "11/12 20:00"],
    ["星期天打扫房间", "打扫房间", "13/12 09:00"],
  ],
  ja: [
    ["15時半にチーム会議", "チーム会議", "11/12 15:30"],
    ["夜8時に母に電話", "母に電話", "11/12 20:00"],
    ["30分後にレポート提出", "レポート提出", "11/12 14:30"],
    ["2時間後に薬を飲む", "薬を飲む", "11/12 16:00"],
    ["明日の朝 買い物", "買い物", "12/12 08:00"],
    ["金曜に本を返す", "本を返す", "18/12 09:00"],
    ["12月20日 花子の誕生日", "花子の誕生日", "20/12 09:00"],
    ["来週の月曜10時にデモ", "デモ", "14/12 10:00"],
    ["牛乳を買う", "牛乳を買う", "null"],
    ["午後3時に電話", "電話", "11/12 15:00"],
    ["今夜 勉強", "勉強", "11/12 20:00"],
    ["日曜日に掃除", "掃除", "13/12 09:00"],
  ],
};

for (const [lang, cases] of Object.entries(CASES) as [Lang, Case[]][]) {
  describe(`parseTask (${lang})`, () => {
    for (const [input, text, due] of cases) {
      it(input, () => {
        const r = parseTask(input, NOW, lang);
        expect({ text: r.text, due: fmt(r.due) }).toEqual({ text, due });
      });
    }
  });
}
