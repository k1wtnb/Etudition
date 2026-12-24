// 練習の流れ（画面の切り替え、楽譜、回の通知）を持つ。画面の部品はこれを読んで描き、操作を呼ぶ。
// 回の通知（Channel）は画面を移っても届くので、受け手は画面の部品ではなくここに置く。
// カーソルと印は Sheet が SVG を直接書き換える（Svelte の状態を通さない）。時刻は表示だけに使う（CLAUDE.md の7章）。

import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type { LoadErrorView } from "./bindings/LoadErrorView";
import type { RunResultView } from "./bindings/RunResultView";
import {
  type DeviceStatusView,
  deviceStatus,
  feedMidiFile,
  type LiveEvent,
  loadScore,
  type RecentView,
  recentScores,
  rememberScore,
  type ScoreView,
  startPractice,
  startTrial,
  stopPractice,
  stopTrial,
  type TempoView,
  type UiTime,
} from "./commands";
import { DEVICE_POLL_MS, startBlocked } from "./devices";
import { droppedScore, launchPath, SCORE_EXTENSIONS } from "./library";
import { type Outcome, outcomeOf } from "./outcome";
import {
  anchorOf,
  beatSymbol,
  initialBpm,
  type MarkKind,
  markKind,
  markStyle,
  quartersAt,
  quarterTempo,
  STOP_STYLE,
  selectStyle,
} from "./present";
import {
  type MeasureRange,
  normalizeRange,
  type RangeProblem,
  rangeVisits,
  type VisitRange,
} from "./range";
import { READY_SECONDS, ReadyTimer } from "./ready";
import {
  type LowMeasure,
  lowMeasures,
  type ReviewItem,
  readoutAt,
  reviewItems,
  stopVisit,
} from "./review";
import { Sheet, type SheetSummary } from "./sheet";
import { CAT } from "./words";

/** 画面。 */
export type Screen = "open" | "prep" | "practice" | "result" | "review";

/** 練習中の段（構える間 → 前カウント → 演奏）。 */
export type Phase = "ready" | "countin" | "play";

/** 準備の画面の知らせ。 */
export type PrepNotice =
  | { kind: "stopped" }
  | { kind: "cannot"; message: string }
  | null;

/** パスからファイルの名前（拡張子を除く）を取り出す。曲の名前に使う。 */
export function titleOf(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? path;
  return name.replace(/\.(musicxml|mxl|xml)$/i, "");
}

const qv = (v: { num: number; den: number }) => v.num / v.den;

class Session {
  screen: Screen = $state("open");
  scorePath = $state("");
  title = $state("");
  score: ScoreView | null = $state(null);
  summary: SheetSummary | null = $state(null);
  /** 機器の状態（準備の画面で取り直す。C5）。まだ調べていなければ null。 */
  devices: DeviceStatusView | null = $state(null);
  /** 試し弾きで最後に受けた鍵（Q-58）。 */
  trialNote: number | null = $state(null);
  private trialOpen = false;
  /** 試し弾きで開いている MIDI 機器の名前（機器が替わったら開き直す）。 */
  private trialDevice: string | null = null;
  /** 最近の曲（新しい順。C4）。 */
  library: RecentView[] = $state([]);
  /** 開けなかった楽譜（ボードの 04）。 */
  loadError: { file: string; error: LoadErrorView } | null = $state(null);
  /** 音楽の拍（四分音符の数）。テンポはこの音符で示して入れる（Q-29）。 */
  beat = $state({ num: 1, den: 1 });
  /** 練習のテンポ（拍の音符の数／分）。 */
  bpm = $state(60);
  /** 楽譜に書かれたテンポ（拍の音符の数／分）。なければ null。 */
  markedBpm: number | null = $state(null);
  /** 選んだ範囲（REQ-051）。全曲なら null。楽譜を開くと全曲に戻る。 */
  range: MeasureRange | null = $state(null);
  running = $state(false);
  /** 練習を始める操作をしてから回が終わるまで（構える間を含む）。 */
  busy = $state(false);
  phase: Phase = $state("ready");
  readyLeft = $state(READY_SECONDS);
  /** 前カウントの拍（1 始まり）と拍の数。 */
  countIn = $state({ beat: 0, beats: 4 });
  /** 演奏中の今の小節・回・拍。 */
  live: {
    measureIndex: number;
    pass: number;
    beat: number;
    beats: number;
  } | null = $state(null);
  /** 直近の仮判定（新しいものが最後。8 つまで）。 */
  recent: MarkKind[] = $state([]);
  received: { note: number; count: number } | null = $state(null);
  notice: PrepNotice = $state(null);
  outcome: Outcome | null = $state(null);
  /** 終わった回の採点の結果（止まった回を含む。無効の回は null）。 */
  result: RunResultView | null = $state(null);
  /** 結果と振り返りの誤りの一覧。 */
  items: ReviewItem[] = $state([]);
  /** 振り返りで選んでいる誤り。 */
  selected = $state(0);
  /** 振り返りで楽譜に出している回。 */
  shownPass = $state(1);
  /** 途中から始めた回（REQ-116、REQ-051）の弾く小節の列。`toVisit` は範囲の終わり（曲の終わりまでなら null）。全曲の回は null。 */
  runStart: {
    visit: number;
    toVisit: number | null;
    /** 止まった位置から始めた回か（範囲の頭から始めた回は false）。 */
    fromStop: boolean;
    measureIndex: number;
    pass: number;
    q: number;
  } | null = $state(null);
  /** 回のテンポ（四分音符／分）。 */
  runTempo: TempoView | null = $state(null);

