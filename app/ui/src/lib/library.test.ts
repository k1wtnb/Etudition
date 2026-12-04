import { describe, expect, it } from "vitest";
import type { RecentView } from "./bindings/RecentView";
import { droppedScore, isScoreFile, launchPath, recentMeta } from "./library";

const v = (
  path: string,
  exists: boolean,
  tempo: string | null = null,
): RecentView => ({
  entry: {
    path,
    title: path,
    time_signature: "4/4",
    measures: 16,
    tempo,
    opened_at: 0,
  },
  exists,
});

describe("楽譜を開く（C3）", () => {
  it("MusicXML の拡張子だけを楽譜とみなす（大文字も）", () => {
    expect(isScoreFile("C:曲a.musicxml")).toBe(true);
    expect(isScoreFile("/x/b.MXL")).toBe(true);
    expect(isScoreFile("c.xml")).toBe(true);
    expect(isScoreFile("d.mid")).toBe(false);
    expect(isScoreFile("フォルダ.mxl中身")).toBe(false);
    expect(isScoreFile("noext")).toBe(false);
  });

  it("ドロップは最初の楽譜のファイルを開き、楽譜がなければ何もしない", () => {
    expect(droppedScore(["a.mid", "b.mxl", "c.musicxml"])).toBe("b.mxl");
    expect(droppedScore(["a.mid", "b.txt"])).toBeNull();
    expect(droppedScore([])).toBeNull();
  });
});

describe("最近の曲（C4）", () => {
  it("起動したら前回の曲を開く。見つからなければ曲の選択のまま", () => {
    expect(launchPath([v("a.mxl", true), v("b.mxl", true)])).toBe("a.mxl");
    expect(launchPath([v("a.mxl", false), v("b.mxl", true)])).toBeNull();
    expect(launchPath([])).toBeNull();
  });

  it("補足は拍子、小節の数、テンポ（なければ「テンポ指定なし」）", () => {
    expect(recentMeta(v("a", true, "♩ = 100"))).toEqual([
      "4/4",
      "16 小節",
      "♩ = 100",
    ]);
    expect(recentMeta(v("a", true))).toEqual([
      "4/4",
      "16 小節",
      "テンポ指定なし",
    ]);
  });
});
