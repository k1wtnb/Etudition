//! AC-29：サックスを想定した単音のパートの試験曲（`fixtures/1a/mono.musicxml`）でも、AC-06 と AC-07 が成り立つ。
//!
//! お手本の音高の約束（記譜音か実音か）は決めず、楽譜と流し込む MIDI を同じ音高で用意する（Q-33 の案 3）。
//! 誤り入りの MIDI は T1 と同じ道具（`make_error_midi`）で作り、`engine` の流し込み（`RunMode::Feed`）で採点する。
//! 期待値は、採点の仕様 v0 の 9-2 の表の行（T1 の同じ行）を、この曲の音の並びに当てはめて手で決めた。
//! T1 の行のうち、ここにない ST-08、14、15、17、21、22 は `feed_table.rs` の「単音のパート」の節で確かめる。
//! 和音にしかない ST-12、13 は、単音の曲に当てはまらないので入れない。

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use etudition_cli::errors::{ErrorKind, make_error_midi};
use etudition_core::expand::{Expansion, check_playable, expand};
use etudition_core::meter::Meter;
use etudition_core::rules::RULES_V0;
use etudition_core::score::read_score;
use etudition_core::scoring::{RunResult, TimingResult};
use etudition_core::timing::{Tempo, Timing};
use etudition_engine::input::FileInput;
use etudition_engine::record::{RecordStatus, score_hash};
use etudition_engine::session::{
    EngineEvent, PracticeSetup, RunMode, SessionOutcome, open_session,
};

const MONO: &[u8] = include_bytes!("../../../fixtures/1a/mono.musicxml");
const S: i64 = 1_000_000_000;

/// (名前, 表の行, 入れる誤り, 期待する（音程、タイミング、長さ、組）の数)。
/// お手本の並び：0 D5、1 E5、2 F#5、3 G5（二分音符）、4 A5、5 G5、6 F#5、7 D5（全音符）。
type Case = (
    &'static str,
    &'static str,
    &'static [ErrorKind],
    (u32, u32, u32, usize),
);

const CASES: &[Case] = &[
    ("as-written", "ST-01", &[], (0, 0, 0, 8)),
    (
        "wrong-pitch",
        "ST-02",
        &[ErrorKind::Pitch { index: 1, delta: 1 }],
        (1, 0, 0, 8),
    ),
    (
        "octave",
        "ST-03",
        &[ErrorKind::Pitch {
            index: 0,
            delta: -12,
        }],
        (1, 0, 0, 8),
    ),
    (
        "missing",
        "ST-04",
        &[ErrorKind::Drop { index: 4 }],
        (1, 0, 0, 7),
    ),
    (
        "extra",
        "ST-05",
        &[ErrorKind::Add {
            pitch: 72,
            start: (3, 1),
            len: (1, 4),
        }],
        (1, 0, 0, 8),
    ),
    (
        "late",
        "ST-06",
        &[ErrorKind::Shift {
            index: Some(3),
            by: (1, 4),
        }],
        (0, 1, 0, 8),
    ),
    (
        "late-at-tolerance",
        "ST-07",
        &[ErrorKind::Shift {
            index: Some(3),
            by: (1, 8),
        }],
        (0, 0, 0, 8),
    ),
    (
        "too-short",
        "ST-09",
        &[ErrorKind::Length {
            index: 0,
            len: (2, 5),
        }],
        (0, 0, 1, 8),
    ),
    (
        "too-long",
        "ST-09",
        &[ErrorKind::Length {
            index: 0,
            len: (8, 5),
        }],
        (0, 0, 1, 8),
    ),
    (
        "all-late",
        "ST-18",
        &[ErrorKind::Shift {
            index: None,
            by: (1, 4),
        }],
        (0, 8, 0, 8),
    ),
    (
        "wrong-pitch-and-late",
        "ST-19",
        &[
            ErrorKind::Pitch { index: 3, delta: 1 },
            ErrorKind::Shift {
                index: Some(3),
                by: (1, 4),
            },
        ],
        (1, 1, 0, 8),
    ),
    (
        "no-note-off",
        "ST-20",
        &[ErrorKind::NoOff { index: 7 }],
        (0, 0, 1, 8),
    ),
];

