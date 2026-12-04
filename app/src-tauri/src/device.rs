//! 機器の状態（仕様書 8-1、C5）と試し弾き（Q-58）。準備の画面が取り直し、練習を始められるかを示す。
//! 始めるときの確かめは、これまでどおり `start_practice` が機器を開いて行う（ここが古くても、そちらの失敗の経路が働く）。

use std::sync::Mutex;

use serde::Serialize;
use tauri::ipc::Channel;
use ts_rs::TS;

use etudition_engine::input::{TrialInput, choose_port};

use crate::practice::AppState;

/// 機器の状態。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct DeviceStatusView {
    /// 練習で使う MIDI 入力の機器の名前。なければ `null`（未検出）。
    pub midi: Option<String>,
    /// 既定の音声の出力先の名前。なければ `null`（未検出）。
    pub audio: Option<String>,
}

/// 入力の機器の名前の一覧と出力先から、状態を作る（練習で使う機器は [`choose_port`] と同じ選び方）。
pub fn status_of(midi_names: &[String], audio: Option<String>) -> DeviceStatusView {
    DeviceStatusView {
        midi: choose_port(midi_names).map(|i| midi_names[i].clone()),
        audio,
    }
}

/// 試し弾きで受けた音。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct TrialNote {
    /// MIDI のノート番号。
    pub note: u8,
}

/// 開いている試し弾きの入力（1 つまで）。開き直すときは、先に古いものを閉じる（同じ機器を 2 つ開かない）。
pub struct TrialSlot<T> {
    open: Mutex<Option<T>>,
}

impl<T> Default for TrialSlot<T> {
    fn default() -> Self {
        TrialSlot {
            open: Mutex::new(None),
        }
    }
}

impl<T> TrialSlot<T> {
    /// 古い入力を閉じてから、`open_new` で開く。開けなければ何も開いていない状態で誤りを返す。
    pub fn start<E>(&self, open_new: impl FnOnce() -> Result<T, E>) -> Result<(), E> {
        let mut g = self
            .open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *g = None;
        *g = Some(open_new()?);
        Ok(())
    }

    /// 閉じる（開いていなければ何もしない）。
    pub fn stop(&self) {
        let mut g = self
            .open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *g = None;
    }

    /// 開いているか。
    pub fn is_open(&self) -> bool {
        self.open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }
}

/// 試し弾きの入力の置き場（`AppState` が持つ）。
pub type Trial = TrialSlot<TrialInput>;

/// 機器の状態（準備の画面が数秒ごとに呼ぶ）。cpal は COM を初期化するので、画面のスレッドでなく別のスレッドで調べる。
#[tauri::command]
pub async fn device_status() -> Result<DeviceStatusView, String> {
    std::thread::spawn(|| {
        status_of(
            &etudition_engine::input::midi_input_names(),
            etudition_engine::click::default_output_name(),
        )
    })
    .join()
    .map_err(|_| "機器の状態を調べられない".to_string())
}

/// 試し弾きを始める：MIDI 入力を開き、押した鍵を `events` で知らせる。
#[tauri::command]
pub fn start_trial(
    events: Channel<TrialNote>,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    // 練習の回が閉じ終わるまでは開かない（同じ入力を二重に開かない）
    crate::practice::while_idle(&state, || {
        state
            .trial
            .start(|| {
                TrialInput::open(move |note| {
                    let _ = events.send(TrialNote { note });
                })
            })
            .map_err(|e| e.to_string())
    })
}

/// 試し弾きを終える（構える間に入るとき、準備の画面を離れるとき）。
#[tauri::command]
pub fn stop_trial(state: tauri::State<'_, AppState>) {
    state.trial.stop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn status_names_the_device_practice_will_use() {
        let names = vec!["USB MIDI 鍵盤".to_string(), "別の機器".to_string()];
        assert_eq!(
            status_of(&names, Some("スピーカー".into())),
            DeviceStatusView {
                midi: Some("USB MIDI 鍵盤".into()),
                audio: Some("スピーカー".into())
            }
        );
        assert_eq!(
            status_of(&[], None),
            DeviceStatusView {
                midi: None,
                audio: None
            }
        );
    }

    /// 閉じた数を数える偽の入力。
    struct Fake(Arc<AtomicUsize>);
    impl Drop for Fake {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn trial_closes_the_old_input_before_opening_and_on_stop() {
        let closed = Arc::new(AtomicUsize::new(0));
        let slot = TrialSlot::<Fake>::default();
        assert!(!slot.is_open());
        slot.start(|| Ok::<_, ()>(Fake(Arc::clone(&closed))))
            .unwrap();
        assert!(slot.is_open());
        // 開き直し：新しいものを開く時点で、古いものはもう閉じている
        let c = Arc::clone(&closed);
        slot.start(|| {
            assert_eq!(c.load(Ordering::SeqCst), 1, "古い入力を先に閉じる");
            Ok::<_, ()>(Fake(Arc::clone(&c)))
        })
        .unwrap();
        slot.stop();
        assert_eq!(closed.load(Ordering::SeqCst), 2);
        assert!(!slot.is_open());
        slot.stop();
        assert_eq!(
            closed.load(Ordering::SeqCst),
            2,
            "2 回目の stop は何もしない"
        );
    }

    #[test]
    fn trial_that_cannot_open_leaves_nothing_open() {
        let closed = Arc::new(AtomicUsize::new(0));
        let slot = TrialSlot::<Fake>::default();
        slot.start(|| Ok::<_, ()>(Fake(Arc::clone(&closed))))
            .unwrap();
        assert_eq!(slot.start(|| Err::<Fake, _>("未検出")), Err("未検出"));
        assert!(!slot.is_open());
        assert_eq!(closed.load(Ordering::SeqCst), 1);
    }
}
