//! 人の弾き方をまねた演奏で、採点が正しい音を誤りとしないか（誤検出）、入れた誤りを見逃さないかを数える
//! （1b の Q-30 の下調べ。人間が弾いた確かめの代わりにはならない）。
//!
//! 楽譜どおりの演奏に、ミリ秒で決めたずれ（テンポによらない）を乱数で足す。乱数の種は固定で、毎回同じ表が出る。
//! ずれの大きさは仮の値で、人の演奏を測ったものではない。
//!
//! 試験曲は公開のリポジトリに置かない（PROC-004）。`local_pieces` と同じく、曲のフォルダを環境変数で渡す。
//!
//! ```text
//! ETUDITION_LOCAL_PIECES="<フォルダ1>;<フォルダ2>" cargo test --release -p etudition-cli --test human_like -- --ignored --nocapture
//! ```

use std::path::{Path, PathBuf};

use etudition_core::expand::{SoundingNote, check_playable, expand};
use etudition_core::meter::Meter;
use etudition_core::perf::{PerfEvent, PerfKind};
use etudition_core::quarters::Quarters;
use etudition_core::rules::{Rules, rules_v1};
use etudition_core::score::read_score;
use etudition_core::scoring::{
    DurationResult, EndKind, PitchResult, RunInput, RunResult, decide_end, score_run,
};
use etudition_core::timing::{Tempo, Timing, position_to_ns, span_to_ns};

const MS: i64 = 1_000_000;
const RUNS: u64 = 100;

/// ずれの大きさ（ms）。
#[derive(Clone, Copy)]
struct Feel {
    /// 同時の音（両手を合わせて）の、最初と最後の打鍵の差（組ごとに、最小〜最大から選ぶ）。
    spread: (i64, i64),
    /// 同時の音の組ごとの早弾き・遅弾きの最大（前後）。
    jitter: i64,
    /// 音の長さを楽譜の何 % で弾くか（最小、最大）。
    length: (i64, i64),
}

/// 種から決まる乱数（splitmix64）。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// `lo` 以上 `hi` 以下。
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + i64::try_from(self.next() % (hi - lo + 1).unsigned_abs()).unwrap()
    }
}

/// 演奏の1音。
#[derive(Clone, Copy)]
struct Played {
    note: u8,
    on: i64,
    off: i64,
}

/// お手本を、ずれを足して弾く。`played[i]` はお手本の `i` 番目の音。
fn play(refs: &[SoundingNote], t: &Timing, feel: Feel, rng: &mut Rng) -> Vec<Played> {
    let mut out: Vec<Played> = Vec::with_capacity(refs.len());
    let mut i = 0;
    while i < refs.len() {
        let size = refs[i..]
            .iter()
            .take_while(|r| r.start == refs[i].start)
            .count();
        let base =
            position_to_ns(t, refs[i].start) + rng.range(-feel.jitter * MS, feel.jitter * MS);
        // 組の最初と最後の差がちょうど spread になるようにし、間の音は一様にばらす。順は乱数で決める
        let spread = rng.range(feel.spread.0 * MS, feel.spread.1 * MS);
        let mut delays: Vec<i64> = (0..size)
            .map(|k| match k {
                0 => 0,
                1 => spread,
                _ => rng.range(0, spread),
            })
            .collect();
        for k in (1..size).rev() {
            let other = usize::try_from(rng.range(0, i64::try_from(k).unwrap())).unwrap();
            delays.swap(k, other);
        }
        for (r, delay) in refs[i..i + size].iter().zip(delays) {
            let on = base + delay;
            let len =
                span_to_ns(&t.tempo, r.duration) / 100 * rng.range(feel.length.0, feel.length.1);
            out.push(Played {
                note: u8::try_from(r.pitch).unwrap(),
                on,
                off: on + len,
            });
        }
        i += size;
    }
    // 同じ鍵は、次に押す前に離す（鍵は1つしかない）
    for a in 0..out.len() {
        if let Some(next) = out[a + 1..].iter().find(|b| b.note == out[a].note) {
            out[a].off = out[a].off.min(next.on - 10 * MS);
        }
    }
    out
}

