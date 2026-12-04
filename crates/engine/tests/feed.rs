//! 1a-4：流し込みから採点と記録まで（AC-10、AC-21 の書いて読み戻す部分、AC-42 の (1)(3)）。
//! 1a-9 の engine の部分：接続が切れた回を無効にする（REQ-103、AC-43 の切断の部分）。

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use etudition_core::expand::{Expansion, check_playable, expand};
use etudition_core::meter::Meter;
use etudition_core::rules::RULES_V0;
use etudition_core::score::read_score;
use etudition_core::scoring::{EndKind, RunResult};
use etudition_core::timing::{Tempo, Timing};
use etudition_engine::click::{AudioOut, FakeOut};
use etudition_engine::input::{FileInput, StartError};
use etudition_engine::record::{RecordStatus, score_hash};
use etudition_engine::session::{
    EngineEvent, InvalidReason, PracticeSetup, RunMode, SessionOutcome, open_session,
};

const S: i64 = 1_000_000_000;
const PPQ: i64 = 960;

const PICKUP: &[u8] = include_bytes!("../../../fixtures/s1/07-pickup.musicxml");
const TIE: &[u8] = include_bytes!("../../../fixtures/s1/01-tie.musicxml");

fn expansion(score: &[u8]) -> Expansion {
    let e = expand(&read_score(score).expect("読めるはず").score);
    check_playable(&e).expect("使えるはず");
    e
}

/// お手本から、楽譜どおりの MIDI（弱起の音から始まる形）を作る。`drop_last` なら最後の音を弾かない。
fn as_written_midi(e: &Expansion, drop_last: bool) -> Vec<u8> {
    use midly::num::{u4, u7, u15, u28};
    use midly::{
        Format, Header, MetaMessage, MidiMessage, Smf, Timing as T, TrackEvent, TrackEventKind,
    };
    let pickup = e
        .measures
        .first()
        .map_or(0, |m| (-m.start.num() * PPQ / m.start.den()).max(0));
    let tick = |q: etudition_core::quarters::Quarters| q.num() * PPQ / q.den() + pickup;
    let n = e.sounding.len() - usize::from(drop_last);
    // (tick, ノートオフが先, ノート番号, オンか)
    let mut evs: Vec<(i64, u8, u8, bool)> = Vec::new();
    for s in &e.sounding[..n] {
        evs.push((tick(s.start), 1, s.pitch as u8, true));
        evs.push((tick(s.start + s.duration), 0, s.pitch as u8, false));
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
        header: Header::new(Format::SingleTrack, T::Metrical(u15::new(PPQ as u16))),
        tracks: vec![track],
    };
    let mut out = Vec::new();
    smf.write_std(&mut out).unwrap();
    out
}