  /** 楽譜を描く要素。画面を移っても同じ要素を使い回す（楽譜を読み直さない）。 */
  readonly host: HTMLDivElement;
  private sheet: Sheet;
  private frame = 0;
  // 回の始まり：前カウントの最初のクリック（時刻 0）を、Started を受けた時刻とみなす（表示だけ）
  private clock: {
    startedAt: number;
    origin: UiTime;
    tempo: TempoView;
  } | null = null;
  private origin: UiTime | null = null;
  private feedPath: string | null = null;
  private ready = new ReadyTimer(
    READY_SECONDS,
    (left) => {
      this.readyLeft = left;
    },
    () => this.go(),
  );

  constructor() {
    this.host = document.createElement("div");
    this.host.className = "sheet-host";
    this.sheet = new Sheet(this.host);
  }

  /** 拍の音符の四分音符の数。 */
  get beatQ(): number {
    return qv(this.beat);
  }

  /** 展開した曲の終わりの位置（四分音符の数）。最後の小節は、前の小節と同じ長さとみなす。 */
  private get endQ(): number {
    const ms = this.score?.measures ?? [];
    const last = ms.at(-1);
    if (!last) return 0;
    const prev = ms.at(-2);
    const len = prev
      ? qv(last.start_quarters) - qv(prev.start_quarters)
      : 4 * this.beatQ;
    return qv(last.start_quarters) + len;
  }

  /** いちばん長い小節の長さ（前カウントは 1 小節。弱起でも全体の長さで数える）。 */
  private get fullMeasureQ(): number {
    const ms = this.score?.measures ?? [];
    const end = this.endQ;
    let best = 0;
    for (let i = 0; i < ms.length; i++) {
      const next = i + 1 < ms.length ? qv(ms[i + 1].start_quarters) : end;
      best = Math.max(best, next - qv(ms[i].start_quarters));
    }
    return best || 4 * this.beatQ;
  }

  /** 「練習を始める」「もう一度」が押せるか。 */
  get canStart(): boolean {
    return (
      this.score !== null &&
      !this.busy &&
      !(
        this.screen === "prep" &&
        (startBlocked(this.devices) || this.rangeError !== null)
      )
    );
  }

  /** 選んだ範囲の、弾く小節の列。全曲なら null、選べない範囲ならその理由。 */
  private get visits(): VisitRange | RangeProblem | null {
    return this.score && this.range
      ? rangeVisits(this.score, this.range)
      : null;
  }

  /** 選んだ範囲で始められない理由。始められるときは null。 */
  get rangeError(): RangeProblem | null {
    const v = this.visits;
    return typeof v === "string" ? v : null;
  }