fn score(refs: &[SoundingNote], timing: Timing, rules: &Rules, played: &[Played]) -> RunResult {
    let mut events = Vec::with_capacity(played.len() * 2);
    for p in played {
        for (t_ns, kind) in [(p.on, PerfKind::On), (p.off, PerfKind::Off)] {
            events.push(PerfEvent {
                t_ns,
                kind,
                note: p.note,
                velocity: 100,
            });
        }
    }
    events.sort_by_key(|e| (e.t_ns, e.kind == PerfKind::On));
    let input = RunInput {
        reference: refs,
        timing,
        events: &events,
        rules,
    };
    let end = decide_end(&input, i64::MAX).expect("回が終わるはず");
    assert_eq!(
        end.kind,
        EndKind::Normal,
        "最後まで弾いたので正常に終わるはず"
    );
    score_run(&input, end)
}

/// 音程と長さの誤りの数（合否に使う2項目）。
fn errors(r: &RunResult) -> (u32, u32, u32) {
    let i = r.items.expect("正常に終わった回には点数がある");
    (i.pitch.errors, i.duration.errors, i.timing.errors)
}

/// 誤りを4つ入れて弾き、印が付かなかった数を返す（違う音高2つ、抜け1つ、短すぎる音1つ）。
fn missed_errors(refs: &[SoundingNote], t: Timing, rules: &Rules, feel: Feel, seed: u64) -> usize {
    let mut rng = Rng(seed);
    let mut played = play(refs, &t, feel, &mut rng);
    // 最後の組は回の終わりを決めるので、誤りを入れない
    let last = refs.iter().map(|r| r.start).max().unwrap();
    let candidates = i64::try_from(refs.iter().filter(|r| r.start < last).count()).unwrap();
    let mut at: Vec<usize> = Vec::new();
    while at.len() < 4 {
        let k = usize::try_from(rng.range(0, candidates - 1)).unwrap();
        if !at.contains(&k) && !refs[k].is_grace {
            at.push(k);
        }
    }
    for &k in &at[..2] {
        // 同時に鳴る音とぶつからない、いちばん近い上の鍵
        let taken = |n: u8| {
            refs.iter()
                .any(|r| r.start == refs[k].start && r.pitch == i32::from(n))
        };
        let mut n = played[k].note + 1;
        while taken(n) {
            n += 1;
        }
        played[k].note = n;
    }
    let short = at[3];
    played[short].off = played[short].on + span_to_ns(&t.tempo, refs[short].duration) * 3 / 10;
    let dropped = at[2];
    played.remove(dropped);

    let result = score(refs, t, rules, &played);
    at[..3]
        .iter()
        .filter(|&&k| result.notes[k].pitch == PitchResult::Correct)
        .count()
        + usize::from(
            result.notes[short].pitch == PitchResult::Correct
                && result.notes[short].duration != DurationResult::Short,
        )
}

fn one_score(dir: &Path) -> PathBuf {
    let found: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} を開けない: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "mxl" || x == "musicxml"))
        .collect();
    assert_eq!(found.len(), 1, "{} に楽譜が1つだけあるはず", dir.display());
    found.into_iter().next().unwrap()
}