/// 楽譜どおりに流したときに受けるはずのメッセージの列（時刻、バイト列）。並びは時刻、同じ時刻はノートオフが先。
fn expected_events(e: &Expansion, t: &Timing) -> Vec<(i64, [u8; 3])> {
    use etudition_core::timing::position_to_ns;
    let mut v: Vec<(i64, u8, [u8; 3])> = Vec::new();
    for s in &e.sounding {
        let key = s.pitch as u8;
        v.push((position_to_ns(t, s.start), 1, [0x90, key, 100]));
        v.push((position_to_ns(t, s.start + s.duration), 0, [0x80, key, 0]));
    }
    v.sort();
    v.into_iter().map(|(ns, _, b)| (ns, b)).collect()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("etudition-feed-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn timing(tempo: u32, origin_ns: i64) -> Timing {
    Timing {
        tempo: Tempo::new(tempo, 1).unwrap(),
        origin_ns,
    }
}

struct Run {
    outcome: SessionOutcome,
    events: Vec<EngineEvent>,
}

/// 流し込みの設定（既定：補正 0、切断なし、流し込み、閉じない）。
#[derive(Clone, Copy)]
struct Opts {
    correction_ns: i64,
    disconnect_at: Option<i64>,
    mode: RunMode,
    stop_now: bool,
    /// 最初のノートオンの通知で終了を要求する（演奏の途中で閉じる）。
    stop_on_first_note: bool,
    /// クリックの音（1a-5）。
    audio: Audio,
}

/// 試験の音声出力。
#[derive(Clone, Copy)]
enum Audio {
    None,
    /// cpal の時刻は時計 ＋ 5 秒、遅れ 20 ms。
    Fake,
    LostAfter(usize),
}

fn audio_of(a: Audio) -> Option<Box<dyn AudioOut + Send>> {
    match a {
        Audio::None => None,
        Audio::Fake => Some(Box::new(FakeOut::new(5 * S, 20_000_000))),
        Audio::LostAfter(n) => Some(Box::new(FakeOut::new(0, 0).lost_after(n))),
    }
}

const FEED: Opts = Opts {
    correction_ns: 0,
    disconnect_at: None,
    mode: RunMode::Feed,
    stop_now: false,
    stop_on_first_note: false,
    audio: Audio::None,
};

fn feed(score: &[u8], midi: &[u8], t: Timing, dir: &Path, o: Opts) -> Run {
    let e = expansion(score);
    let mut input = FileInput::new(midi, &e, &t).expect("MIDI を読めるはず");
    if let Some(at) = o.disconnect_at {
        input = input.disconnect_at(at);
    }
    let setup = PracticeSetup {
        expansion: e,
        score_hash: score_hash(score),
        timing: t,
        meter: Meter {
            beats: 4,
            beat_type: 4,
        },
        correction_ns: o.correction_ns,
        record_dir: dir.to_path_buf(),
        rules: RULES_V0,
        start: None,
    };
    let open = open_session(setup, Box::new(input), audio_of(o.audio)).expect("開けるはず");
    let seen = Mutex::new(Vec::new());
    let stop = AtomicBool::new(o.stop_now);
    let notify = |ev: EngineEvent| {
        if o.stop_on_first_note && matches!(ev, EngineEvent::NoteReceived { .. }) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        seen.lock().unwrap().push(ev);
    };
    let outcome = open.run(o.mode, &notify, &stop);
    Run {
        outcome,
        events: seen.into_inner().unwrap(),
    }
}

fn scored(r: &Run) -> &RunResult {
    match &r.outcome {
        SessionOutcome::Scored(res) => res,
        o => panic!("採点されるはず: {o:?}"),
    }
}

/// AC-21・AC-10：楽譜どおりの MIDI を流すと誤り 0 で正常に終わり、result.json を読み戻すと値が流した値と一致する。
/// 弱起の音（前カウントの間）も採点する（AC-14）。
#[test]
fn feed_as_written_scores_and_records() {
    let dir = tmp("as-written");
    let t = timing(60, 4 * S);
    let e = expansion(PICKUP);
    let r = feed(
        PICKUP,
        &as_written_midi(&e, false),
        t,
        &dir.join("run"),
        FEED,
    );
    let res = scored(&r);
    assert_eq!(res.end.kind, EndKind::Normal);
    let items = res.items.unwrap();
    assert_eq!(
        (
            items.pitch.errors,
            items.timing.errors,
            items.duration.errors
        ),
        (0, 0, 0)
    );
    assert_eq!(res.passed, Some(true));
    assert!(matches!(
        r.events.first(),
        Some(EngineEvent::Started { .. })
    ));
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, EngineEvent::NoteReceived { .. }))
    );
    assert!(r.events.iter().any(|e| matches!(e, EngineEvent::Marks(_))));
    let Some(EngineEvent::Ended {
        record: RecordStatus::Written(files),
        ..
    }) = r.events.last()
    else {
        panic!("記録したはず: {:?}", r.events.last());
    };
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(files.json.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(json["rules_version"], "v0");
    assert_eq!(json["score_sha256"], score_hash(PICKUP));
    assert_eq!(json["tempo"]["num"], 60);
    assert_eq!(json["tempo"]["den"], 1);
    assert_eq!(json["count_in_end_ns"], 4 * S);
    assert_eq!(json["correction_ns"], 0);
    // 全部のイベントを、流した列と比べる（弱起の G4 は 3 秒＝前カウントの4拍目）
    let expected = expected_events(&e, &t);
    let got: Vec<(i64, i64, Vec<u8>)> = json["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["raw_ns"].as_i64().unwrap(),
                v["corrected_ns"].as_i64().unwrap(),
                v["bytes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|b| b.as_u64().unwrap() as u8)
                    .collect(),
            )
        })
        .collect();
    let want: Vec<(i64, i64, Vec<u8>)> = expected
        .iter()
        .map(|(ns, b)| (*ns, *ns, b.to_vec()))
        .collect();
    assert_eq!(got, want);
    assert_eq!(want[0].0, 3 * S);
    assert_eq!(json["result"]["items"]["pitch"]["q"], 1_000_000);
    assert_eq!(json["result"]["passed"], true);
    let mid = std::fs::read(files.midi.as_ref().unwrap()).unwrap();
    let smf = midly::Smf::parse(&mid).unwrap();
    // performance.mid：全部のメッセージの音高、オンかオフか、時刻（1 tick ＝ 約 0.52 ms の分解能）を比べる
    let mut tick: i64 = 0;
    let mut midi_got = Vec::new();
    for ev in &smf.tracks[0] {
        tick += i64::from(ev.delta.as_int());
        if let midly::TrackEventKind::Midi { message, .. } = ev.kind {
            let (key, on) = match message {
                midly::MidiMessage::NoteOn { key, vel } => (key.as_int(), vel.as_int() != 0),
                midly::MidiMessage::NoteOff { key, .. } => (key.as_int(), false),
                _ => continue,
            };
            midi_got.push((tick, key, on));
        }
    }
    let midi_want: Vec<(i64, u8, bool)> = expected
        .iter()
        .map(|(ns, b)| {
            (
                ns * 960 / 500_000_000,
                b[1],
                b[0] & 0xf0 == 0x90 && b[2] != 0,
            )
        })
        .collect();
    assert_eq!(midi_got, midi_want);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SR-02、AC-10：補正の値を引いた時刻で採点し、生の時刻と補正後の時刻を両方記録する。
