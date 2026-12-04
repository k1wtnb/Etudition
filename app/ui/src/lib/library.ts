// 楽譜を開く（C3）と最近の曲（C4）の、画面に依らない決まり。
import type { RecentView } from "./bindings/RecentView";

/** 開ける楽譜の拡張子（ファイルの選択の窓の絞り込みとドロップで使う）。 */
export const SCORE_EXTENSIONS = ["musicxml", "mxl", "xml"];

/** 楽譜のファイルに見えるか（ドロップで受けるか）。 */
export function isScoreFile(path: string): boolean {
  const m = /\.([^./]+)$/.exec(path);
  return m !== null && SCORE_EXTENSIONS.includes(m[1].toLowerCase());
}

/** ドロップされたパスのうち、開くもの（最初の楽譜のファイル）。なければ null。 */
export function droppedScore(paths: string[]): string | null {
  return paths.find(isScoreFile) ?? null;
}

/** 起動したときに開く曲：前回の曲（一覧の先頭）が今もあれば、そのパス。なければ null（曲の選択の画面のまま）。 */
export function launchPath(list: RecentView[]): string | null {
  const last = list[0];
  return last?.exists ? last.entry.path : null;
}

/** 曲の行に示す補足（拍子、小節の数、テンポ）。 */
export function recentMeta(v: RecentView): string[] {
  const e = v.entry;
  const out: string[] = [];
  if (e.time_signature) out.push(e.time_signature);
  out.push(`${e.measures} 小節`);
  out.push(e.tempo ?? "テンポ指定なし");
  return out;
}
