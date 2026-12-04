//! 最近の曲（仕様書 8-1、REQ-111、C4）。読み込みに成功した楽譜を、アプリのデータのフォルダの `recent.json` に、
//! 新しい順で [`RECENT_MAX`] 件まで記録する。練習のテンポは記録しない（B06）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use ts_rs::TS;

use crate::practice::AppState;

/// 曲の選択の画面に示す件数（初版の仮の値。Q-56）。
pub const RECENT_MAX: usize = 5;

const FILE: &str = "recent.json";

/// 最近の曲の1つ。画面が、読み込みに成功したときに渡す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct RecentEntry {
    /// 楽譜のファイルのパス。
    pub path: String,
    /// 曲の名前。
    pub title: String,
    /// 拍子（例：`4/4`）。
    pub time_signature: String,
    /// 小節の数。
    pub measures: u32,
    /// 楽譜のテンポの表示（例：`♩ = 100`）。なければ `null`。
    pub tempo: Option<String>,
    /// 開いた日時（1970 年からの秒）。
    #[ts(type = "number")]
    pub opened_at: u64,
}

/// 画面に渡す最近の曲。ファイルが今もあるかを添える。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct RecentView {
    pub entry: RecentEntry,
    /// ファイルが見つかるか（見つからなければ、画面は「見つかりません」と示す）。
    pub exists: bool,
}

/// 一覧の先頭に足す。同じパスの古い行は消し、[`RECENT_MAX`] 件までにする。
pub fn push(list: Vec<RecentEntry>, entry: RecentEntry) -> Vec<RecentEntry> {
    let path = entry.path.clone();
    let mut out = vec![entry];
    out.extend(list.into_iter().filter(|e| e.path != path));
    out.truncate(RECENT_MAX);
    out
}

/// `recent.json` を読む。ない・壊れているときは空とみなす（起動を止めない）。
pub fn read(dir: &Path) -> Vec<RecentEntry> {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<RecentEntry>>(&b).ok())
        .map(|mut v| {
            v.truncate(RECENT_MAX);
            v
        })
        .unwrap_or_default()
}

/// `recent.json` を書く（一時ファイルに書いてから名前を変える。書きかけを残さない）。
pub fn write(dir: &Path, list: &[RecentEntry]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    let json = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join(FILE)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

fn dir_of<R: Runtime>(app: &AppHandle<R>, state: &AppState) -> Result<PathBuf, String> {
    state.record_root_or(|| app.path().app_data_dir().map_err(|e| e.to_string()))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 最近の曲（新しい順）。
#[tauri::command]
pub fn recent_scores<R: Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<RecentView>, String> {
    let dir = dir_of(&app, &state)?;
    Ok(read(&dir)
        .into_iter()
        .map(|entry| RecentView {
            exists: Path::new(&entry.path).is_file(),
            entry,
        })
        .collect())
}

/// 読み込みに成功した楽譜を記録する（開いた日時はここで付ける）。
#[tauri::command]
pub fn remember_score<R: Runtime>(
    mut entry: RecentEntry,
    app: AppHandle<R>,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let dir = dir_of(&app, &state)?;
    entry.opened_at = now();
    write(&dir, &push(read(&dir), entry))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(path: &str) -> RecentEntry {
        RecentEntry {
            path: path.into(),
            title: format!("曲 {path}"),
            time_signature: "4/4".into(),
            measures: 16,
            tempo: None,
            opened_at: 0,
        }
    }

    #[test]
    fn newest_first_without_duplicates_up_to_the_limit() {
        let mut list = Vec::new();
        for p in ["a", "b", "c", "d", "e", "f"] {
            list = push(list, e(p));
        }
        let paths: Vec<&str> = list.iter().map(|x| x.path.as_str()).collect();
        assert_eq!(paths, ["f", "e", "d", "c", "b"]);
        let list = push(list, e("c"));
        let paths: Vec<&str> = list.iter().map(|x| x.path.as_str()).collect();
        assert_eq!(paths, ["c", "f", "e", "d", "b"]);
    }

    #[test]
    fn written_list_reads_back_and_broken_file_is_empty() {
        let dir = std::env::temp_dir().join(format!("etudition-recent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read(&dir).is_empty(), "ないときは空");
        let list = push(push(Vec::new(), e("日本語/曲.mxl")), e("b"));
        write(&dir, &list).unwrap();
        assert_eq!(read(&dir), list);
        assert!(!dir.join("recent.json.tmp").exists(), "書きかけを残さない");
        std::fs::write(dir.join(FILE), b"{ broken").unwrap();
        assert!(read(&dir).is_empty(), "壊れていれば空");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
