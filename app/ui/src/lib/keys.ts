// キーボードの近道（仕様書 8-1、REQ-109、C2）。画面のボタンと同じ操作を呼ぶ。
// ボタンが押せないときと、文字の入力欄の中では働かない。純関数（DOM に触らない）。
import type { Screen } from "./session.svelte";

export type KeyAction =
  | "start"
  | "stop"
  | "close"
  | "tempoUp"
  | "tempoDown"
  | "review"
  | "prev"
  | "next"
  | "open";

/** 押したキー。 */
export type KeyPress = {
  key: string;
  ctrl: boolean;
  /** 文字の入力欄の中か。 */
  inInput: boolean;
};

/** 今の画面と、ボタンが押せるか。 */
export type KeyContext = {
  screen: Screen;
  /** 開けない楽譜の知らせ（ダイアログ）が出ているか。 */
  dialog: boolean;
  /** 「練習を始める」「もう一度」が押せるか。 */
  canStart: boolean;
  /** 「振り返る」が押せるか。 */
  canReview: boolean;
  canPrev: boolean;
  canNext: boolean;
};

/** キーに当たる操作。働かないときは null。 */
export function keyAction(k: KeyPress, c: KeyContext): KeyAction | null {
  if (k.inInput) return null;
  if (c.dialog) return k.key === "Escape" ? "close" : null;
  if (k.ctrl && (k.key === "o" || k.key === "O"))
    return c.screen === "practice" ? null : "open";
  if (k.ctrl) return null;
  switch (c.screen) {
    case "open":
      return null;
    case "practice":
      return k.key === "Escape" ? "stop" : null;
    case "prep":
    case "result":
      if (k.key === " ") return c.canStart ? "start" : null;
      if (k.key === "ArrowUp") return "tempoUp";
      if (k.key === "ArrowDown") return "tempoDown";
      if (k.key === "ArrowRight" && c.screen === "result")
        return c.canReview ? "review" : null;
      return null;
    case "review":
      if (k.key === " ") return c.canStart ? "start" : null;
      if (k.key === "ArrowLeft") return c.canPrev ? "prev" : null;
      if (k.key === "ArrowRight") return c.canNext ? "next" : null;
      return null;
  }
}
