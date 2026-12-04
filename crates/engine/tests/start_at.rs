//! 止まった位置から始める回（仕様書 9 章、REQ-116、Q-54。計画 modern-ui-plan.md の T9、UI-10）。
//! 繰り返しのある楽譜の 2 回目の小節から始め、前の区間が分母にも抜けた音にも入らないこと、対応の窓の中の早い入力を拾うこと、
//! 番号が元のお手本の番号であること、記録に始めた位置が残り、全曲の回の記録の形は変わらないことを確かめる。

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use etudition_core::expand::{Expansion, StartPoint, check_playable, expand};
use etudition_core::meter::Meter;
use etudition_core::quarters::Quarters;
use etudition_core::rules::RULES_V0;
use etudition_core::score::read_score;
use etudition_core::scoring::{PitchResult, RunResult};
use etudition_core::timing::{Tempo, Timing, position_to_ns, span_to_ns};
use etudition_engine::click::{ClickPlan, FakeOut};
use etudition_engine::input::FileInput;
use etudition_engine::record::score_hash;
use etudition_engine::session::{
    EngineEvent, PracticeSetup, RunMode, SessionOutcome, open_session,
};

const PPQ: i64 = 960;
const REPEAT: &[u8] = include_bytes!("../../../fixtures/s1/05-repeat-volta.musicxml");

fn loaded() -> (Expansion, Meter) {
    let s = read_score(REPEAT).expect("読めるはず").score;
    let e = expand(&s);
    check_playable(&e).expect("使えるはず");
    (e, Meter::of(&s))
}