  /** 範囲を選ぶ（元の小節の番号。0 始まり、両端を含む）。 */
  setRange(from: number, to: number) {
    if (this.score)
      this.range = normalizeRange({ from, to }, this.score.measure_count);
  }

  /** 誤りの割合が大きい小節（点数の出た回だけ。REQ-050）。 */
  get lows(): LowMeasure[] {
    if (!this.score || !this.result || this.outcome?.kind !== "scored")
      return [];
    const ms = this.score.measures;
    const next = ms[(this.runStart?.toVisit ?? ms.length) + 1];
    return lowMeasures(this.score, this.result, this.items, {
      from: this.runStart?.q ?? qv(ms[0].start_quarters),
      to: next ? qv(next.start_quarters) : this.endQ,
    });
  }

  /** その小節だけを範囲にして練習を始められるか（お手本の音があるか）。 */
  canPractice(measureIndex: number): boolean {
    return (
      this.score !== null &&
      typeof rangeVisits(this.score, {
        from: measureIndex,
        to: measureIndex,
      }) !== "string"
    );
  }

  /** その小節だけを範囲にして、準備の画面へ移る（一覧から。REQ-050）。 */
  practiceMeasure(measureIndex: number) {
    this.setRange(measureIndex, measureIndex);
    this.toPrep();
  }

  /**
   * 準備の画面を開いている間：機器の状態を取り直し、MIDI 機器があれば試し弾きの入力を開く（C5、Q-58）。
   * 戻り値の関数で止める（画面を離れるとき）。
   */
  watchDevices(): () => void {
    let alive = true;
    const poll = async () => {
      let s: DeviceStatusView;
      try {
        s = await deviceStatus();
      } catch {
        return; // 調べられなければ前の値のまま（始めるときの確かめが働く）
      }
      if (!alive) return;
      this.devices = s;
      // 機器が外れたら閉じる。別の機器に替わったら開き直す（古い入力は Rust の TrialSlot::start が閉じて置き換える）
      if (s.midi === null) this.closeTrial();
      else if (this.trialOpen && s.midi !== this.trialDevice) {
        this.trialOpen = false;
        this.trialNote = null;
      }
      if (s.midi !== null && !this.trialOpen) {
        this.trialOpen = true;
        this.trialDevice = s.midi;
        try {
          await startTrial((n) => {
            if (this.trialOpen) this.trialNote = n.note;
          });
          if (!alive) this.closeTrial();
        } catch {
          // 練習の回を閉じている間などは開けない。次のポーリングで開き直す
          this.trialOpen = false;
          this.trialDevice = null;
        }
      }
    };
    void poll();
    const h = setInterval(poll, DEVICE_POLL_MS);
    return () => {
      alive = false;
      clearInterval(h);
      this.closeTrial();
    };
  }

  /** 試し弾きを終える（構える間に入るとき、準備の画面を離れるとき）。 */
  private closeTrial() {
    this.trialNote = null;
    this.trialDevice = null;
    if (!this.trialOpen) return;
    this.trialOpen = false;
    stopTrial().catch(() => {});
  }

