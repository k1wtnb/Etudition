//! 窓の大きさ。枠（タイトルバーと縁）を含めた窓全体の大きさで、最小を VGA、起動時を HD にする
//! （REQ-118、人間の決定 2026-12-06「アプリ全体としての画面の最小設定サイズ」「デフォルトはhdサイズとする」）。
//!
//! Tauri の設定（`minWidth`、`width` など）が決めるのは枠の内側の大きさなので、
//! 起動したときに枠の厚みを測り、内側の大きさに直して設定する。
//!
//! Windows 10/11 の窓は、左右と下に、見えない縁（つまんで大きさを変えるための幅）を持つ。
//! Tauri が返す外側の大きさにはこれが入るので、見える窓の大きさに合わせるため差し引く。
//! 見える縁は 1 物理ピクセルとみなす（開発版の 100% の表示で測った値。ほかの倍率は確かめていない）。
//! 正確な値は DWM に聞けば取れるが、`unsafe` を使わない決まりなので使わない。

use tauri::{LogicalSize, Runtime, WebviewWindow};

/// 枠を含めた窓の最小の大きさ（論理ピクセル。VGA）。
pub const OUTER_MIN: (f64, f64) = (640.0, 480.0);
/// 枠を含めた窓の起動時の大きさ（論理ピクセル。HD）。
pub const OUTER_START: (f64, f64) = (1280.0, 720.0);

/// 枠を含めた大きさから、枠の厚み（幅、高さ）を引いて、内側の大きさを返す。
pub fn inner_for(outer: (f64, f64), frame: (f64, f64)) -> (f64, f64) {
    ((outer.0 - frame.0).max(1.0), (outer.1 - frame.1).max(1.0))
}

/// 枠の厚み（外側 − 内側。論理ピクセル）から、見える枠の厚みを返す。
/// Windows では、左右と下にある見えない縁を除く（見える縁は 1 物理ピクセルとみなす）。
pub fn visible_frame(frame: (f64, f64), scale: f64) -> (f64, f64) {
    if cfg!(windows) {
        drop_hidden_borders(frame, scale)
    } else {
        frame
    }
}

/// Windows の見えない縁（左右と下。それぞれ「左右の枠の半分 − 見える縁」）を、枠の厚みから除く。
pub fn drop_hidden_borders(frame: (f64, f64), scale: f64) -> (f64, f64) {
    let border = 1.0 / scale;
    let hidden = (frame.0 / 2.0 - border).max(0.0);
    (frame.0 - 2.0 * hidden, (frame.1 - hidden).max(0.0))
}

/// 窓の枠の厚みを測り、最小と起動時の大きさを、枠を含めた大きさで設定してから窓を出す。
/// 測れなかったときも、窓は出す（設定の内側の大きさのまま）。窓を出せなかったときはエラーを返す。
pub fn fit_outer<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    if let Err(e) = apply(window) {
        eprintln!("窓の大きさを設定できなかった：{e}");
    }
    window.show()
}

fn apply<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    let scale = window.scale_factor()?;
    let outer = window.outer_size()?;
    let inner = window.inner_size()?;
    let frame = visible_frame(
        (
            f64::from(outer.width.saturating_sub(inner.width)) / scale,
            f64::from(outer.height.saturating_sub(inner.height)) / scale,
        ),
        scale,
    );
    let (min_w, min_h) = inner_for(OUTER_MIN, frame);
    let (w, h) = inner_for(OUTER_START, frame);
    window.set_min_size(Some(LogicalSize::new(min_w, min_h)))?;
    window.set_size(LogicalSize::new(w, h))?;
    window.center()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inner_is_outer_minus_frame() {
        assert_eq!(inner_for(OUTER_MIN, (16.0, 39.0)), (624.0, 441.0));
        assert_eq!(inner_for(OUTER_START, (0.0, 0.0)), (1280.0, 720.0));
    }

    #[test]
    fn hidden_borders_are_dropped() {
        // Windows 11、100% の表示で測った値：外側 1280×720、内側 1264×681、見える窓 1266×713
        assert_eq!(drop_hidden_borders((16.0, 39.0), 1.0), (2.0, 32.0));
        assert_eq!(inner_for(OUTER_MIN, (2.0, 32.0)), (638.0, 448.0));
    }

    #[test]
    fn inner_never_below_one() {
        assert_eq!(inner_for((10.0, 10.0), (20.0, 20.0)), (1.0, 1.0));
    }
}