#[test]
fn correction_is_recorded_and_applied() {
    let dir = tmp("correction");
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let r = feed(
        TIE,
        &as_written_midi(&e, false),
        t,
        &dir.join("run"),
        Opts {
            correction_ns: 5_000_000,
            ..FEED
        },
    );
    let res = scored(&r);
    assert_eq!(res.items.unwrap().timing.errors, 0);
    assert_eq!(res.notes[0].delta_ns, Some(-5_000_000));
    let Some(EngineEvent::Ended {
        record: RecordStatus::Written(files),
        ..
    }) = r.events.last()
    else {
        panic!("記録したはず");
    };
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(files.json.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(json["correction_ns"], 5_000_000);
    assert_eq!(json["events"][0]["raw_ns"], 4 * S);
    assert_eq!(json["events"][0]["corrected_ns"], 4 * S - 5_000_000);
    let _ = std::fs::remove_dir_all(&dir);
}

/// REQ-103（1a-9 の engine の部分）：接続が切れた回は無効にし、採点せず、result.json に理由を書く。
/// performance.mid も書く（Q-51。人間の回答 2026-11-26「無効の回でも performance.mid を書く」）。
#[test]
fn disconnect_makes_the_run_invalid() {
    let dir = tmp("disconnect");
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let r = feed(
        TIE,
        &as_written_midi(&e, false),
        t,
        &dir.join("run"),
        Opts {
            disconnect_at: Some(5 * S),
            ..FEED
        },
    );
    assert_eq!(
        r.outcome,
        SessionOutcome::Invalid(InvalidReason::Disconnected)
    );
    let Some(EngineEvent::Invalid {
        record: RecordStatus::Written(files),
        ..
    }) = r.events.last()
    else {
        panic!("無効の回を記録したはず: {:?}", r.events.last());
    };
    let midi = std::fs::read(files.midi.as_ref().expect("performance.mid を書いたはず")).unwrap();
    assert!(midi.starts_with(b"MThd"));
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(files.json.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(json["invalid_reason"], "MIDI の接続が切れた");
    assert!(json["result"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Q-51（人間の回答 2026-11-26「止まった回でも二つの記録はとる」）：止まった回も `result.json` と `performance.mid` を書く。
/// `result.json` の結果は終わり方が「止まった」で、点数と合否はない。
#[test]
fn stopped_run_writes_both_records() {
    let dir = tmp("stopped");
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let r = feed(TIE, &as_written_midi(&e, true), t, &dir.join("run"), FEED);
    assert_eq!(scored(&r).end.kind, EndKind::Stopped);
    let Some(EngineEvent::Ended {
        record: RecordStatus::Written(files),
        ..
    }) = r.events.last()
    else {
        panic!("止まった回を記録したはず: {:?}", r.events.last());
    };
    assert!(files.midi.as_ref().is_some_and(|p| p.exists()));
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(files.json.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(json["result"]["end"]["kind"], "Stopped", "{json}");
    assert!(json["result"]["items"].is_null());
    assert!(json["result"]["passed"].is_null());
    assert!(json["invalid_reason"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

/// AC-42 の (1)：書き込めない記録先なら、採点の結果は返り、「記録できなかった」になり、書きかけが残らない。
#[test]
fn unwritable_record_dir_fails_cleanly() {
    let base = tmp("unwritable");
    std::fs::create_dir_all(&base).unwrap();
    let file = base.join("not-a-dir");
    std::fs::write(&file, b"x").unwrap();
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let r = feed(TIE, &as_written_midi(&e, false), t, &file.join("run"), FEED);
    assert_eq!(scored(&r).passed, Some(true));
    assert!(matches!(
        r.events.last(),
        Some(EngineEvent::Ended {
            record: RecordStatus::Failed(_),
            ..
        })
    ));
    let left: Vec<_> = std::fs::read_dir(&base)
        .unwrap()
        .map(|d| d.unwrap().file_name())
        .collect();
    assert_eq!(left, ["not-a-dir"]);
    let _ = std::fs::remove_dir_all(&base);
}

/// AC-42 の (3)：演奏の途中で閉じた回は、何も記録しない（一時フォルダも残らない）。
#[test]
fn cancelled_run_writes_nothing() {
    let dir = tmp("cancel");
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let r = feed(
        TIE,
        &as_written_midi(&e, false),
        t,
        &dir.join("run"),
        Opts {
            stop_on_first_note: true,
            ..FEED
        },
    );
    assert_eq!(r.outcome, SessionOutcome::Cancelled);
    assert!(!dir.exists(), "記録先も一時フォルダも残らない");
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, EngineEvent::NoteReceived { .. })),
        "演奏の途中で閉じた"
    );
}

/// 時計で進む回（Live）も、同じ採点と記録の経路を通る。テンポ 600 で約 1 秒。
#[test]
fn live_mode_reaches_the_same_result() {
    let dir = tmp("live");
    let t = timing(600, 0);
    let e = expansion(TIE);
    let r = feed(
        TIE,
        &as_written_midi(&e, false),
        t,
        &dir.join("run"),
        Opts {
            mode: RunMode::Live,
            ..FEED
        },
    );
    let res = scored(&r);
    assert_eq!(res.end.kind, EndKind::Normal);
    assert_eq!(res.end.at_ns, 8 * S / 10);
    let items = res.items.unwrap();
    assert_eq!(
        (
            items.pitch.errors,
            items.timing.errors,
            items.duration.errors
        ),
        (0, 0, 0)
    );
    assert!(r.events.iter().any(|e| matches!(e, EngineEvent::Marks(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 1a-7：時刻どおりの流し込みは、即時の流し込みと同じ通知を同じ順に送り、同じ結果になる。
/// 終わりの時刻まで待ってから採点する。途中で終了を要求したら、記録しない。
#[test]
fn paced_feed_sends_the_same_events_in_time() {
    let dir = tmp("paced");
    let t = timing(600, 0);
    let e = expansion(TIE);
    let midi = as_written_midi(&e, false);
    let quick = feed(TIE, &midi, t, &dir.join("quick"), FEED);
    let began = std::time::Instant::now();
    let paced = feed(
        TIE,
        &midi,
        t,
        &dir.join("paced"),
        Opts {
            mode: RunMode::FeedPaced,
            ..FEED
        },
    );
    let res = scored(&paced);
    assert!(began.elapsed().as_nanos() >= u128::try_from(res.end.at_ns).unwrap());
    assert_eq!(res, scored(&quick));
    // 最後の `Ended` は記録先のパスが違うので、それより前の通知を比べる
    let n = quick.events.len();
    assert_eq!(paced.events.len(), n);
    assert_eq!(paced.events[..n - 1], quick.events[..n - 1]);
    assert!(matches!(paced.events[n - 1], EngineEvent::Ended { .. }));
    assert!(dir.join("paced").join("result.json").exists());

    let stopped = feed(
        TIE,
        &midi,
        t,
        &dir.join("stopped"),
        Opts {
            mode: RunMode::FeedPaced,
            stop_on_first_note: true,
            ..FEED
        },
    );
    assert!(matches!(stopped.outcome, SessionOutcome::Cancelled));
    assert!(!dir.join("stopped").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 終了を要求した後に接続が切れても、記録しない（閉じた回。REQ-102。Astra の監査）。
/// 時計で進む回で、最初のノートオンの通知で終了を要求し、同じ受け取りで切断を受ける。
#[test]
fn stop_then_disconnect_writes_nothing() {
    let dir = tmp("stop-then-disconnect");
    let t = timing(600, 0);
    let e = expansion(TIE);
    let r = feed(
        TIE,
        &as_written_midi(&e, false),
        t,
        &dir.join("run"),
        Opts {
            disconnect_at: Some(S / 2),
            mode: RunMode::Live,
            stop_on_first_note: true,
            ..FEED
        },
    );
    assert_eq!(r.outcome, SessionOutcome::Cancelled);
    assert!(!dir.exists());
}

/// 最後のメッセージを、`request_flush`（受けた分を渡し切る要求）で初めて渡す試験用の入力（中継が遅れて渡す分を作る。Astra の監査）。
/// 渡し終えたと答えるのは、2回目に聞かれたとき（練習のスレッドが待つ間も列を読むことを通す）。
struct HeldLastInput {
    msgs: Vec<etudition_engine::input::InputMsg>,
    producer: Option<etudition_engine::rtrb::Producer<etudition_engine::input::InputMsg>>,
    asked: std::sync::atomic::AtomicU32,
}

impl etudition_engine::input::MidiInput for HeldLastInput {
    fn open(
        &mut self,
        _clock: etudition_engine::clock::EngineClock,
        mut sink: etudition_engine::input::InputSink,
    ) -> Result<(), StartError> {
        let last = self.msgs.len() - 1;
        for m in self.msgs.drain(..last) {
            sink.producer.push(m).unwrap();
        }
        self.producer = Some(sink.producer);
        Ok(())
    }
    fn request_flush(&mut self) -> u64 {
        if let Some(p) = self.producer.as_mut() {
            for m in self.msgs.drain(..) {
                p.push(m).unwrap();
            }
        }
        1
    }
    fn flushed(&self, _ticket: u64) -> bool {
        self.asked
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            >= 1
    }
    fn close(&mut self) {}
}

/// 時計で進む回は、終わりが決まりそうになったら受けた分を渡し切らせ、中継が遅れて渡した音（終わり際のノートオフ）も採点と記録に入れる。
#[test]
fn live_mode_takes_what_arrives_when_input_flushes() {
    let dir = tmp("live-held");
    let t = timing(600, 0);
    let e = expansion(TIE);
    let msgs = FileInput::new(&as_written_midi(&e, false), &e, &t)
        .unwrap()
        .messages()
        .to_vec();
    let last_ns = match msgs.last() {
        Some(etudition_engine::input::InputMsg::Midi(r)) => r.at_ns,
        m => panic!("最後はノートのはず: {m:?}"),
    };
    let input = HeldLastInput {
        msgs,
        producer: None,
        asked: std::sync::atomic::AtomicU32::new(0),
    };
    let open = open_session(setup_for(TIE, t, &dir.join("run")), Box::new(input), None).unwrap();
    let outcome = open.run(RunMode::Live, &|_| {}, &AtomicBool::new(false));
    let SessionOutcome::Scored(res) = outcome else {
        panic!("採点されるはず: {outcome:?}");
    };
    let items = res.items.unwrap();
    assert_eq!(items.duration.errors, 0, "終わり際のノートオフも採点に入る");
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("run").join("result.json")).unwrap())
            .unwrap();
    let events = json["events"].as_array().unwrap();
    assert!(
        events.iter().any(|e| e["raw_ns"] == last_ns),
        "記録にも入る"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 渡し切らせたときに切断が届いたら、その回は切断で無効にする（採点しない。Astra の監査）。
#[test]
fn live_mode_turns_a_late_disconnect_into_invalid() {
    let dir = tmp("live-held-disconnect");
    let t = timing(600, 0);
    let e = expansion(TIE);
    let mut msgs = FileInput::new(&as_written_midi(&e, false), &e, &t)
        .unwrap()
        .messages()
        .to_vec();
    msgs.push(etudition_engine::input::InputMsg::Disconnected);
    let input = HeldLastInput {
        msgs,
        producer: None,
        asked: std::sync::atomic::AtomicU32::new(0),
    };
    let open = open_session(setup_for(TIE, t, &dir.join("run")), Box::new(input), None).unwrap();
    let outcome = open.run(RunMode::Live, &|_| {}, &AtomicBool::new(false));
    assert_eq!(
        outcome,
        SessionOutcome::Invalid(InvalidReason::Disconnected)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn setup_for(score: &[u8], t: Timing, dir: &Path) -> PracticeSetup {
    PracticeSetup {
        expansion: expansion(score),
        score_hash: score_hash(score),
        timing: t,
        meter: Meter {
            beats: 4,
            beat_type: 4,
        },
        correction_ns: 0,
        record_dir: dir.to_path_buf(),
        rules: RULES_V0,
        start: None,
    }
}

/// AC-15：偽の音声出力で、クリックの予定時刻、cpal の時刻の組、鳴った時刻（`Instant` の軸）が `result.json` に計算どおり残る。
/// クリックは通知にも出る（同じ時刻ならノートオンより先）。回の終わりより後のクリックは記録しない。
#[test]
fn clicks_are_notified_and_recorded_with_cpal_times() {
    let dir = tmp("clicks");
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let r = feed(
        TIE,
        &as_written_midi(&e, true),
        t,
        &dir.join("run"),
        Opts {
            audio: Audio::Fake,
            ..FEED
        },
    );
    let end = scored(&r).end.at_ns;
    let clicks: Vec<(u32, bool, i64)> = r
        .events
        .iter()
        .filter_map(|ev| match ev {
            EngineEvent::Click {
                index,
                count_in,
                scheduled_ns,
            } => Some((*index, *count_in, *scheduled_ns)),
            _ => None,
        })
        .collect();
    assert_eq!(
        &clicks[..5],
        &[
            (0, true, 0),
            (1, true, S),
            (2, true, 2 * S),
            (3, true, 3 * S),
            (4, false, 4 * S)
        ]
    );
    assert!(clicks.iter().all(|c| c.2 <= end));
    // 4 秒のクリックは、4 秒のノートオンより先に知らせる
    let first_note = r
        .events
        .iter()
        .position(|ev| matches!(ev, EngineEvent::NoteReceived { .. }))
        .unwrap();
    let click4 = r
        .events
        .iter()
        .position(|ev| matches!(ev, EngineEvent::Click { index: 4, .. }))
        .unwrap();
    assert!(click4 < first_note);

    let Some(EngineEvent::Ended {
        record: RecordStatus::Written(files),
        ..
    }) = r.events.last()
    else {
        panic!("記録したはず: {:?}", r.events.last());
    };
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(files.json.as_ref().unwrap()).unwrap()).unwrap();
    let rec = json["clicks"].as_array().unwrap();
    assert_eq!(rec.len(), clicks.len());
    let c1 = &rec[1];
    assert_eq!(c1["index"], 1);
    assert_eq!(c1["scheduled_ns"], S);
    // コールバックは予定の 20 ms 前、再生は予定ちょうど（cpal の軸は 5 秒ずれ）。鳴った時刻は予定と同じ
    assert_eq!(c1["cpal_callback_ns"], 5 * S + S - 20_000_000);
    assert_eq!(c1["cpal_playback_ns"], 5 * S + S);
    assert_eq!(c1["at_ns"], S);
    let _ = std::fs::remove_dir_all(&dir);
}

/// AC-46：出力先がなければ始めず（`NoAudioOutput`）、ファイルを作らない。
#[test]
fn missing_audio_output_does_not_start() {
    let dir = tmp("no-audio");
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let input = FileInput::new(&as_written_midi(&e, true), &e, &t).unwrap();
    let got = open_session(
        setup_for(TIE, t, &dir.join("run")),
        Box::new(input),
        Some(Box::new(FakeOut::missing())),
    );
    assert_eq!(got.err(), Some(StartError::NoAudioOutput));
    assert!(!dir.join("run").exists());
}

/// AC-46：演奏の途中で出力先を失うと、その回は無効になり、点数と合否を出さず、`result.json` に理由が書かれる。
#[test]
fn lost_audio_output_makes_the_run_invalid() {
    let dir = tmp("audio-lost");
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let r = feed(
        TIE,
        &as_written_midi(&e, true),
        t,
        &dir.join("run"),
        Opts {
            audio: Audio::LostAfter(2),
            ..FEED
        },
    );
    assert_eq!(r.outcome, SessionOutcome::Invalid(InvalidReason::AudioLost));
    let Some(EngineEvent::Invalid {
        record: RecordStatus::Written(files),
        ..
    }) = r.events.last()
    else {
        panic!("無効の回を記録したはず: {:?}", r.events.last());
    };
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(files.json.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(json["invalid_reason"], "音声の出力先がなくなった");
    assert!(json["result"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 実機の入力と同じ投入（`input::accept`）で、小さい内側の列を本当にあふれさせてから、
/// 楽譜どおりの音を送る試験用の入力（REQ-104 のあふれを起こす）。
struct OverflowInput {
    inner: FileInput,
    /// 内側の列の長さ（これを超えて入れた分があふれる）。
    capacity: usize,
    /// 入れようとするメッセージの数。
    sent: usize,
}

impl etudition_engine::input::MidiInput for OverflowInput {
    fn open(
        &mut self,
        clock: etudition_engine::clock::EngineClock,
        sink: etudition_engine::input::InputSink,
    ) -> Result<(), StartError> {
        let (mut tx, _rx) = etudition_engine::rtrb::RingBuffer::new(self.capacity);
        for n in 0..self.sent {
            let r = etudition_engine::input::raw_midi(
                0,
                0,
                &[0x90, 60, u8::try_from(n % 100).unwrap() + 1],
            )
            .unwrap();
            etudition_engine::input::accept(
                &mut tx,
                &sink.overflow,
                etudition_engine::input::InputMsg::Midi(r),
            );
        }
        self.inner.open(clock, sink)
    }
    fn close(&mut self) {
        self.inner.close();
    }
}

/// AC-44：受け渡しのあふれがあると、その回は無効になり、点数と合否を出さず、`result.json` にあふれの数と理由が書かれる。
#[test]
fn overflow_makes_the_run_invalid() {
    let dir = tmp("overflow");
    let t = timing(60, 4 * S);
    let e = expansion(TIE);
    let input = OverflowInput {
        inner: FileInput::new(&as_written_midi(&e, false), &e, &t).unwrap(),
        capacity: 2,
        sent: 5,
    };
    let open = open_session(setup_for(TIE, t, &dir.join("run")), Box::new(input), None).unwrap();
    let seen = Mutex::new(Vec::new());
    let outcome = open.run(
        RunMode::Feed,
        &|ev| seen.lock().unwrap().push(ev),
        &AtomicBool::new(false),
    );
    assert_eq!(
        outcome,
        SessionOutcome::Invalid(InvalidReason::Overflow { count: 3 })
    );
    let events = seen.into_inner().unwrap();
    let Some(EngineEvent::Invalid {
        record: RecordStatus::Written(files),
        ..
    }) = events.last()
    else {
        panic!("無効の回を記録したはず: {:?}", events.last());
    };
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(files.json.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(json["invalid_reason"], "受信のあふれ（3 件）");
    assert_eq!(json["overflow_count"], 3);
    assert!(json["result"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}