  /** 楽譜を開く（Ctrl+O。C3）：ファイルの選択の窓で選んだ楽譜を読む。取りやめたら何もしない。 */
  async openScore(): Promise<void> {
    if (!this.canOpen) return;
    const picked = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: "MusicXML", extensions: SCORE_EXTENSIONS }],
    });
    if (typeof picked === "string") await this.load(picked);
  }

  /** 楽譜を開けるか（練習の回の間は開かない）。 */
  get canOpen(): boolean {
    return !this.busy && this.screen !== "practice";
  }

  /** ドロップされたファイル（C3）。楽譜のファイルがあれば、最初の 1 つを読む。 */
  async drop(paths: string[]): Promise<void> {
    const p = droppedScore(paths);
    if (p !== null && this.canOpen) await this.load(p);
  }

  /** 最近の曲を読み直す（読めなければ空のまま。起動を止めない）。 */
  async refreshLibrary(): Promise<void> {
    try {
      this.library = await recentScores();
    } catch {
      this.library = [];
    }
  }

  /** 起動したとき：前回の曲が今もあれば開き、なければ曲の選択の画面のまま（C4）。開けなければ、開けない理由を示す。 */
  async launch(): Promise<void> {
    await this.refreshLibrary();
    const p = launchPath(this.library);
    if (p !== null) await this.load(p);
  }

  /** 前カウントの拍の数（1 小節）。 */
  get countInBeats(): number {
    // クリックの数は拍子の分子（6/8 は 6 回。engine の Meter::clicks と同じ）
    const n = Number.parseInt(
      this.summary?.timeSignature.split("/")[0] ?? "",
      10,
    );
    if (Number.isFinite(n) && n > 0) return n;
    return Math.max(1, Math.round(this.fullMeasureQ / this.beatQ));
  }

  /** 1 小節の長さ（四分音符の数）。拍子が読めればその長さ（分子 × 4 ÷ 分母）、読めなければ小節の間隔から。 */
  get measureQ(): number {
    const [n, d] = (this.summary?.timeSignature ?? "")
      .split("/")
      .map((x) => Number.parseInt(x, 10));
    if (n > 0 && d > 0) return (n * 4) / d;
    return this.fullMeasureQ;
  }

  async load(path: string): Promise<boolean> {
    const p = path.trim();
    this.loadError = null;
    this.outcome = null;
    this.notice = null;
    try {
      const score = await loadScore(p);
      this.score = score;
      this.range = null;
      this.scorePath = p;
      this.title = titleOf(p);
      this.summary = await this.sheet.load(score);
      // 曲の名前は楽譜に書かれた名前、なければファイルの名前
      if (this.summary.title) this.title = this.summary.title;
      this.beat = score.beat;
      // 楽譜に書かれたテンポ、なければ ♩＝60 を、拍の音符の数に直す（Q-29、B06）
      this.bpm = initialBpm(score.marked_tempo, score.beat);
      this.markedBpm = score.marked_tempo
        ? initialBpm(score.marked_tempo, score.beat)
        : null;
      this.screen = "prep";
      this.remember(p, score);
      return true;
    } catch (e) {
      this.loadError = {
        file: p.split(/[\\/]/).pop() ?? p,
        error:
          typeof e === "object" && e !== null && "reason" in e
            ? (e as LoadErrorView)
            : { reason: String(e), advice: "", symbols: [] },
      };
      // 開けなかった理由は曲の選択の画面が示す（準備・結果・振り返りの画面から開いたときも、そこへ移る）
      this.screen = "open";
      return false;
    }
  }

  /** 読み込みに成功した楽譜を最近の曲に記録する。記録できなくても練習は続ける。 */
  private remember(path: string, score: ScoreView) {
    rememberScore({
      path,
      title: this.title,
      time_signature: this.summary?.timeSignature ?? "",
      measures: score.measure_count,
      tempo:
        this.markedBpm === null
          ? null
          : `${beatSymbol(score.beat)} = ${this.markedBpm}`,
      opened_at: 0,
    })
      .then(() => this.refreshLibrary())
      .catch((e) => console.warn("最近の曲を記録できませんでした", e));
  }

  setTempo(bpm: number) {
    this.bpm = Math.min(400, Math.max(10, Math.round(bpm)));
  }

  private tick = () => {
    if (!this.clock) return;
    const now: UiTime = {
      ns: (performance.now() - this.clock.startedAt) * 1e6,
    };
    // 止まった位置から始めた回は、前カウントの間もカーソルを始めた位置より前へ戻さない
    const at = Math.max(
      quartersAt(now, this.clock.origin, this.clock.tempo),
      this.runStart?.q ?? Number.NEGATIVE_INFINITY,
    );
    this.sheet.showCursorAt(at);
    if (this.phase === "play" && this.score) {
      const r = readoutAt(this.score.measures, at, this.beatQ, this.endQ);
      const l = this.live;
      if (
        r &&
        (!l ||
          l.measureIndex !== r.measureIndex ||
          l.pass !== r.pass ||
          l.beat !== r.beat)
      )
        this.live = r;
    }
    this.frame = requestAnimationFrame(this.tick);
  };

  private onEvent = (ev: LiveEvent) => {
    switch (ev.type) {
      case "started":
        this.clock = {
          startedAt: performance.now(),
          origin: ev.origin,
          tempo: ev.tempo,
        };
        this.origin = ev.origin;
        this.runTempo = ev.tempo;
        this.frame = requestAnimationFrame(this.tick);
        break;
      case "click":
        // クリックを受けるたびに、カーソルの時刻の基準をクリックの予定時刻に合わせ直す（AC-17。B0 の5章）
        if (this.clock)
          this.clock.startedAt = anchorOf(performance.now(), ev.at);
        if (ev.count_in) {
          this.phase = "countin";
          this.countIn = { ...this.countIn, beat: ev.index + 1 };
        } else this.phase = "play";
        break;
      case "note_received":
        this.received = {
          note: ev.note,
          count: (this.received?.count ?? 0) + 1,
        };
        break;
      case "marks":
        for (const m of ev.marks) {
          const k = markKind(m);
          this.sheet.mark(m.ref_index, markStyle(k));
          this.recent = [...this.recent, k].slice(-8);
        }
        break;
      case "ended":
      case "invalid":
        this.finish(ev);
        break;
    }
  };

  private finish(ev: LiveEvent) {
    cancelAnimationFrame(this.frame);
    this.clock = null;
    this.running = false;
    this.busy = false;
    const outcome = outcomeOf(ev);
    this.outcome = outcome;
    if (!outcome || !this.score) return;
    this.result = ev.type === "ended" ? ev.result : null;
    this.items = this.result
      ? reviewItems(this.score, this.result, this.origin, this.runTempo)
      : [];
    this.selected = 0;
    this.screen = "result";
    this.drawFinal();
  }

  /** 演奏後の判定の印を描く（演奏中の仮の印は消す。Q-34 の B、W03）。無効の回（Q-52 の C）は印を残さない。 */
  private drawFinal() {
    this.sheet.clearMarks();
    const o = this.outcome;
    if (!o || o.kind === "invalid") return;
    for (const m of o.mistakes) this.sheet.mark(m.refIndex, markStyle(m.kind));
    if (o.kind === "stopped" && o.stoppedAt !== null) {
      this.sheet.mark(o.stoppedAt, STOP_STYLE, "", false);
      this.sheet.scrollTo(o.stoppedAt);
    }
  }

  /** 練習を始める（構える間を数えてから、前カウントへ。C6）。数えている間の重ね押しは何もしない。 */
  start(feedPath: string | null = null, fromVisit: number | null = null) {
    if (!this.score || this.busy) return;
    // 範囲を選んでいれば、止まった位置から始める回も範囲の終わりまで（Q-61 の (3)）
    const range = this.visits;
    if (typeof range === "string") return;
    const visit = fromVisit ?? range?.from ?? null;
    const m = visit === null ? undefined : this.score.measures[visit];
    this.runStart = m
      ? {
          visit: visit as number,
          toVisit: range?.to ?? null,
          fromStop: fromVisit !== null,
          measureIndex: m.measure_index,
          pass: m.pass,
          q: m.start_quarters.num / m.start_quarters.den,
        }
      : null;
    // 機器が足りなければ始めない（流し込みは機器を使わない）
    if (
      feedPath === null &&
      this.screen === "prep" &&
      startBlocked(this.devices)
    )
      return;
    this.closeTrial();
    this.feedPath = feedPath;
    this.notice = null;
    this.outcome = null;
    this.result = null;
    this.items = [];
    this.received = null;
    this.recent = [];
    this.live = null;
    this.sheet.clearMarks();
    this.sheet.showCursorAt(this.runStart?.q ?? Number.NEGATIVE_INFINITY);
    this.countIn = {
      beat: 0,
      beats: this.countInBeats,
    };
    this.busy = true;
    this.phase = "ready";
    this.readyLeft = READY_SECONDS;
    this.screen = "practice";
    this.ready.start();
  }

  /** 構える間が終わったら、回を始める。 */
  private async go() {
    this.running = true;
    this.phase = "countin";
    const tempo = quarterTempo(this.bpm, this.beat);
    try {
      const from = this.runStart?.visit ?? null;
      const to = this.runStart?.toVisit ?? null;
      if (this.feedPath !== null)
        await feedMidiFile(this.feedPath.trim(), tempo, this.onEvent, from, to);
      else await startPractice(tempo, this.onEvent, from, to);
    } catch (e) {
      this.running = false;
      this.busy = false;
      this.screen = "prep";
      this.notice = { kind: "cannot", message: String(e) };
    }
  }

  /** 止まった画面の「ここから始める」で渡す小節の番号（REQ-116）。押せなければ null。 */
  get startHereVisit(): number | null {
    const o = this.outcome;
    if (o?.kind !== "stopped" || !this.score || this.busy) return null;
    return stopVisit(this.score, o.stoppedAt);
  }

  /** 止まった位置から始める（新しい 1 回として採点し記録する。Q-54）。流し込みの回からは同じ MIDI ファイルを流す（開発用）。 */
  startHere() {
    const v = this.startHereVisit;
    if (v !== null) this.start(this.feedPath, v);
  }

  /** 止める（構える間なら始めない。演奏中なら回を閉じて記録しない。仕様書 10-1）。 */
  async stop() {
    const wasRunning = this.running;
    this.ready.cancel();
    if (wasRunning) {
      try {
        await stopPractice();
      } catch (e) {
        this.notice = { kind: "cannot", message: String(e) };
      }
    }
    cancelAnimationFrame(this.frame);
    this.clock = null;
    this.running = false;
    this.busy = false;
    this.sheet.clearMarks();
    this.sheet.showCursorAt(Number.NEGATIVE_INFINITY);
    this.screen = "prep";
    if (wasRunning && this.notice === null) this.notice = { kind: "stopped" };
  }

  /** 準備の画面へ戻る。 */
  toPrep() {
    this.outcome = null;
    this.notice = null;
    this.sheet.clearMarks();
    this.screen = "prep";
  }

  /** 曲の選択へ戻る。 */
  toOpen() {
    void this.refreshLibrary();
    this.outcome = null;
    this.notice = null;
    this.sheet.clearMarks();
    this.screen = "open";
  }

  /** 結果の画面から振り返りへ（C8）。 */
  toReview(index = this.selected) {
    if (this.items.length === 0) return;
    this.screen = "review";
    this.select(index);
  }

  /** 振り返りから結果の画面へ戻る。 */
  backToResult() {
    this.screen = "result";
    this.drawFinal();
  }

  /** 振り返りで誤りを選ぶ。その回の印を描き、選んだ音を囲む。 */
  select(index: number) {
    const n = this.items.length;
    if (n === 0) return;
    this.selected = Math.min(n - 1, Math.max(0, index));
    const it = this.items[this.selected];
    this.showPass(it.pass);
    if (it.refIndex !== null) this.sheet.scrollTo(it.refIndex);
  }

  /** 振り返りで、その回の誤りの印だけを描く。選んだ誤りがその回にあれば囲む。 */
  showPass(pass: number) {
    this.shownPass = pass;
    this.sheet.clearMarks();
    const o = this.outcome;
    if (!o || o.kind === "invalid" || !this.score) return;
    const score = this.score;
    const passOf = (ref: number) => score.notes[ref]?.written[0]?.pass;
    for (const m of o.mistakes)
      if (passOf(m.refIndex) === pass)
        this.sheet.mark(m.refIndex, markStyle(m.kind));
    if (o.kind === "stopped" && o.stoppedAt !== null)
      if (passOf(o.stoppedAt) === pass)
        this.sheet.mark(o.stoppedAt, STOP_STYLE, "", false);
    const it = this.items[this.selected];
    if (it?.pass === pass && it.refIndex !== null)
      this.sheet.mark(it.refIndex, selectStyle(CAT[it.kind]), "", false);
  }
}

export const session = new Session();

/** 楽譜の要素を、この要素の中へ移す（Svelte の action）。画面を移っても OSMD の描画と印を保つ。 */
export function attachSheet(node: HTMLElement) {
  node.appendChild(session.host);
}
