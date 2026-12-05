import { describe, expect, it } from "vitest";
import { type KeyContext, keyAction } from "./keys";

const ctx = (over: Partial<KeyContext>): KeyContext => ({
  screen: "prep",
  dialog: false,
  canStart: true,
  canReview: true,
  canPrev: true,
  canNext: true,
  ...over,
});
const press = (key: string, o: { ctrl?: boolean; inInput?: boolean } = {}) => ({
  key,
  ctrl: o.ctrl ?? false,
  inInput: o.inInput ?? false,
});

describe("キーボードの近道（UI-06）", () => {
  it("画面ごとの割り当て", () => {
    expect(keyAction(press(" "), ctx({}))).toBe("start");
    expect(keyAction(press("ArrowUp"), ctx({}))).toBe("tempoUp");
    expect(keyAction(press("ArrowDown"), ctx({ screen: "result" }))).toBe(
      "tempoDown",
    );
    expect(keyAction(press("Escape"), ctx({ screen: "practice" }))).toBe(
      "stop",
    );
    expect(keyAction(press("ArrowRight"), ctx({ screen: "result" }))).toBe(
      "review",
    );
    expect(keyAction(press("ArrowLeft"), ctx({ screen: "review" }))).toBe(
      "prev",
    );
    expect(keyAction(press("ArrowRight"), ctx({ screen: "review" }))).toBe(
      "next",
    );
    expect(keyAction(press("o", { ctrl: true }), ctx({ screen: "open" }))).toBe(
      "open",
    );
    expect(keyAction(press("Escape"), ctx({ dialog: true }))).toBe("close");
  });

  it("ボタンが押せないときは働かない", () => {
    expect(keyAction(press(" "), ctx({ canStart: false }))).toBeNull();
    expect(
      keyAction(
        press("ArrowRight"),
        ctx({ screen: "result", canReview: false }),
      ),
    ).toBeNull();
    expect(
      keyAction(press("ArrowRight"), ctx({ screen: "review", canNext: false })),
    ).toBeNull();
  });

  it("文字の入力欄の中と、ダイアログの下と、演奏中の Ctrl+O では働かない", () => {
    expect(keyAction(press(" ", { inInput: true }), ctx({}))).toBeNull();
    expect(keyAction(press(" "), ctx({ dialog: true }))).toBeNull();
    expect(
      keyAction(press("o", { ctrl: true }), ctx({ screen: "practice" })),
    ).toBeNull();
    expect(keyAction(press(" "), ctx({ screen: "practice" }))).toBeNull();
  });
});
