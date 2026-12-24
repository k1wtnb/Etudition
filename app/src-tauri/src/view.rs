//! 画面に渡す型（境界の約束 B0 の5章）。時刻はすべて `UiTime`（P0-02）。ts-rs で TypeScript の型を作る。
//!
//! 型は `cargo test -p etudition-app` のときに `app/ui/src/lib/bindings/` へ書き出される（ts-rs）。

use etudition_core::expand::{ExpandedMeasure, SoundingNote};
use etudition_core::perf::PlayedNote;
use etudition_core::quarters::Quarters;
use etudition_core::score::{Issue, Measure, WrittenNote};
use etudition_core::scoring::{
    DurationResult, EndKind, ItemScore, NoteMark, PitchResult, RunResult, TimingResult,
};
use etudition_core::timing::Tempo;
use etudition_engine::record::RecordStatus;
use etudition_engine::session::{EngineEvent, InvalidReason};
use serde::Serialize;
use ts_rs::TS;

use crate::ui_time::UiTime;

/// 練習のテンポ（四分音符／分 ＝ `num / den`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct TempoView {
    /// 分子。
    pub num: u32,
    /// 分母。
    pub den: u32,
}

/// お手本の1音が含む、書かれた音符と何回目か。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct WrittenView {
    /// 書かれた音符の ID（`P1/m0/v1/n0`）。
    pub id: String,
    /// 何回目か（1 始まり）。
    pub pass: u32,
}

/// 四分音符の数（`num / den`。画面では表示とカーソルにだけ使う）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct QuartersView {
    /// 分子（弱起は負）。
    pub num: i32,
    /// 分母。
    pub den: u32,
}

fn quarters(q: Quarters) -> Result<QuartersView, String> {
    Ok(QuartersView {
        num: i32::try_from(q.num()).map_err(|_| format!("画面に渡せない位置: {q:?}"))?,
        den: u32::try_from(q.den()).map_err(|_| format!("画面に渡せない位置: {q:?}"))?,
    })
}

/// 楽譜に書かれた1つの音符。画面は、OSMD の音符と、小節・譜表・声部・小節の中の位置・音高・装飾音かで突き合わせる（S1 の1段目）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct WrittenNoteView {
    /// 書かれた音符の ID（`P1/m0/v1/n0`）。
    pub id: String,
    /// 小節の文書の中の順番（0 始まり）。
    pub measure_index: u32,
    /// `voice` 要素の文字列。
    pub voice: String,
    /// 譜表の番号（1 始まり）。
    pub staff: u32,
    /// 音高（MIDI のノート番号）。
    pub pitch: i32,
    /// 小節の頭からの位置。
    pub offset_quarters: QuartersView,
    /// 装飾音か。
    pub is_grace: bool,
}

/// 展開した後の1つの小節（演奏中の今の小節と回、位置の帯に使う。仕様書 8 章・9 章、2026-12-04）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct MeasureVisitView {
    /// 元の小節の文書の中の順番（0 始まり。画面は 1 を足して示す）。
    pub measure_index: u32,
    /// この小節を弾くのが何回目か（1 始まり）。
    pub pass: u32,
    /// 展開した後の小節の頭の位置（1小節目の頭が 0）。
    pub start_quarters: QuartersView,
}

/// お手本の1音。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct RefNoteView {
    /// お手本の何番目か。
    pub ref_index: u32,
    /// 始まりの位置（1小節目の頭が 0。カーソルを進める時機に使う）。
    pub start_quarters: QuartersView,
    /// 音高（MIDI のノート番号）。
    pub pitch: i32,
    /// 装飾音か。
    pub is_grace: bool,
    /// 書かれた音符の列。画面は ID で OSMD の音符を探す（S1 の2段の対応）。
    pub written: Vec<WrittenView>,
}

