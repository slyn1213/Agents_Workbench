import type { Reading } from "./model";

export type Marks = Record<string, string>;
const slot = "wm-reading-v1";
export const layoutKey = "wm-recent-layout";
export function loadMarks(): Marks {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(slot) || "{}");
    return saved && typeof saved === "object" && !Array.isArray(saved) ? (saved as Marks) : {};
  } catch {
    return {};
  }
}

export function isUnread(signal: Reading | undefined, marks: Marks) {
  if (!signal) return false;
  const last = marks[signal.key];
  if (last === undefined) return signal.unread ?? true;
  return last !== signal.version;
}

export function saveMark(signal: Reading, unread: boolean) {
  const marks = loadMarks();
  marks[signal.key] = unread ? "unread" : signal.version;
  localStorage.setItem(slot, JSON.stringify(marks));
  return marks;
}
