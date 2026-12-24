import type { StudioStore } from '../state/store';

export class StitchSimulator {
  private readonly store: StudioStore;
  private rafId: number | null = null;
  private lastTs = 0;
  private accumulator = 0;

  constructor(store: StudioStore) {
    this.store = store;
  }

  play(): void {
    const total = this.store.plan.stitches.length;
    if (total === 0) {
      this.store.showToast('Add or open a design before running the stitch-out simulator.', 'info');
      return;
    }
    if (
      this.store.overlay.simStitchLimit === null ||
      this.store.overlay.simStitchLimit >= total
    ) {
      this.store.overlay.simStitchLimit = 0;
    }
    this.store.overlay.simPlaying = true;
    this.lastTs = performance.now();
    this.accumulator = 0;
    this.store.emit({
      docChanged: false,
      overlayChanged: true,
      uiChanged: true,
      fitHoopRequested: false,
    });
    this.scheduleFrame();
  }

  pause(): void {
    if (this.rafId !== null) {
      window.cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    if (this.store.overlay.simPlaying) {
      this.store.overlay.simPlaying = false;
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: true,
        fitHoopRequested: false,
      });
    }
  }

  toggle(): void {
    if (this.store.overlay.simPlaying) {
      this.pause();
    } else {
      this.play();
    }
  }

  seek(stitchIndex: number): void {
    const total = this.store.plan.stitches.length;
    const clamped = Math.max(0, Math.min(total, Math.round(stitchIndex)));
    this.store.overlay.simStitchLimit = clamped >= total && !this.store.overlay.simPlaying ? null : clamped;
    this.store.emit({
      docChanged: false,
      overlayChanged: true,
      uiChanged: true,
      fitHoopRequested: false,
    });
  }

  resetFull(): void {
    this.pause();
    this.store.overlay.simStitchLimit = null;
    this.store.emit({
      docChanged: false,
      overlayChanged: true,
      uiChanged: true,
      fitHoopRequested: false,
    });
  }

  jumpColorStop(delta: -1 | 1): void {
    const stops = this.store.plan.color_stops;
    const total = this.store.plan.stitches.length;
    if (stops.length === 0 || total === 0) return;

    const current = this.store.overlay.simStitchLimit ?? total;
    if (delta > 0) {
      const next = stops.find((s) => s.start_stitch > current + 1);
      if (next) {
        this.seek(next.start_stitch);
      } else {
        this.seek(total);
      }
    } else {
      let prev = stops[0];
      for (const stop of stops) {
        if (stop.start_stitch < current - 1) {
          prev = stop;
        }
      }
      this.seek(prev.start_stitch);
    }
  }

  jumpToStopIndex(stopIndex: number): void {
    const stop = this.store.plan.color_stops[stopIndex];
    if (!stop) return;
    this.pause();
    this.store.overlay.simStitchLimit = stop.end_stitch;
    this.store.emit({
      docChanged: false,
      overlayChanged: true,
      uiChanged: true,
      fitHoopRequested: false,
    });
  }

  setSpeed(spm: 600 | 800 | 1000 | 1200): void {
    this.store.simSpeedSpm = spm;
    this.store.emit({
      docChanged: false,
      overlayChanged: false,
      uiChanged: true,
      fitHoopRequested: false,
    });
  }

  dispose(): void {
    this.pause();
  }

  private scheduleFrame(): void {
    if (this.rafId !== null) return;
    this.rafId = window.requestAnimationFrame((ts) => {
      this.rafId = null;
      if (!this.store.overlay.simPlaying) return;
      const total = this.store.plan.stitches.length;
      if (total === 0) {
        this.pause();
        return;
      }

      const dtSec = Math.min(0.1, Math.max(0, (ts - this.lastTs) / 1000));
      this.lastTs = ts;
      // Visual cadence: 4x real-time machine SPM so 800 SPM runs at ~53 stitches/sec
      // while remaining directly proportional to the selected 600/800/1000/1200 SPM speed.
      const stitchesPerSec = (this.store.simSpeedSpm / 60) * 4;
      this.accumulator += dtSec * stitchesPerSec;
      const step = Math.floor(this.accumulator);

      if (step > 0) {
        this.accumulator -= step;
        const nextLimit = Math.min(total, (this.store.overlay.simStitchLimit ?? 0) + step);
        this.store.overlay.simStitchLimit = nextLimit;
        if (nextLimit >= total) {
          this.store.overlay.simPlaying = false;
          this.store.overlay.simStitchLimit = null;
          this.store.emit({
            docChanged: false,
            overlayChanged: true,
            uiChanged: true,
            fitHoopRequested: false,
          });
          return;
        }
        this.store.emit({
          docChanged: false,
          overlayChanged: true,
          uiChanged: true,
          fitHoopRequested: false,
        });
      }

      this.scheduleFrame();
    });
  }
}