/// 読み込んだ楽譜。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct ScoreView {
    /// 楽譜の XML の文字列（OSMD に渡す）。
    pub xml: String,
    /// 書かれた音符（文書の順）。
    pub written: Vec<WrittenNoteView>,
    /// お手本の音（並びは採点の仕様 v0 の SR-01）。
    pub notes: Vec<RefNoteView>,
    /// 音楽の拍（四分音符の数）。画面はテンポをこの音符で示し、入れる（楽譜の慣例。Q-29）。
    pub beat: QuartersView,
    /// 楽譜に書かれたテンポ（四分音符／分）。画面は練習のテンポの初期値にし、ないときは ♩＝60 にする（Q-29、B06）。
    pub marked_tempo: Option<TempoView>,
    /// 展開した後の小節の列（弾く順）。
    pub measures: Vec<MeasureVisitView>,
    /// 展開した曲の終わりの位置（最後に弾く小節の終わり）。
    pub end_quarters: QuartersView,
    /// 楽譜に書かれた小節の数（弱起の小節を含む）。
    pub measure_count: u32,
}

impl ScoreView {
    /// 書かれた音符とお手本から作る。位置が i32 と u32 に収まらない楽譜は誤りにする。
    pub fn new(
        xml: String,
        written: &[WrittenNote],
        sounding: &[SoundingNote],
        measures: &[ExpandedMeasure],
        score_measures: &[Measure],
        beat: Quarters,
        marked_tempo: Option<Tempo>,
    ) -> Result<ScoreView, String> {
        let end = measures.last().map_or(Quarters::ZERO, |m| {
            m.start + score_measures[m.measure_index].length
        });
        let measures = measures
            .iter()
            .map(|m| {
                Ok(MeasureVisitView {
                    measure_index: count(m.measure_index),
                    pass: m.pass,
                    start_quarters: quarters(m.start)?,
                })
            })
            .collect::<Result<_, String>>()?;
        let written = written
            .iter()
            .map(|w| {
                Ok(WrittenNoteView {
                    id: w.id.to_string(),
                    measure_index: count(w.id.measure_index),
                    voice: w.id.voice.clone(),
                    staff: w.staff,
                    pitch: w.pitch,
                    offset_quarters: quarters(w.offset)?,
                    is_grace: w.is_grace,
                })
            })
            .collect::<Result<_, String>>()?;
        let notes = sounding
            .iter()
            .enumerate()
            .map(|(i, s)| {
                Ok(RefNoteView {
                    ref_index: count(i),
                    start_quarters: quarters(s.start)?,
                    pitch: s.pitch,
                    is_grace: s.is_grace,
                    written: s
                        .written
                        .iter()
                        .map(|w| WrittenView {
                            id: w.id.to_string(),
                            pass: w.pass,
                        })
                        .collect(),
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(ScoreView {
            xml,
            written,
            notes,
            beat: quarters(beat)?,
            marked_tempo: marked_tempo.map(|t| TempoView {
                num: t.num(),
                den: t.den(),
            }),
            measures,
            end_quarters: quarters(end)?,
            measure_count: count(score_measures.len()),
        })
    }
}

/// 音程の判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub enum PitchView {
    Correct,
    WrongPitch,
    Missed,
}

/// タイミングの判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub enum TimingView {
    Within,
    Early,
    Late,
    NotJudged,
}

/// 音の長さの判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub enum DurationView {
    Within,
    Short,
    Long,
    NotJudged,
}

/// 回の終わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub enum EndView {
    Normal,
    Cap,
    Stopped,
}

/// 演奏中の仮の印。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct MarkView {
    pub ref_index: u32,
    pub pitch: PitchView,
    pub timing: TimingView,
}

/// 演奏の1音（打鍵の時刻）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct PlayedView {
    pub note: u8,
    pub on: UiTime,
    pub off: UiTime,
}

fn played(p: &PlayedNote) -> Result<PlayedView, String> {
    Ok(PlayedView {
        note: p.note,
        on: UiTime::new(p.on_ns)?,
        off: UiTime::new(p.off_ns)?,
    })
}

/// お手本の1音の、演奏後の判定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct NoteView {
    pub ref_index: u32,
    pub is_grace: bool,
    pub pitch: PitchView,
    /// 組になった演奏の音。
    pub played: Option<PlayedView>,
    pub timing: TimingView,
    /// 演奏のノートオンの時刻 − お手本の時刻。
    pub delta: Option<UiTime>,
    pub duration: DurationView,
}

