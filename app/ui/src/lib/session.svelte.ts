// 練習の流れ（画面の切り替え、楽譜、回の通知）を持つ。画面の部品はこれを読んで描き、操作を呼ぶ。
// 回の通知（Channel）は画面を移っても届くので、受け手は画面の部品ではなくここに置く。
// カーソルと印は Sheet が SVG を直接書き換える（Svelte の状態を通さない）。時刻は表示だけに使う（CLAUDE.md の7章）。
import {
  feedMidiFile,
  type LiveEvent,
  loadScore,
  type ScoreView,
  startPractice,
  stopPractice,
  type TempoView,
  type UiTime,
} from "./commands";
import { type Outcome, outcomeOf } from "./outcome";
import {
  anchorOf,
  initialBpm,
  markKind,
  markStyle,
  quartersAt,
  quarterTempo,
  STOP_STYLE,
} from "./present";
import { Sheet, type SheetSummary } from "./sheet";

/** 画面。 */
export type Screen = "open" | "prep" | "practice" | "result";

/** パスからファイルの名前（拡張子を除く）を取り出す。曲の名前に使う。 */
export function titleOf(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? path;
  return name.replace(/\.(musicxml|mxl|xml)$/i, "");
}

class Session {
  screen: Screen = $state("open");
  scorePath = $state("");
  title = $state("");
  score: ScoreView | null = $state(null);
  summary: SheetSummary | null = $state(null);
  /** 音楽の拍（四分音符の数）。テンポはこの音符で示して入れる（Q-29）。 */
  beat = $state({ num: 1, den: 1 });
  /** 練習のテンポ（拍の音符の数／分）。 */
  bpm = $state(60);
  running = $state(false);
  message = $state("");
  received: { note: number; count: number } | null = $state(null);
  outcome: Outcome | null = $state(null);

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

  constructor() {
    this.host = document.createElement("div");
    this.host.className = "sheet-host";
    this.sheet = new Sheet(this.host);
  }

  async load(path: string): Promise<boolean> {
    this.message = "";
    this.outcome = null;
    try {
      const score = await loadScore(path.trim());
      this.score = score;
      this.scorePath = path.trim();
      this.title = titleOf(this.scorePath);
      this.summary = await this.sheet.load(score);
      this.beat = score.beat;
      // 楽譜に書かれたテンポ、なければ ♩＝60 を、拍の音符の数に直す（Q-29、B06）
      this.bpm = initialBpm(score.marked_tempo, score.beat);
      this.screen = "prep";
      return true;
    } catch (e) {
      this.message = String(e);
      return false;
    }
  }

  private tick = () => {
    if (!this.clock) return;
    const now: UiTime = {
      ns: (performance.now() - this.clock.startedAt) * 1e6,
    };
    this.sheet.showCursorAt(
      quartersAt(now, this.clock.origin, this.clock.tempo),
    );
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
        this.frame = requestAnimationFrame(this.tick);
        break;
      case "click":
        // クリックを受けるたびに、カーソルの時刻の基準をクリックの予定時刻に合わせ直す（AC-17。B0 の5章）
        if (this.clock)
          this.clock.startedAt = anchorOf(performance.now(), ev.at);
        break;
      case "note_received":
        this.received = {
          note: ev.note,
          count: (this.received?.count ?? 0) + 1,
        };
        break;
      case "marks":
        for (const m of ev.marks)
          this.sheet.mark(m.ref_index, markStyle(markKind(m)));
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
    const outcome = outcomeOf(ev);
    this.outcome = outcome;
    if (!outcome) return;
    this.screen = "result";
    // 演奏中の仮の印は消す。止まった回（W03）と正常に終わった回（Q-34 の B）は、演奏後の判定で間違えた音を描き直す。
    // 無効の回（Q-52 の C）は採点しないので、印を残さない。
    this.sheet.clearMarks();
    if (outcome.kind === "invalid") return;
    for (const m of outcome.mistakes)
      this.sheet.mark(m.refIndex, markStyle(m.kind), m.detail);
    if (outcome.kind === "stopped" && outcome.stoppedAt !== null) {
      this.sheet.mark(outcome.stoppedAt, STOP_STYLE, "ここで止まった", false);
    }
  }

  private begin(): boolean {
    if (!this.score) {
      this.message = "先に楽譜を読んでください";
      return false;
    }
    this.message = "";
    this.outcome = null;
    this.received = null;
    this.sheet.clearMarks();
    this.running = true;
    this.screen = "practice";
    return true;
  }

  async start() {
    if (!this.begin()) return;
    try {
      await startPractice(quarterTempo(this.bpm, this.beat), this.onEvent);
    } catch (e) {
      this.running = false;
      this.screen = "prep";
      this.message = `始められない：${e}`;
    }
  }

  async feed(midiPath: string) {
    if (!this.begin()) return;
    try {
      await feedMidiFile(
        midiPath.trim(),
        quarterTempo(this.bpm, this.beat),
        this.onEvent,
      );
    } catch (e) {
      this.running = false;
      this.screen = "prep";
      this.message = `始められない：${e}`;
    }
  }

  async stop() {
    try {
      await stopPractice();
    } catch (e) {
      this.message = String(e);
    }
    cancelAnimationFrame(this.frame);
    this.clock = null;
    this.running = false;
    this.sheet.clearMarks();
    this.screen = "prep";
  }

  /** 準備の画面へ戻る（結果の画面の「もう一度」の手前）。 */
  toPrep() {
    this.outcome = null;
    this.sheet.clearMarks();
    this.screen = "prep";
  }

  /** 曲の選択へ戻る。 */
  toOpen() {
    this.outcome = null;
    this.sheet.clearMarks();
    this.screen = "open";
  }
}

export const session = new Session();

/** 楽譜の要素を、この要素の中へ移す（Svelte の action）。画面を移っても OSMD の描画と印を保つ。 */
export function attachSheet(node: HTMLElement) {
  node.appendChild(session.host);
}