/// 楽譜どおりの MIDI。`shift` だけ全部の音を早める（tick）。
fn as_written_midi(e: &Expansion, shift: i64) -> Vec<u8> {
    use midly::num::{u4, u7, u15, u28};
    use midly::{
        Format, Header, MetaMessage, MidiMessage, Smf, Timing as T, TrackEvent, TrackEventKind,
    };
    let pickup = e
        .measures
        .first()
        .map_or(0, |m| (-m.start.num() * PPQ / m.start.den()).max(0));
    let tick = |q: Quarters| q.num() * PPQ / q.den() + pickup + 2 * PPQ;
    let mut evs: Vec<(i64, u8, u8, bool)> = Vec::new();
    for s in &e.sounding {
        evs.push((
            tick(s.start) - shift,
            1,
            u8::try_from(s.pitch).unwrap(),
            true,
        ));
        evs.push((
            tick(s.start + s.duration) - shift,
            0,
            u8::try_from(s.pitch).unwrap(),
            false,
        ));
    }
    evs.sort();
    let mut track = Vec::new();
    let mut prev = 0;
    for (t, _, key, on) in evs {
        let message = if on {
            MidiMessage::NoteOn {
                key: u7::new(key),
                vel: u7::new(100),
            }
        } else {
            MidiMessage::NoteOff {
                key: u7::new(key),
                vel: u7::new(0),
            }
        };
        track.push(TrackEvent {
            delta: u28::new(u32::try_from(t - prev).unwrap()),
            kind: TrackEventKind::Midi {
                channel: u4::new(0),
                message,
            },
        });
        prev = t;
    }
    track.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
    let smf = Smf {
        header: Header::new(
            Format::SingleTrack,
            T::Metrical(u15::new(u16::try_from(PPQ).unwrap())),
        ),
        tracks: vec![track],
    };
    let mut out = Vec::new();
    smf.write_std(&mut out).unwrap();
    out
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("etudition-start-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// 殻の `timing_of` と同じ：前カウントの終わりが位置 `from` に当たる。
fn timing_from(meter: Meter, from: Quarters) -> Timing {
    let tempo = Tempo::new(60, 1).unwrap();
    Timing {
        tempo,
        origin_ns: span_to_ns(&tempo, meter.measure()) - span_to_ns(&tempo, from),
    }
}

/// 2 回目に弾く小節のうち最初のもの。
fn second_pass(e: &Expansion) -> usize {
    e.measures
        .iter()
        .position(|m| m.pass == 2)
        .expect("繰り返しがあるはず")
}

struct Run {
    result: RunResult,
    events: Vec<EngineEvent>,
    json: serde_json::Value,
}

/// `start` があればその位置から（MIDI は始めた位置から `keep_before` ns 前までを残す）、なければ全曲を流す。
fn run(
    start: Option<usize>,
    shift: i64,
    keep_before: i64,
    dir: &Path,
) -> (Run, Option<StartPoint>) {
    let (full, meter) = loaded();
    let (expansion, point) = match start {
        Some(v) => {
            let (e, p) = full.from_visit(v).expect("始められるはず");
            (e, Some(p))
        }
        None => (full.clone(), None),
    };
    let from = point.map_or(Quarters::ZERO, |p| p.position);
    let t = timing_from(meter, from);
    // MIDI の先頭には四分音符 2 つ分の空きを置いた（早める音が負の tick にならないように）（tick の原点のずれ）。FileInput は弱起の長さだけを引くので、ここで合わせる
    let t_file = Timing {
        origin_ns: t.origin_ns - 2 * span_to_ns(&t.tempo, Quarters::new(1, 1)),
        ..t
    };
    let input = FileInput::new(&as_written_midi(&full, shift), &full, &t_file)
        .unwrap()
        .starting_at(position_to_ns(&t, from) - keep_before);
    let setup = PracticeSetup {
        expansion,
        score_hash: score_hash(REPEAT),
        timing: t,
        meter,
        correction_ns: 0,
        record_dir: dir.to_path_buf(),
        rules: RULES_V0,
        start: point,
    };
    let open = open_session(setup, Box::new(input), Some(Box::new(FakeOut::new(0, 0)))).unwrap();
    let cell = std::sync::Mutex::new(Vec::new());
    let outcome = open.run(
        RunMode::Feed,
        &|ev| cell.lock().unwrap().push(ev),
        &AtomicBool::new(false),
    );
    let events = cell.into_inner().unwrap();
    let SessionOutcome::Scored(result) = outcome else {
        panic!("採点されるはず: {outcome:?}")
    };
    let json = serde_json::from_slice(&std::fs::read(dir.join("result.json")).unwrap()).unwrap();
    (
        Run {
            result,
            events,
            json,
        },
        point,
    )
}

#[test]
fn starting_at_the_second_pass_scores_only_from_there() {
    let (full, meter) = loaded();
    let v = second_pass(&full);
    let dir = tmp("pass2");
    let (r, p) = run(Some(v), 0, 0, &dir);
    let p = p.unwrap();
    assert_eq!(p.pass, 2);
    let first = full
        .sounding
        .iter()
        .filter(|n| n.start < full.measures[v].start)
        .count();
    assert_eq!(p.first_ref, first);
    assert!(first > 0, "前の区間に音があるはず");
    // 前の区間の音は、抜けた音にも分母にも入れない
    assert_eq!(r.result.notes.len(), full.sounding.len() - first);
    assert!(
        r.result
            .notes
            .iter()
            .all(|n| n.pitch == PitchResult::Correct)
    );
    assert!(r.result.extras.is_empty());
    assert_eq!(r.result.passed, Some(true));
    // 番号は元のお手本の番号
    let idx: Vec<usize> = r.result.notes.iter().map(|n| n.ref_index).collect();
    assert_eq!(idx, (first..full.sounding.len()).collect::<Vec<_>>());
    let marked: Vec<usize> = r
        .events
        .iter()
        .filter_map(|e| match e {
            EngineEvent::Marks(m) => Some(m.iter().map(|x| x.ref_index)),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(marked.first(), Some(&first), "印も元のお手本の番号");
    // 前カウントは始めた位置の前の 1 小節で、最初のクリックは時刻 0
    let t = timing_from(meter, p.position);
    let clicks: Vec<(u32, bool, i64)> = r
        .events
        .iter()
        .filter_map(|e| match e {
            EngineEvent::Click {
                index,
                count_in,
                scheduled_ns,
            } => Some((*index, *count_in, *scheduled_ns)),
            _ => None,
        })
        .collect();
    assert_eq!(clicks[0], (0, true, 0));
    let n = usize::try_from(meter.clicks()).unwrap();
    assert!(clicks[..n].iter().all(|c| c.1));
    assert_eq!(
        clicks[n],
        (
            u32::try_from(n).unwrap(),
            false,
            position_to_ns(&t, p.position)
        )
    );
    // 記録：始めた位置と、前カウントの終わり（その位置）の時刻
    assert_eq!(r.json["start"]["measure_index"], p.measure_index);
    assert_eq!(r.json["start"]["pass"], 2);
    assert_eq!(
        r.json["count_in_end_ns"],
        span_to_ns(&t.tempo, meter.measure())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn early_input_inside_the_window_is_picked_up() {
    let (full, _) = loaded();
    let v = second_pass(&full);
    let dir = tmp("early");
    // 全部の音を 1/32 拍（30 tick）早く弾き、始めた位置の 100 ms 前からの入力を残す
    let (r, p) = run(Some(v), 30, 100_000_000, &dir);
    let first = &r.result.notes[0];
    assert_eq!(first.ref_index, p.unwrap().first_ref);
    assert_eq!(
        first.pitch,
        PitchResult::Correct,
        "始めた位置の最初の音の早い入力を拾う"
    );
    assert!(first.delta_ns.unwrap() < 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn whole_song_record_keeps_its_form() {
    let (full, meter) = loaded();
    let dir = tmp("whole");
    let (r, p) = run(None, 0, 0, &dir);
    assert!(p.is_none());
    assert_eq!(r.result.notes.len(), full.sounding.len());
    assert!(
        r.json.get("start").is_none(),
        "全曲の回は始めた位置を書かない（それまでの記録と同じ形）"
    );
    let t = timing_from(meter, Quarters::ZERO);
    assert_eq!(r.json["count_in_end_ns"], t.origin_ns);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn from_visit_rejects_out_of_range() {
    let (full, _) = loaded();
    assert!(full.from_visit(full.measures.len()).is_none());
    let (e, p) = full.from_visit(0).unwrap();
    assert_eq!(p.first_ref, 0);
    assert_eq!(e.sounding.len(), full.sounding.len());
}

#[test]
fn click_plan_from_a_measure_head() {
    let (full, meter) = loaded();
    let v = second_pass(&full);
    let (e, p) = full.from_visit(v).unwrap();
    let t = timing_from(meter, p.position);
    let plan = ClickPlan::from(&t, meter, &e, p.position);
    let whole = ClickPlan::new(&timing_from(meter, Quarters::ZERO), meter, &full);
    for (i, c) in plan.clicks.iter().enumerate() {
        assert_eq!(c.index, u32::try_from(i).unwrap(), "番号は列の順");
    }
    assert_eq!(plan.clicks[0].scheduled_ns, 0);
    assert!(plan.clicks.len() < whole.clicks.len());
    assert_eq!(
        plan.clicks.iter().filter(|c| c.count_in).count(),
        whole.clicks.iter().filter(|c| c.count_in).count()
    );
}
