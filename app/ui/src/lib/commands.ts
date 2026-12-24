// Tauri のコマンドを呼ぶ薄い関数。名前と引数は Rust の側（app/src-tauri）と合わせる（計画 2-3 の3）。
// 型は Rust から ts-rs で作ったもの（./bindings。手で書き換えない）。
import { Channel, invoke } from "@tauri-apps/api/core";
import type { DeviceStatusView } from "./bindings/DeviceStatusView";
import type { LiveEvent } from "./bindings/LiveEvent";
import type { RecentEntry } from "./bindings/RecentEntry";
import type { RecentView } from "./bindings/RecentView";
import type { ScoreView } from "./bindings/ScoreView";
import type { TempoView } from "./bindings/TempoView";
import type { TrialNote } from "./bindings/TrialNote";
import type { UiTime } from "./bindings/UiTime";

export type {
  DeviceStatusView,
  LiveEvent,
  RecentEntry,
  RecentView,
  ScoreView,
  TempoView,
  TrialNote,
  UiTime,
};

/** 楽譜を読む（Rust の `load_score`）。採点に使えない楽譜は、理由の文字列で失敗する */
export function loadScore(path: string): Promise<ScoreView> {
  return invoke<ScoreView>("load_score", { path });
}

/** 通知を受ける Channel を作る */
function channelTo(onEvent: (ev: LiveEvent) => void): Channel<LiveEvent> {
  const events = new Channel<LiveEvent>();
  events.onmessage = onEvent;
  return events;
}

/** 練習を始める（Rust の `start_practice`）。fromVisit は止まった位置から始める回の、toVisit は範囲を指定した回の最後の、展開した小節の列の番号（REQ-116、REQ-051） */
export function startPractice(
  tempo: TempoView,
  onEvent: (ev: LiveEvent) => void,
  fromVisit: number | null = null,
  toVisit: number | null = null,
): Promise<void> {
  return invoke<void>("start_practice", {
    tempo,
    fromVisit,
    toVisit,
    events: channelTo(onEvent),
  });
}

/** 練習を終える（Rust の `stop_practice`。使う人が閉じた回は記録しない） */
export function stopPractice(): Promise<void> {
  return invoke<void>("stop_practice");
}

/** 開発用のビルドだけ：MIDI ファイルを流し込む（Rust の `feed_midi_file`。REQ-106） */
export function feedMidiFile(
  path: string,
  tempo: TempoView,
  onEvent: (ev: LiveEvent) => void,
  fromVisit: number | null = null,
  toVisit: number | null = null,
): Promise<void> {
  return invoke<void>("feed_midi_file", {
    path,
    tempo,
    fromVisit,
    toVisit,
    events: channelTo(onEvent),
  });
}

/** 最近の曲（Rust の `recent_scores`。新しい順。ファイルが今もあるかを添える。C4） */
export function recentScores(): Promise<RecentView[]> {
  return invoke<RecentView[]>("recent_scores");
}

/** 読み込みに成功した楽譜を最近の曲に記録する（Rust の `remember_score`。開いた日時は Rust の側で付ける） */
export function rememberScore(entry: RecentEntry): Promise<void> {
  return invoke<void>("remember_score", { entry });
}

/** 機器の状態（Rust の `device_status`。C5）。準備の画面が取り直す */
export function deviceStatus(): Promise<DeviceStatusView> {
  return invoke<DeviceStatusView>("device_status");
}

/** 試し弾きを始める（Rust の `start_trial`。Q-58）。押した鍵を onNote で受ける。機器がなければ失敗する */
export function startTrial(onNote: (n: TrialNote) => void): Promise<void> {
  const events = new Channel<TrialNote>();
  events.onmessage = onNote;
  return invoke<void>("start_trial", { events });
}

/** 試し弾きを終える（Rust の `stop_trial`） */
export function stopTrial(): Promise<void> {
  return invoke<void>("stop_trial");
}
