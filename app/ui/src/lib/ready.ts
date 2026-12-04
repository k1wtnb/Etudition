// 構える間（仕様書 7 章、REQ-113、C6）：画面で数えてから練習を始める。取りやめたら始めない。

/** 構える間の秒数（初版の値。Q-55）。 */
export const READY_SECONDS = 5;

type Timers = {
  setInterval: (f: () => void, ms: number) => unknown;
  clearInterval: (h: never) => void;
};

/**
 * 1 秒ごとに残りの秒数を知らせ、0 になったら done を1回だけ呼ぶ。
 * 数えている間の start は何もしない（クリックと Space の重ね押しで2回始めない）。cancel の後は done を呼ばない。
 */
export class ReadyTimer {
  private handle: unknown = null;
  private left = 0;

  constructor(
    private seconds: number,
    private tick: (left: number) => void,
    private done: () => void,
    private timers: Timers = globalThis as unknown as Timers,
  ) {}

  get running(): boolean {
    return this.handle !== null;
  }

  start(): void {
    if (this.running) return;
    this.left = this.seconds;
    this.tick(this.left);
    this.handle = this.timers.setInterval(() => {
      this.left -= 1;
      if (this.left > 0) {
        this.tick(this.left);
        return;
      }
      this.clear();
      this.done();
    }, 1000);
  }

  cancel(): void {
    this.clear();
  }

  private clear(): void {
    if (this.handle !== null) this.timers.clearInterval(this.handle as never);
    this.handle = null;
  }
}
