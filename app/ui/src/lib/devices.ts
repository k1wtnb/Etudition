// 機器の状態（C5）と試し弾き（Q-58）の表示の決まり（ボードの 05・15）。
import type { DeviceStatusView } from "./bindings/DeviceStatusView";
import { noteName } from "./present";

/** 機器の状態を取り直す間隔（ミリ秒）。 */
export const DEVICE_POLL_MS = 2000;

/** 機器の状態の 1 行。state は ok（接続済み・受信済み）、ng（未検出）、空（未受信）。 */
export type DeviceRow = {
  key: string;
  value: string;
  status: string;
  state: "ok" | "ng" | "";
};

/** 機器が足りず、練習を始められないか。まだ調べていない（null）ときは止めない（始めるときの確かめが働く）。 */
export function startBlocked(s: DeviceStatusView | null): boolean {
  return s !== null && (s.midi === null || s.audio === null);
}

/** 機器の状態の行（MIDI 機器、音声の出力先、試し弾き）。trialNote は最後に受けた鍵（なければ null）。 */
export function deviceRows(
  s: DeviceStatusView | null,
  trialNote: number | null,
): DeviceRow[] {
  const dev = (key: string, name: string | null | undefined): DeviceRow =>
    name === undefined
      ? { key, value: "—", status: "確認中", state: "" }
      : name === null
        ? { key, value: "—", status: "未検出", state: "ng" }
        : { key, value: name, status: "接続済み", state: "ok" };
  return [
    dev("MIDI 機器", s === null ? undefined : s.midi),
    dev("音声の出力先", s === null ? undefined : s.audio),
    trialNote === null
      ? { key: "試し弾き", value: "—", status: "未受信", state: "" }
      : {
          key: "試し弾き",
          value: noteName(trialNote),
          status: "受信済み",
          state: "ok",
        },
  ];
}
