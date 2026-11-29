//! AC-02：保存した MuseScore の試験曲で、展開後の音の列（音高と拍の位置）が、同じ曲の MIDI の音の列と一致する。
//!
//! 試験曲は権利が残るため公開のリポジトリに置かない（PROC-004）。手元の曲のフォルダを環境変数で渡す。
//! 各フォルダに MusicXML（`.mxl` か `.musicxml`）と MIDI（`.mid`）を1つずつ置く。
//!
//! ```text
//! ETUDITION_LOCAL_PIECES="<フォルダ1>;<フォルダ2>" cargo test -p etudition-cli --test local_pieces -- --ignored
//! ```
//!
//! 区切りは OS のパスの区切り（Windows は `;`、Linux は `:`）。ふだんの `cargo test` では動かない（`#[ignore]`）。
//! `--ignored` を付けて環境変数がないときは失敗する（黙って通らないように）。
//!
//! MIDI が繰り返しを展開した並びであることは、展開後の全部の音と一致することで確かめる（15-4）。
//! 比べるのは音高と始まりの拍の位置だけ。音の長さは比べない（MuseScore の書き出しは長さを少し縮める）。

use std::path::{Path, PathBuf};

use etudition_core::expand::{check_playable, expand};
use etudition_core::quarters::Quarters;
use etudition_core::score::read_score;

const VAR: &str = "ETUDITION_LOCAL_PIECES";

/// フォルダの中で、拡張子が `exts` のどれかのファイルを1つだけ選ぶ。
fn one_file(dir: &Path, exts: &[&str]) -> PathBuf {
    let found: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} を開けない: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| exts.iter().any(|e| x.eq_ignore_ascii_case(e)))
        })
        .collect();
    assert_eq!(
        found.len(),
        1,
        "{} に {exts:?} のファイルが1つだけあるはず: {found:?}",
        dir.display()
    );
    found.into_iter().next().unwrap()
}

/// MIDI の Note On（ベロシティ 0 は除く）を（拍の位置, 音高）の並びにする。全トラック・全チャンネル。
fn midi_onsets(bytes: &[u8]) -> Vec<(Quarters, i32)> {
    let smf = midly::Smf::parse(bytes).expect("MIDI を読めない");
    let ppq = match smf.header.timing {
        midly::Timing::Metrical(t) => i64::from(t.as_int()),
        midly::Timing::Timecode(..) => panic!("SMPTE の時間の MIDI は扱わない"),
    };
    let mut out = Vec::new();
    for track in &smf.tracks {
        let mut tick: i64 = 0;
        for ev in track {
            tick += i64::from(ev.delta.as_int());
            if let midly::TrackEventKind::Midi {
                message: midly::MidiMessage::NoteOn { key, vel },
                ..
            } = ev.kind
                && vel.as_int() > 0
            {
                out.push((Quarters::new(tick, ppq), i32::from(key.as_int())));
            }
        }
    }
    out.sort();
    out
}

fn check_piece(dir: &Path) {
    let xml_path = one_file(dir, &["mxl", "musicxml"]);
    let mid_path = one_file(dir, &["mid"]);
    let loaded = read_score(&std::fs::read(&xml_path).unwrap()).expect("楽譜を読めない");
    let e = expand(&loaded.score);
    check_playable(&e).unwrap_or_else(|issues| {
        panic!(
            "{}：採点に使えない楽譜: {issues:?}",
            xml_path.display()
        )
    });
    let mut score: Vec<(Quarters, i32)> = e.sounding.iter().map(|n| (n.start, n.pitch)).collect();
    score.sort();
    let midi = midi_onsets(&std::fs::read(&mid_path).unwrap());

    let only_score: Vec<_> = score.iter().filter(|x| !midi.contains(x)).take(5).collect();
    let only_midi: Vec<_> = midi.iter().filter(|x| !score.contains(x)).take(5).collect();
    assert_eq!(
        score,
        midi,
        "{}：音の列が一致しない（楽譜 {} 音、MIDI {} 音。楽譜だけ：{only_score:?}、MIDI だけ：{only_midi:?}）",
        dir.display(),
        score.len(),
        midi.len()
    );
    println!(
        "{}：一致（展開後 {} 小節、{} 音）",
        dir.display(),
        e.measures.len(),
        score.len()
    );
}

#[test]
#[ignore = "手元の試験曲のフォルダが要る（ETUDITION_LOCAL_PIECES）"]
fn local_pieces_match_their_midi() {
    let dirs = std::env::var_os(VAR)
        .unwrap_or_else(|| panic!("環境変数 {VAR} に、曲のフォルダを渡す"));
    let dirs: Vec<PathBuf> = std::env::split_paths(&dirs)
        .filter(|p| !p.as_os_str().is_empty())
        .collect();
    assert!(!dirs.is_empty(), "{VAR} に曲のフォルダがない");
    for d in &dirs {
        check_piece(d);
    }
}
