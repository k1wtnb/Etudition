// 画面の文言（モダン版のボードの gen.py と同じ。UI-03 で照合する）。ボタンは操作の名前、状態は名詞句、知らせは文。

/** 判定の語（ボードの WORD）。 */
export const WORD = {
  ok: "正確",
  early: "早い",
  late: "遅い",
  wrong: "音違い",
  missed: "弾き漏れ",
  length: "長さ違い",
  extra: "余分な音",
} as const;

export type ReviewKind = Exclude<keyof typeof WORD, "ok">;

/** 判定の図記号（Sprite の symbol の名前）。 */
export const ICON: Record<keyof typeof WORD, string> = {
  ok: "ok",
  early: "early",
  late: "late",
  wrong: "wrong",
  missed: "miss",
  length: "len",
  extra: "extra",
};

/** 判定の色の分類（ボードの CAT）。 */
export const CAT: Record<keyof typeof WORD, "ok" | "timing" | "pitch" | "len"> =
  {
    ok: "ok",
    early: "timing",
    late: "timing",
    wrong: "pitch",
    missed: "pitch",
    extra: "pitch",
    length: "len",
  };

export const T = {
  openScore: "楽譜を開く",
  formats: "MusicXML（.musicxml、.mxl）",
  dropHint: "ファイルをここにドロップしても開けます。",
  recent: "最近の曲",
  last: "前回",
  notFound: "見つかりません",
  startHere: "ここから始める",
  devices: "機器",
  cannotOpen: "この楽譜は開けません",
  close: "閉じる",
  openOther: "別の楽譜を開く",
  back: "戻る",
  tempo: "テンポ",
  scoreTempo: "楽譜のテンポ",
  resetTempo: "楽譜どおりに戻す",
  start: "練習を始める",
  countIn: "前カウント",
  ready: "構える間",
  stoppedTitle: "練習を止めました。",
  stoppedDetail: "この回は記録していません。",
  practicing: "練習中",
  stop: "止める",
  measure: "小節",
  beat: "拍",
  recentMarks: "直近の仮判定",
  provisional: "仮の判定",
  lastInput: "最後の入力",
  passed: "合格",
  failed: "不合格",
  stalled: "止まった",
  invalid: "無効",
  used: "合否の対象",
  unused: "合否の対象外",
  cause: "不合格の原因",
  mistakes: "誤りのある音符",
  mistakesUntilStop: "止まるまでの誤りのある音符",
  review: "振り返る",
  again: "もう一度",
  otherSong: "別の曲を開く",
  fromHere: "ここから始める",
  recorded: "記録済み",
  notRecorded: "未記録",
  noRecord:
    "記録先のフォルダに書き込めなかったため、この回は記録できませんでした。",
  repeat: "繰り返し",
  model: "お手本",
  played: "弾いた音",
  prev: "前へ",
  next: "次へ",
  stopPos: "止まった位置",
  range: "範囲",
  rangeFrom: "小節目から",
  rangeTo: "小節目まで",
  wholeSong: "全曲に戻す",
  changeRange: "範囲を変える",
  lowMeasures: "誤りの割合が大きい小節",
} as const;

/** 何回目（1 始まり）。 */
export function passWord(pass: number): string {
  return `${pass} 回目`;
}

/** 小節の番号（文書の順番に 1 を足す。仕様書 8 章）。 */
export function measureWord(measureIndex: number): string {
  return `${measureIndex + 1} 小節目`;
}

/** 止まった位置から始めた回の文（全曲の回と区別する。REQ-116）。 */
export function startedSentence(measureIndex: number, pass: number): string {
  return `${measureWord(measureIndex)}（${passWord(pass)}）から始めた回です。`;
}

/** 範囲を指定した回の文（全曲の回と区別する。REQ-051）。 */
export function rangeSentence(from: number, to: number): string {
  return from === to
    ? `${measureWord(from)}だけの回です。`
    : `${from + 1}〜${measureWord(to)}だけの回です。`;
}

/** 範囲の途中の止まった位置から始めた回の文（REQ-116、Q-61）。 */
export function startedInRangeSentence(
  measureIndex: number,
  pass: number,
  to: number,
): string {
  return `${measureWord(measureIndex)}（${passWord(pass)}）から ${measureWord(to)}までの回です。`;
}

/** 選べない範囲の知らせ（理由と、次にすること）。 */
export const RANGE_ERROR = {
  outside: {
    title: "範囲の外の小節へ戻るため、始められません。",
    detail: "繰り返しやかっこを、続けて弾ける範囲で選んでください。",
  },
  empty: {
    title: "範囲に音符がないため、始められません。",
    detail: "音符のある小節を含む範囲を選んでください。",
  },
} as const;

/** 不合格の文（届かなかった項目の名前を並べる）。 */
export function failSentence(names: string[]): string {
  return `${names.join("と")}の点数が合格の線に届きませんでした。`;
}

/** 止まった回の文。 */
export function stalledSentence(measureIndex: number, pass: number): string {
  return `${measureWord(measureIndex)}（${passWord(pass)}）で演奏が止まったため、この回は採点していません。`;
}
