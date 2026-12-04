import { describe, expect, it } from "vitest";
import { deviceRows, startBlocked } from "./devices";

const ok = { midi: "USB MIDI 鍵盤", audio: "スピーカー" };

describe("機器の状態（C5）", () => {
  it("MIDI 機器か音声の出力先が未検出なら押せず、戻ると押せる", () => {
    expect(startBlocked(ok)).toBe(false);
    expect(startBlocked({ ...ok, midi: null })).toBe(true);
    expect(startBlocked({ ...ok, audio: null })).toBe(true);
    expect(startBlocked(ok)).toBe(false);
  });

  it("まだ調べていないときは止めない", () => {
    expect(startBlocked(null)).toBe(false);
  });

  it("行はボードの文言（接続済み、未検出、未受信、受信済み）", () => {
    expect(
      deviceRows(ok, null).map((r) => [r.value, r.status, r.state]),
    ).toEqual([
      ["USB MIDI 鍵盤", "接続済み", "ok"],
      ["スピーカー", "接続済み", "ok"],
      ["—", "未受信", ""],
    ]);
    expect(deviceRows({ ...ok, midi: null }, null)[0]).toEqual({
      key: "MIDI 機器",
      value: "—",
      status: "未検出",
      state: "ng",
    });
    expect(deviceRows(ok, 60)[2]).toEqual({
      key: "試し弾き",
      value: "C4",
      status: "受信済み",
      state: "ok",
    });
  });
});