/// 1つの項目の点数（q は 100 点 ＝ 1,000,000。表示の形は画面で作る。SR-17）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct ItemView {
    pub errors: u32,
    pub denominator: u32,
    pub q: u32,
    /// 合格の線に届いたか。合否に使わない項目（1a ではタイミング。P05）は `null`（REQ-114）。
    pub passed: Option<bool>,
}

/// 3項目の点数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct ItemsView {
    pub pitch: ItemView,
    pub timing: ItemView,
    pub duration: ItemView,
}

/// 採点の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct RunResultView {
    pub rules_version: String,
    pub end: EndView,
    pub end_at: UiTime,
    /// お手本の音ごとの判定（止まった回は、止まった位置より前の音だけ）。
    pub notes: Vec<NoteView>,
    /// 余分な音。
    pub extras: Vec<PlayedView>,
    /// 止まった回は `null`。
    pub items: Option<ItemsView>,
    /// 止まった回は `null`。
    pub passed: Option<bool>,
    /// 止まった位置の組の先頭の `ref_index`。
    pub stopped_at: Option<u32>,
}

/// 記録の状態。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub enum RecordView {
    Written,
    /// 「記録できなかった」の知らせ（REQ-102）。
    Failed {
        message: String,
    },
    NotWritten,
}

/// 画面への通知（境界の約束 B0 の5章。`EngineEvent` の時刻を `UiTime` にしたもの）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub enum LiveEvent {
    /// 回が始まった。カーソルは `origin`（楽譜の位置 0 の時刻）と `tempo` で進める。
    Started { origin: UiTime, tempo: TempoView },
    /// クリック（1a-5）。
    Click {
        index: u32,
        count_in: bool,
        at: UiTime,
    },
    /// ノートオンを受けた（1a-8 の受けた1音の表示）。
    NoteReceived { note: u8, at: UiTime },
    /// 演奏中の仮の印。
    Marks { marks: Vec<MarkView> },
    /// 回が終わった。
    Ended {
        result: RunResultView,
        record: RecordView,
    },
    /// 回を無効にした。画面は理由と、次にすることの案内を出す（Q-52 の C。人間の判断 2026-11-26）。
    Invalid {
        reason: String,
        advice: String,
        record: RecordView,
    },
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn pitch(p: PitchResult) -> PitchView {
    match p {
        PitchResult::Correct => PitchView::Correct,
        PitchResult::WrongPitch => PitchView::WrongPitch,
        PitchResult::Missed => PitchView::Missed,
    }
}

fn timing(t: TimingResult) -> TimingView {
    match t {
        TimingResult::Within => TimingView::Within,
        TimingResult::Early => TimingView::Early,
        TimingResult::Late => TimingView::Late,
        TimingResult::NotJudged => TimingView::NotJudged,
    }
}

fn duration(d: DurationResult) -> DurationView {
    match d {
        DurationResult::Within => DurationView::Within,
        DurationResult::Short => DurationView::Short,
        DurationResult::Long => DurationView::Long,
        DurationResult::NotJudged => DurationView::NotJudged,
    }
}

fn item(i: ItemScore, passed: Option<bool>) -> ItemView {
    ItemView {
        errors: i.errors,
        denominator: i.denominator,
        q: i.q,
        passed,
    }
}

fn mark(m: &NoteMark) -> MarkView {
    MarkView {
        ref_index: count(m.ref_index),
        pitch: pitch(m.pitch),
        timing: timing(m.timing),
    }
}

fn record(r: RecordStatus) -> RecordView {
    match r {
        RecordStatus::Written(_) => RecordView::Written,
        RecordStatus::Failed(message) => RecordView::Failed { message },
        RecordStatus::NotWritten => RecordView::NotWritten,
    }
}