fn expansion() -> Expansion {
    let e = expand(&read_score(MONO).expect("読めるはず").score);
    check_playable(&e).expect("使えるはず");
    e
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("etudition-mono-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// 誤り入りの MIDI を流して採点する。採点の結果と、`result.json` の中身（書いたとき）を返す。
fn run(name: &str, errors: &[ErrorKind], dir: &Path) -> (RunResult, Option<serde_json::Value>) {
    let e = expansion();
    let timing = Timing {
        tempo: Tempo::new(60, 1).unwrap(),
        origin_ns: 4 * S,
    };
    let midi = make_error_midi(&e, errors);
    let input = FileInput::new(&midi, &e, &timing).expect("MIDI を読めるはず");
    let setup = PracticeSetup {
        expansion: e,
        score_hash: score_hash(MONO),
        timing,
        meter: Meter {
            beats: 4,
            beat_type: 4,
        },
        correction_ns: 0,
        record_dir: dir.to_path_buf(),
        rules: RULES_V0,
        start: None,
    };
    let open = open_session(setup, Box::new(input), None).expect("開けるはず");
    let last = std::sync::Mutex::new(None);
    let outcome = open.run(
        RunMode::Feed,
        &|ev| *last.lock().unwrap() = Some(ev),
        &AtomicBool::new(false),
    );
    let SessionOutcome::Scored(result) = outcome else {
        panic!("{name}：採点されるはず: {outcome:?}");
    };
    let json = match last.into_inner().unwrap() {
        Some(EngineEvent::Ended {
            record: RecordStatus::Written(files),
            ..
        }) => files
            .json
            .map(|p| serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()),
        _ => None,
    };
    (result, json)
}

/// 試験曲が単音のパートである（和音がない）こと、音の並びが冒頭の注のとおりであること。
#[test]
fn score_is_a_single_line() {
    let e = expansion();
    let got: Vec<i32> = e.sounding.iter().map(|s| s.pitch).collect();
    assert_eq!(got, [74, 76, 78, 79, 81, 79, 78, 74]);
    for w in e.sounding.windows(2) {
        assert!(
            w[0].start + w[0].duration <= w[1].start,
            "重なる音がある：{w:?}"
        );
    }
}

/// AC-29 の AC-06：誤りの種類ごとに、意図した項目の誤りの数が期待どおりで、ほかの項目は変わらない。
#[test]
fn error_cases_on_a_single_line() {
    let base = tmp("table");
    for (name, row, errors, expected) in CASES {
        let (r, _) = run(name, errors, &base.join(name));
        let i = r.items.expect("点数があるはず");
        let pairs = r.notes.iter().filter(|n| n.played.is_some()).count();
        assert_eq!(
            (i.pitch.errors, i.timing.errors, i.duration.errors, pairs),
            *expected,
            "{name}（{row}）"
        );
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// AC-29 の AC-07：同じ MIDI を2回流すと、採点の出力が一致する。`result.json` の q と合否も一致する。
#[test]
fn same_input_same_output_on_a_single_line() {
    let base = tmp("twice");
    for (name, _, errors, _) in CASES {
        let (a, json) = run(name, errors, &base.join(format!("{name}-1")));
        let (b, _) = run(name, errors, &base.join(format!("{name}-2")));
        assert_eq!(a, b, "{name}");
        let json = json.expect("result.json を書くはず");
        let items = a.items.unwrap();
        let saved = &json["result"]["items"];
        assert_eq!(saved["pitch"]["q"], items.pitch.q, "{name}");
        assert_eq!(saved["timing"]["q"], items.timing.q, "{name}");
        assert_eq!(saved["duration"]["q"], items.duration.q, "{name}");
        assert_eq!(json["result"]["passed"], a.passed.unwrap(), "{name}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

fn code(t: TimingResult) -> &'static str {
    match t {
        TimingResult::Within => "=",
        TimingResult::Early => "<",
        TimingResult::Late => ">",
        TimingResult::NotJudged => "-",
    }
}

/// AC-29 の AC-07：点数の控え（insta）。別のプロセスで流しても、控えと一致する（T1 の控えと同じ形）。
#[test]
fn scores_match_the_snapshot_on_a_single_line() {
    let base = tmp("snapshot");
    let mut out = String::new();
    for (name, _, errors, _) in CASES {
        let (r, _) = run(name, errors, &base.join(name));
        let i = r.items.unwrap();
        let notes: Vec<String> = r
            .notes
            .iter()
            .map(|n| format!("{:?}{}{:?}", n.pitch, code(n.timing), n.duration))
            .collect();
        let _ = writeln!(
            out,
            "{} {:?}@{} q=({},{},{}) passed={} extras={} | {}",
            name,
            r.end.kind,
            r.end.at_ns,
            i.pitch.q,
            i.timing.q,
            i.duration.q,
            r.passed.unwrap(),
            r.extras.len(),
            notes.join(" ")
        );
    }
    insta::assert_snapshot!(out);
    let _ = std::fs::remove_dir_all(&base);
}
