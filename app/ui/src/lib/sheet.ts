// 練習の画面の楽譜：OSMD で横1段に描き、お手本の音と OSMD の音符を突き合わせ（S1 の2段の対応）、
// カーソルと印を自分の SVG の層に直接描く（Svelte の状態を通さない。仕様書8章、ADR-0001）。
import { type Note, OpenSheetMusicDisplay } from "opensheetmusicdisplay";
import type { ScoreView } from "./bindings/ScoreView";
import { type CursorStep, checkSounding, matchWritten } from "./match";
import {
  drawMark,
  extractNotes,
  moveCursor,
  noteBoxes,
  noteheadOf,
  resetMarkLayer,
  walkCursor,
} from "./osmd";
import {
  type Box,
  type CursorEntry,
  cursorStepAt,
  type MarkStyle,
} from "./present";

/** 突き合わせの数（画面に出して、対応が取れたかを見る）。 */
export type SheetSummary = {
  /** 楽譜に書かれた曲の名前（なければ空）。 */
  title: string;
  /** 最初の小節の拍子（例：`4/4`。読めなければ空）。 */
  timeSignature: string;
  written: number;
  writtenMatched: number;
  refs: number;
  refsResolved: number;
  unresolved: { index: number; reason: string }[];
};

/** 狭い窓の条件。theme.css の狭い窓の @media と同じにする。 */
const NARROW_WINDOW = "(max-width: 899px), (max-height: 639px)";

export class Sheet {
  private osmd: OpenSheetMusicDisplay;
  private notes: Note[] = [];
  private byCoreId = new Map<string, number>();
  private score: ScoreView | undefined;
  private entries: CursorEntry[] = [];
  private layer: SVGGElement | null = null;
  private at = -1;
  /** OSMD の音符ごとの、いま描いてある印（繰り返しで同じ符頭を通ったら置き換える）。 */
  private drawn = new Map<number, SVGElement[]>();
  /** 楽譜の音符の箱（印の文字を重ねないため。描き直したときに集め直す）。 */
  private boxes: Box[] = [];

  /** 描いた印（OS の配色が変わって描き直したとき、同じ印を描き直すため）。 */
  private marks: {
    refIndex: number;
    style: MarkStyle;
    extra: string;
    replace: boolean;
  }[] = [];
  private loaded = false;
  /** 狭い窓か（theme.css の狭い窓の @media と同じ条件。VGA まで）。 */
  private narrow = window.matchMedia(NARROW_WINDOW);

  constructor(private container: HTMLElement) {
    this.osmd = new OpenSheetMusicDisplay(container, {
      backend: "svg",
      autoResize: false,
      drawTitle: false,
      drawPartNames: false,
      // 練習の画面には要らない文字を描かない（紙を低くする。テンポは画面が示す）
      drawFingerings: false,
      drawMetronomeMarks: false,
      drawComposer: false,
      drawSubtitle: false,
      drawLyricist: false,
      renderSingleHorizontalStaffline: true,
      // 小節番号は、ボードのとおり毎小節に描く（形は theme.css の .osmd-measure-number）
      measureNumberInterval: 1,
    });
    // 窓が狭い窓の条件をまたいだら、楽譜の大きさを変えて描き直す（大きさは applyTheme で決める）
    this.narrow.addEventListener("change", () => this.redraw());
    // OS のライト・ダークが変わったら、楽譜を今の配色で描き直す（仕様書 8-1、UI-01）
    window
      .matchMedia("(prefers-color-scheme: dark)")
      .addEventListener("change", () => this.redraw());
  }

  /** 楽譜の線と音符とカーソルの色を今の配色のトークン（theme.css）に合わせ、倍率を窓の大きさで決める。描く前に呼ぶ。 */
  private applyTheme(): void {
    const css = getComputedStyle(document.documentElement);
    const v = (name: string) => css.getPropertyValue(name).trim();
    const ink = v("--ink");
    // ボードのカーソル：今の音を薄い帯で覆い、左端に線を引く（線と角の丸みは theme.css）
    const cursor = { type: 0, color: v("--pac"), alpha: 0.14, follow: true };
    this.osmd.setOptions({ defaultColorMusic: ink, cursorsOptions: [cursor] });
    // 楽譜の倍率。基準の大きさでは 1（これまで画面に出ていた大きさ。以前は 0.7 を指定していたが、OSMD の load() が
    // 倍率を 1 に戻すので効いていなかった。Astra の監査で分かった）。狭い窓では小さく描く。描く前に毎回決める
    this.osmd.zoom = this.narrow.matches ? 0.8 : 1;
    const rules = this.osmd.EngravingRules;
    rules.StaffLineColor = v("--staff");
    rules.LedgerLineColorDefault = ink;
    // 紙の上下の空きを詰める（狭い窓でも大譜表が紙に収まる。上は印の文字の分を残す）
    rules.PageTopMargin = 2;
    rules.PageBottomMargin = 1;
    // カーソルは楽譜を描いた後にできる。できていれば、色を今の配色に直す
    if (this.osmd.cursor) this.osmd.cursor.CursorOptions = cursor;
  }

  /** 描き直す（配色が変わったとき）。カーソルの位置と印を保つ。 */
  redraw(): void {
    if (!this.loaded) return;
    this.applyTheme();
    this.osmd.render();
    this.boxes = noteBoxes(this.container);
    const marks = this.marks;
    this.clearMarks();
    for (const m of marks) this.mark(m.refIndex, m.style, m.extra, m.replace);
    const at = this.at;
    this.at = -1;
    if (at >= 0) this.at = moveCursor(this.osmd, -1, at);
  }