/// 無効の回で、次にすることの案内（Q-52 の C。文言はモダン版のボード、UI-03）。
fn advice(r: InvalidReason) -> String {
    match r {
        InvalidReason::Disconnected => {
            "ケーブルと電源を確認してから、もう一度練習を始めてください。".into()
        }
        InvalidReason::Overflow { .. } => "もう一度練習を始めてください。".into(),
        InvalidReason::AudioLost => {
            "スピーカーやイヤホンの接続を確認してから、もう一度練習を始めてください。".into()
        }
    }
}

/// 無効の理由（文言はモダン版のボード、UI-03）。
fn reason(r: InvalidReason) -> String {
    match r {
        InvalidReason::Disconnected => {
            "MIDI 機器の接続が切れたため、この回は採点していません。".into()
        }
        InvalidReason::Overflow { count } => {
            format!("MIDI 入力を {count} 件取りこぼしたため、この回は採点していません。")
        }
        InvalidReason::AudioLost => {
            "音声の出力先が使えなくなったため、この回は採点していません。".into()
        }
    }
}

/// 楽譜を開けなかった理由（仕様書 5 章、REQ-105。画面はボードの 04 の形で示す）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct LoadErrorView {
    /// 理由（1文）。
    pub reason: String,
    /// 次にすること（1文）。
    pub advice: String,
    /// 対応していない記号（理由が記号のときだけ。ほかは空）。
    pub symbols: Vec<SymbolView>,
}

/// 対応していない記号の1つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct SymbolView {
    /// 記号の日本語の名前（分からなければ空）。
    pub name: String,
    /// MusicXML の要素や属性の名前。
    pub element: String,
    /// 小節の文書の中の順番（0 始まり。画面は 1 を足して示す）。小節の外なら `null`。
    pub measure_index: Option<u32>,
}

/// 要素の日本語の名前（画面に出す。知らない要素は空）。
fn symbol_name(element: &str) -> &'static str {
    match element {
        "tremolo" => "トレモロ",
        "glissando" => "グリッサンド",
        "slide" => "スライド",
        "arpeggiate" => "アルペジオ",
        "non-arpeggiate" => "アルペジオの否定",
        "harmony" => "コードネーム",
        "tie" => "タイ",
        "words" => "文字の指示",
        "ending" => "かっこ",
        "repeat" => "繰り返し",
        "note" => "音符",
        e if e.starts_with("sound@") => "再生の指定",
        _ => "",
    }
}

impl LoadErrorView {
    fn new(reason: &str, advice: &str) -> LoadErrorView {
        LoadErrorView {
            reason: reason.into(),
            advice: advice.into(),
            symbols: Vec::new(),
        }
    }

    /// ファイルが見つからない。
    pub fn not_found() -> LoadErrorView {
        LoadErrorView::new("ファイルが見つかりません。", "別の楽譜を開いてください。")
    }

    /// ファイルが読めない（壊れている、MusicXML でない）。
    pub fn broken() -> LoadErrorView {
        LoadErrorView::new(
            "ファイルが壊れています。",
            "楽譜作成ソフトから書き出し直してください。",
        )
    }

    /// 採点に使えない楽譜の理由の一覧から作る（文言はモダン版のボードの 04）。
    pub fn from_issues(issues: &[Issue], no_notes: bool) -> LoadErrorView {
        if issues.iter().any(|i| i.element == "part") {
            return LoadErrorView::new(
                "パートが 2 つ以上あります。",
                "練習するパートだけを書き出してから、開いてください。",
            );
        }
        if issues
            .iter()
            .any(|i| i.element == "repeat" && i.detail.contains("繰り返しの展開"))
        {
            return LoadErrorView::new(
                "繰り返しが終わらない形になっています。",
                "繰り返しの記号を直してから、書き出し直してください。",
            );
        }
        let symbols: Vec<SymbolView> = issues
            .iter()
            .filter(|i| !(i.element == "note" && i.measure_index.is_none()))
            .map(|i| SymbolView {
                name: symbol_name(&i.element).into(),
                element: i.element.clone(),
                measure_index: i.measure_index.and_then(|m| u32::try_from(m).ok()),
            })
            .collect();
        if symbols.is_empty() && no_notes {
            return LoadErrorView::new(
                "音符が 1 つもありません。",
                "音符のある楽譜を開いてください。",
            );
        }
        LoadErrorView {
            reason: format!("対応していない記号が {} つあります。", symbols.len()),
            advice: "これらの記号を消して書き出し直してから、開いてください。".into(),
            symbols,
        }
    }
}

