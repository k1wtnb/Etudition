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
use etudition_core::perf::{PerfEvent, PerfKind, PlayedNote};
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
    out
}

/// 同じ鍵を、次に押す前に離す（鍵は1つしかない）。実際に押した順で見る。
/// ずれを足した結果、同じ鍵を離す間もなく押すことになったら、弾けない演奏なので `false`。
fn release_before_next(played: &mut [Played]) -> bool {
    played.sort_by_key(|p| p.on);
    for a in 0..played.len() {
        if let Some(next) = played[a + 1..].iter().find(|b| b.note == played[a].note) {
            played[a].off = played[a].off.min(next.on - 10 * MS);
        }
    }
    played.iter().all(|p| p.off > p.on)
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

/// 音程が正しくないか、長さが短い・長いとされた、お手本の音の数。
fn wrong_notes(r: &RunResult) -> usize {
    r.notes
        .iter()
        .filter(|n| {
            n.pitch != PitchResult::Correct
                || matches!(n.duration, DurationResult::Short | DurationResult::Long)
        })
        .count()
}

/// 誤りを4つ入れて弾き（違う音高2つ、抜け1つ、短すぎる音1つ）、入れた種類どおりに見つからなかった数を返す。
/// 弾けない演奏になったら `None`。
fn missed_errors(
    refs: &[SoundingNote],
    t: Timing,
    rules: &Rules,
    feel: Feel,
    seed: u64,
) -> Option<usize> {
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
        // 前後 1 秒に押さない、いちばん近い上の鍵
        let on = played[k].on;
        let near = |n: u8| {
            played
                .iter()
                .any(|p| p.note == n && (p.on - on).abs() < 1000 * MS)
        };
        let n = (played[k].note + 1..).find(|&n| !near(n)).unwrap();
        played[k].note = n;
    }
    let wrong = [played[at[0]], played[at[1]]];
    let (dropped, short) = (at[2], at[3]);
    played[short].off = played[short].on + span_to_ns(&t.tempo, refs[short].duration) * 3 / 10;
    let short = played[short];
    played.remove(dropped);
    if !release_before_next(&mut played) {
        return None;
    }

    let r = score(refs, t, rules, &played);
    let same = |p: &PlayedNote, q: &Played| p.note == q.note && p.on_ns == q.on;
    // 違う音高：弾いた音が、違う音高の組か、余分な音になる
    let wrong_missed = wrong
        .iter()
        .filter(|q| {
            let paired = r.notes.iter().any(|n| {
                n.pitch == PitchResult::WrongPitch && n.played.is_some_and(|p| same(&p, q))
            });
            !paired && !r.extras.iter().any(|p| same(p, q))
        })
        .count();
    // 抜け：抜いた音そのものが、抜けとされる
    let drop_missed = r.notes[dropped].pitch != PitchResult::Missed;
    // 短すぎる音：弾いた音が、短いとされる
    let short_missed = !r
        .notes
        .iter()
        .any(|n| n.duration == DurationResult::Short && n.played.is_some_and(|p| same(&p, &short)));
    Some(wrong_missed + usize::from(drop_missed) + usize::from(short_missed))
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
        "| 和音のずれ | 早遅 | 長さ | 誤検出の音 中央/最大 | 2% を超えた回 | タイミングの誤り 中央 | 不合格 | 見逃し/入れた誤り |"
    );
    println!("|---|---|---|---|---|---|---|---|");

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
        let (mut wrong, mut time) = (Vec::new(), Vec::new());
        let (mut over, mut failed, mut missed, mut inserted) = (0, 0, 0, 0);
        for seed in 0..RUNS {
            let mut played = play(refs, &timing, feel, &mut Rng(seed));
            if release_before_next(&mut played) {
                let r = score(refs, timing, rules, &played);
                let n = wrong_notes(&r);
                over += u32::from(n > limit);
                failed += u32::from(r.passed == Some(false));
                wrong.push(n);
                time.push(
                    r.items
                        .expect("正常に終わった回には点数がある")
                        .timing
                        .errors,
                );
            }
            if let Some(n) = missed_errors(refs, timing, rules, feel, seed) {
                missed += n;
                inserted += 4;
            }
        }
        let runs = wrong.len();
        assert!(runs > 0, "弾ける演奏が1つもない");
        wrong.sort_unstable();
        time.sort_unstable();
        println!(
            "| {}〜{} ms | ±{} ms | {}〜{}% | {}/{} | {over}/{runs} | {} | {failed}/{runs} | {missed}/{inserted} |",
            feel.spread.0,
            feel.spread.1,
            feel.jitter,
            feel.length.0,
            feel.length.1,
            wrong[runs / 2],
            wrong[runs - 1],
            time[runs / 2],
        );
        if feel.spread.1 == 0 && feel.jitter == 0 {
            // 道具そのものの確かめ：ずれがなければ誤検出 0
            assert_eq!(wrong[runs - 1], 0);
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