  /** 楽譜を描き、突き合わせる。 */
  async load(score: ScoreView): Promise<SheetSummary> {
    this.score = score;
    this.loaded = false;
    // 楽譜に名前がないとき、OSMD は仮の名前（"Untitled Score"）を付ける。空にして、画面はファイルの名前を使う
    await this.osmd.load(score.xml, "");
    this.loaded = true;
    this.applyTheme();
    this.osmd.render();
    const { notes, info } = extractNotes(this.osmd);
    this.notes = notes;
    const match = matchWritten(score.written, info);
    this.byCoreId = match.byCoreId;
    const walk = walkCursor(this.osmd);
    const indexOf = new Map(notes.map((n, i) => [n, i]));
    const steps: CursorStep[] = walk.steps.map((s) => ({
      measureIndex: s.measureIndex,
      visit: s.visit,
      notes: new Set(
        [...s.notes].flatMap((n) => {
          const i = indexOf.get(n);
          return i === undefined ? [] : [i];
        }),
      ),
    }));
    const measureOf = new Map(
      score.written.map((w) => [w.id, w.measure_index]),
    );
    const check = checkSounding(
      score.notes,
      match.byCoreId,
      measureOf,
      steps,
      (o) => noteheadOf(this.osmd, notes[o]) !== undefined,
    );
    this.entries = score.notes
      .map((r, i) => ({
        start: r.start_quarters.num / r.start_quarters.den,
        step: check.stepOf[i] ?? -1,
      }))
      .sort((a, b) => a.start - b.start);
    this.boxes = noteBoxes(this.container);
    this.clearMarks();
    this.at = -1;
    this.showCursorAt(Number.NEGATIVE_INFINITY);
    return {
      title: this.osmd.Sheet.TitleString?.trim() ?? "",
      timeSignature: this.timeSignature(),
      written: score.written.length,
      writtenMatched: match.byCoreId.size,
      refs: score.notes.length,
      refsResolved: check.resolved,
      unresolved: check.unresolved,
    };
  }

  private timeSignature(): string {
    const ts = this.osmd.Sheet.SourceMeasures[0]?.ActiveTimeSignature;
    return ts ? `${ts.Numerator}/${ts.Denominator}` : "";
  }

  /** 楽譜の位置 q（四分音符の数）にカーソルを置く。 */
  showCursorAt(q: number): void {
    const step = cursorStepAt(this.entries, q);
    if (step < 0) return;
    // 楽譜の要素は画面を移ると別の枠に入るので、動かないときも見えているかを確かめる
    if (step !== this.at) this.at = moveCursor(this.osmd, this.at, step);
    this.keepCursorInView();
  }

  /** カーソルが楽譜の見えている所（紙の枠）から外れたら、上下・左右に送って枠の中ほどに出す。 */
  private keepCursorInView(): void {
    const el = this.osmd.cursor?.cursorElement;
    if (!el) return;
    const frame = this.container.closest(".paper") ?? this.container;
    const r = el.getBoundingClientRect();
    const box = frame.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) return;
    const inside =
      r.left >= box.left + box.width * 0.05 &&
      r.right <= box.right - box.width * 0.1 &&
      r.top >= box.top &&
      r.bottom <= box.bottom;
    if (!inside) el.scrollIntoView({ block: "center", inline: "center" });
  }

  /** お手本の ref_index の音が見えるよう、楽譜を横に送る。 */
  scrollTo(refIndex: number): void {
    const w = this.score?.notes[refIndex]?.written[0];
    const o = w === undefined ? undefined : this.byCoreId.get(w.id);
    if (o === undefined) return;
    noteheadOf(this.osmd, this.notes[o])?.scrollIntoView({
      inline: "center",
      block: "nearest",
    });
  }

  /** 印を消す。 */
  clearMarks(): void {
    this.layer = resetMarkLayer(this.container);
    this.drawn.clear();
    this.marks = [];
  }

  /**
   * お手本の ref_index の音に印を描く。`replace` なら同じ符頭の前の印は消す（繰り返しの2回目で重ねない）。
   * `replace` でなければ前の印を残す（止まった位置の印を、間違えた音の印に重ねて描く）。文字はほかの文字や音符と重ならない所に置く。
   * 描けなければ false。
   */
  mark(
    refIndex: number,
    style: MarkStyle,
    extra = "",
    replace = true,
  ): boolean {
    const ref = this.score?.notes[refIndex];
    const w = ref?.written[0];
    const o = w === undefined ? undefined : this.byCoreId.get(w.id);
    if (!this.layer || w === undefined || o === undefined) return false;
    this.marks.push({ refIndex, style, extra, replace });
    const pass = w.pass > 1 ? `(${w.pass}回目)` : "";
    if (!replace) {
      const label = `${style.label}${pass}${extra}`;
      return (
        drawMark(
          this.osmd,
          this.layer,
          this.notes[o],
          style,
          label,
          this.boxes,
        ) !== undefined
      );
    }
    for (const e of this.drawn.get(o) ?? []) e.remove();
    const drawn = drawMark(
      this.osmd,
      this.layer,
      this.notes[o],
      style,
      `${style.label}${pass}${extra}`,
      this.boxes,
    );
    if (drawn) this.drawn.set(o, drawn);
    else this.drawn.delete(o);
    return drawn !== undefined;
  }
}