impl RunResultView {
    /// 採点の結果から作る。時刻が画面に渡せる範囲の外なら誤り。
    pub fn new(r: &RunResult) -> Result<RunResultView, String> {
        let notes = r
            .notes
            .iter()
            .map(|n| {
                Ok(NoteView {
                    ref_index: count(n.ref_index),
                    is_grace: n.is_grace,
                    pitch: pitch(n.pitch),
                    played: n.played.as_ref().map(played).transpose()?,
                    timing: timing(n.timing),
                    delta: n.delta_ns.map(UiTime::new).transpose()?,
                    duration: duration(n.duration),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(RunResultView {
            rules_version: r.rules_version.to_string(),
            end: match r.end.kind {
                EndKind::Normal => EndView::Normal,
                EndKind::Cap => EndView::Cap,
                EndKind::Stopped => EndView::Stopped,
            },
            end_at: UiTime::new(r.end.at_ns)?,
            notes,
            extras: r
                .extras
                .iter()
                .map(played)
                .collect::<Result<Vec<_>, String>>()?,
            items: r.items.map(|i| ItemsView {
                pitch: item(i.pitch, r.item_passed.map(|p| p.pitch)),
                timing: item(i.timing, None),
                duration: item(i.duration, r.item_passed.map(|p| p.duration)),
            }),
            passed: r.passed,
            stopped_at: r.stopped_at.map(count),
        })
    }
}

impl LiveEvent {
    /// `EngineEvent` を画面への通知にする。時刻が画面に渡せる範囲の外なら誤り（丸めない。P0-02）。
    pub fn from_engine(ev: EngineEvent) -> Result<LiveEvent, String> {
        Ok(match ev {
            EngineEvent::Started { timing: t } => LiveEvent::Started {
                origin: UiTime::new(t.origin_ns)?,
                tempo: TempoView {
                    num: t.tempo.num(),
                    den: t.tempo.den(),
                },
            },
            EngineEvent::Click {
                index,
                count_in,
                scheduled_ns,
            } => LiveEvent::Click {
                index,
                count_in,
                at: UiTime::new(scheduled_ns)?,
            },
            EngineEvent::NoteReceived { note, at_ns } => LiveEvent::NoteReceived {
                note,
                at: UiTime::new(at_ns)?,
            },
            EngineEvent::Marks(marks) => LiveEvent::Marks {
                marks: marks.iter().map(mark).collect(),
            },
            EngineEvent::Ended { result, record: r } => LiveEvent::Ended {
                result: RunResultView::new(&result)?,
                record: record(r),
            },
            EngineEvent::Invalid {
                reason: why,
                record: r,
            } => LiveEvent::Invalid {
                reason: reason(why),
                advice: advice(why),
                record: record(r),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 無効の回は、理由と、次にすることの案内を画面に渡す（Q-52 の C。人間の判断 2026-11-26）。
    #[test]
    fn invalid_event_carries_reason_and_advice() {
        let cases = [
            (
                InvalidReason::Disconnected,
                "MIDI 機器の接続が切れたため、この回は採点していません。",
                "ケーブルと電源",
            ),
            (
                InvalidReason::Overflow { count: 3 },
                "MIDI 入力を 3 件取りこぼしたため、この回は採点していません。",
                "もう一度",
            ),
            (
                InvalidReason::AudioLost,
                "音声の出力先が使えなくなったため、この回は採点していません。",
                "スピーカーやイヤホン",
            ),
        ];
        for (why, text, hint) in cases {
            let ev = LiveEvent::from_engine(EngineEvent::Invalid {
                reason: why,
                record: RecordStatus::NotWritten,
            })
            .unwrap();
            let LiveEvent::Invalid { reason, advice, .. } = ev else {
                panic!("Invalid でない");
            };
            assert_eq!(reason, text);
            assert!(advice.contains(hint), "{advice}");
            assert!(
                advice.ends_with("もう一度練習を始めてください。"),
                "{advice}"
            );
        }
    }

    fn issue(m: Option<usize>, element: &str, detail: &str) -> Issue {
        Issue {
            measure_index: m,
            element: element.into(),
            detail: detail.into(),
        }
    }

    /// 開けない楽譜の理由は、ボードの 04 の文言の形で渡す（REQ-105、UI-03）。
    #[test]
    fn load_error_names_the_reason_and_symbols() {
        let e = LoadErrorView::from_issues(
            &[
                issue(Some(4), "tremolo", "読まない"),
                issue(Some(11), "glissando", "読まない"),
            ],
            false,
        );
        assert_eq!(e.reason, "対応していない記号が 2 つあります。");
        assert_eq!(e.symbols[0].name, "トレモロ");
        assert_eq!(e.symbols[1].measure_index, Some(11));
        let parts = LoadErrorView::from_issues(&[issue(None, "part", "2つ以上")], false);
        assert_eq!(parts.reason, "パートが 2 つ以上あります。");
        assert!(parts.symbols.is_empty());
        let empty = LoadErrorView::from_issues(&[issue(None, "note", "音高のある音符が0個")], true);
        assert_eq!(empty.reason, "音符が 1 つもありません。");
        let rep = LoadErrorView::from_issues(
            &[issue(Some(3), "repeat", "繰り返しの展開が終わらない（…）")],
            false,
        );
        assert_eq!(rep.reason, "繰り返しが終わらない形になっています。");
    }

    #[test]
    fn live_event_is_tagged_and_times_are_numbers() {
        let ev = LiveEvent::NoteReceived {
            note: 60,
            at: UiTime::new(3_000_000_000).unwrap(),
        };
        assert_eq!(
            serde_json::to_string(&ev).unwrap(),
            r#"{"type":"note_received","note":60,"at":{"ns":3000000000}}"#
        );
        let decl = LiveEvent::decl(&ts_rs::Config::default());
        assert!(decl.contains("\"type\": \"note_received\""), "{decl}");
    }

    /// 画面は、書かれた音符の中身で OSMD の音符を探し、お手本の音の位置でカーソルを進める（1a-7）。
    #[test]
    fn score_view_has_written_notes_and_positions() {
        let mut loaded = etudition_core::score::read_score(include_bytes!(
            "../../../fixtures/s1/07-pickup.musicxml"
        ))
        .unwrap();
        loaded.score.measures.last_mut().unwrap().length = Quarters::new(2, 1);
        let e = etudition_core::expand::expand(&loaded.score);
        let v = ScoreView::new(
            String::new(),
            &loaded.score.notes,
            &e.sounding,
            &e.measures,
            &loaded.score.measures,
            Quarters::new(1, 1),
            Tempo::new(135, 2),
        )
        .unwrap();
        assert_eq!(v.measure_count, 3);
        assert_eq!(v.measures.len(), e.measures.len());
        // 終わりの位置は、最後の小節の実際の長さ（ここでは 2 拍に縮めた）で決まる
        assert_eq!(
            v.end_quarters,
            quarters(e.measures.last().unwrap().start + Quarters::new(2, 1)).unwrap()
        );
        assert_eq!(v.measures[0].pass, 1);
        assert_eq!(v.marked_tempo, Some(TempoView { num: 135, den: 2 }));
        assert_eq!(v.written.len(), loaded.score.notes.len());
        assert_eq!(v.written[0].id, "P1/m0/v1/n0");
        assert_eq!(v.notes.len(), e.sounding.len());
        // 弱起の音は 0 より前
        assert!(v.notes[0].start_quarters.num < 0);
        let json = serde_json::to_value(&v.written[0]).unwrap();
        assert!(json["offset_quarters"]["den"].is_number());
    }

    #[test]
    fn out_of_range_time_is_an_error() {
        let ev = EngineEvent::NoteReceived {
            note: 60,
            at_ns: i64::MAX,
        };
        assert!(LiveEvent::from_engine(ev).is_err());
    }
}
