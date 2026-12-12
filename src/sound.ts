// Âm thanh của Mie (CC0, xem CREDITS.md). Tôn trọng cài đặt bật/tắt và âm lượng.
import { invoke } from "@tauri-apps/api/core";
import { inTauri, settingsApi, type Settings } from "./api";

export type SoundName = "reminder" | "event" | "done" | "mew" | "meow";

const FILES: Record<SoundName, string> = {
  reminder: "/sounds/reminder.wav",
  event: "/sounds/event.wav",
  done: "/sounds/done.mp3",
  mew: "/sounds/mew.wav",
  meow: "/sounds/meow.ogg",
};

let current: Pick<Settings, "sound" | "volume"> = { sound: true, volume: 0.7 };

const volumeListeners = new Set<(v: number) => void>();
function update(s: Pick<Settings, "sound" | "volume">) {
  current = s;
  const v = audioVolume();
  volumeListeners.forEach((fn) => fn(v));
}
settingsApi.get().then(update).catch(() => {});
settingsApi.onChanged(update);

/** Volume skins should use for their own sounds: 0 when sound is off. */
export function audioVolume(): number {
  return current.sound ? Math.min(1, Math.max(0, current.volume)) : 0;
}

/** Called with the new volume when the sound settings change. Returns an unsubscribe function. */
export function onAudioVolume(fn: (v: number) => void): () => void {
  volumeListeners.add(fn);
  return () => volumeListeners.delete(fn);
}

/** `force`: phát cả khi đang tắt tiếng (nút "Nghe thử"). */
export function play(name: SoundName, force = false) {
  if (!current.sound && !force) return;
  const a = new Audio(FILES[name]);
  a.volume = Math.min(1, Math.max(0, current.volume));
  a.play()
    .then(() => inTauri && invoke("js_log", { msg: `sound ok: ${name}` }))
    .catch((e) => inTauri && invoke("js_log", { msg: `sound lỗi (${name}): ${e}` }));
}