fn check_piece(dir: &Path) {
    let loaded = read_score(&std::fs::read(one_score(dir)).unwrap()).expect("楽譜を読めない");
    let e = expand(&loaded.score);
    check_playable(&e).expect("採点に使えない楽譜");
    let refs = &e.sounding;
    let meter = Meter::of(&loaded.score);
    // 楽譜にテンポがなければ ♩＝60（Q-29）
    let tempo = loaded
        .score
        .marked_tempo
        .unwrap_or_else(|| Tempo::new(60, 1).unwrap());
    let timing = Timing {
        tempo,
        origin_ns: span_to_ns(&tempo, meter.measure()),
    };
    let limit = refs.len() * 2 / 100;
    println!(
        "\n## {}\nお手本 {} 音、四分音符 = {}/{}、誤検出の上限（2%）{limit}",
        dir.file_name().unwrap().to_string_lossy(),
        refs.len(),
        tempo.num(),
        tempo.den(),
    );
    // 今の規則（1/8 拍）と、和音の幅だけを 1/4 拍にした場合
    for eighths in [1, 2] {
        let rules = Rules {
            chord_spread: Quarters::new(eighths, 8),
            ..rules_v1(meter.beat())
        };
        table(refs, timing, &rules, limit);
    }
}

fn table(refs: &[SoundingNote], timing: Timing, rules: &Rules, limit: usize) {
    println!(
        "\n和音の幅 {}/{} 拍（{} ms）\n",
        rules.chord_spread.num(),
        rules.chord_spread.den(),
        span_to_ns(&timing.tempo, rules.chord_spread) / MS,
    );
    println!(
        "| 和音のずれ | 早遅 | 長さ | 音程 中央/最大 | 長さ 中央/最大 | タイミング 中央 | 上限を超えた回 | 不合格 | 見逃し/入れた誤り |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");

    let steady = |spread| Feel {
        spread: (spread, spread),
        jitter: 0,
        length: (100, 100),
    };
    let human = |spread, jitter| Feel {
        spread: (0, spread),
        jitter,
        length: (70, 110),
    };
    let feels = [
        steady(0),
        steady(20),
        steady(40),
        steady(50),
        steady(60),
        steady(80),
        steady(100),
        human(30, 30),
        human(50, 30),
        human(60, 30),
        human(80, 30),
        human(80, 50),
    ];
    for feel in feels {
        let (mut pitch, mut length, mut time) = (Vec::new(), Vec::new(), Vec::new());
        let (mut over, mut failed, mut missed) = (0, 0, 0);
        for seed in 0..RUNS {
            let played = play(refs, &timing, feel, &mut Rng(seed));
            let r = score(refs, timing, rules, &played);
            let (p, d, t) = errors(&r);
            over += u32::from((p + d) as usize > limit);
            failed += u32::from(r.passed == Some(false));
            pitch.push(p);
            length.push(d);
            time.push(t);
            missed += missed_errors(refs, timing, rules, feel, seed);
        }
        for v in [&mut pitch, &mut length, &mut time] {
            v.sort_unstable();
        }
        let mid = pitch.len() / 2;
        println!(
            "| {}〜{} ms | ±{} ms | {}〜{}% | {}/{} | {}/{} | {} | {over}/{RUNS} | {failed}/{RUNS} | {missed}/{} |",
            feel.spread.0,
            feel.spread.1,
            feel.jitter,
            feel.length.0,
            feel.length.1,
            pitch[mid],
            pitch[pitch.len() - 1],
            length[mid],
            length[length.len() - 1],
            time[mid],
            RUNS * 4,
        );
        if feel.spread.1 == 0 && feel.jitter == 0 {
            // 道具そのものの確かめ：ずれがなければ誤り 0 で、入れた誤りは全部見つかる
            assert_eq!((pitch[pitch.len() - 1], length[length.len() - 1]), (0, 0));
            assert_eq!(missed, 0);
        }
    }
}

#[test]
#[ignore = "手元の試験曲のフォルダが要る（ETUDITION_LOCAL_PIECES）"]
fn human_like_playing_is_scored() {
    let dirs = std::env::var_os("ETUDITION_LOCAL_PIECES")
        .expect("環境変数 ETUDITION_LOCAL_PIECES に、曲のフォルダを渡す");
    for d in std::env::split_paths(&dirs).filter(|p| !p.as_os_str().is_empty()) {
        check_piece(&d);
    }
}
