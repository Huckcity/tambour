import type { CanvasRendererApi, ViewMode } from '../types';
import type { StudioStore } from '../state/store';
import { formatNumber } from '../state/utils';
import type { StitchSimulator } from '../tools/simulator';
import { ICONS } from './icons';

export interface StageHudController {
  update(): void;
}

const VIEW_MODES: Array<{ id: ViewMode; label: string }> = [
  { id: 'realistic', label: '3D Thread' },
  { id: 'wireframe', label: 'Wireframe' },
  { id: 'density', label: 'Density Heatmap' },
  { id: 'jumps', label: 'Jumps & Trims' },
];

export function mountStageHud(
  stageEl: HTMLElement,
  canvas: HTMLCanvasElement,
  renderer: CanvasRendererApi,
  store: StudioStore,
  simulator: StitchSimulator,
): StageHudController {
  const topLeft = document.createElement('div');
  topLeft.className = 'stage-hud-top-left';
  topLeft.innerHTML = `
    <div class="hud-pill-group" role="group" aria-label="View mode">
      ${VIEW_MODES.map(
        (m) => `<button type="button" class="hud-pill-btn" data-view-mode="${m.id}">${m.label}</button>`,
      ).join('')}
    </div>
    <div class="hud-pill-group" role="group" aria-label="Canvas overlays">
      <button type="button" class="hud-toggle-btn" data-overlay="showGrid">Grid</button>
      <button type="button" class="hud-toggle-btn" data-overlay="showRulers">Rulers</button>
      <button type="button" class="hud-toggle-btn" data-overlay="showHoop">Hoop</button>
      <button type="button" class="hud-toggle-btn" data-overlay="showNodes">Nodes</button>
    </div>
  `;

  const topRight = document.createElement('div');
  topRight.className = 'stage-hud-top-right';
  topRight.innerHTML = `
    <div class="coord-readout" id="stage-coord-readout">X 0.0 · Y 0.0 mm</div>
    <div class="hud-pill-group" role="group" aria-label="Zoom controls">
      <button type="button" class="hud-pill-btn" id="hud-zoom-out" title="Zoom out (-)" aria-label="Zoom out">−</button>
      <button type="button" class="hud-pill-btn zoom-label" id="hud-zoom-fit" title="Fit to hoop (0)">100%</button>
      <button type="button" class="hud-pill-btn" id="hud-zoom-in" title="Zoom in (+)" aria-label="Zoom in">+</button>
    </div>
  `;

  const simBar = document.createElement('div');
  simBar.className = 'simulator-bar';
  simBar.setAttribute('aria-label', 'Animated needle stitch-out simulator');
  simBar.innerHTML = `
    <div class="sim-controls">
      <button type="button" class="btn btn-primary btn-icon btn-sm" id="sim-play-btn" title="Play or pause stitch-out (Space)" aria-label="Play stitch-out">
        ${ICONS.play}
      </button>
      <button type="button" class="btn btn-icon btn-sm" id="sim-prev-stop" title="Previous color stop" aria-label="Previous color stop">
        ${ICONS.prevStop}
      </button>
      <button type="button" class="btn btn-icon btn-sm" id="sim-next-stop" title="Next color stop" aria-label="Next color stop">
        ${ICONS.nextStop}
      </button>
    </div>
    <div class="sim-scrubber-wrap">
      <input
        id="sim-scrubber"
        class="sim-range"
        type="range"
        min="0"
        max="0"
        value="0"
        aria-label="Stitch playback position"
      />
    </div>
    <div class="sim-spool" id="sim-spool">
      <span class="spool-dot spool-dot--sm" id="sim-spool-dot"></span>
      <span class="sim-spool-label" id="sim-spool-label">Ready</span>
    </div>
    <span class="sim-counter" id="sim-counter">0 / 0</span>
    <select id="sim-speed" class="sim-speed-select" aria-label="Machine speed in stitches per minute">
      <option value="600">600 SPM</option>
      <option value="800" selected>800 SPM</option>
      <option value="1000">1000 SPM</option>
      <option value="1200">1200 SPM</option>
    </select>
    <button type="button" class="btn btn-xs" id="sim-reset" hidden title="Show full design">Full</button>
  `;

  stageEl.append(topLeft, topRight, simBar);

  topLeft.addEventListener('click', (e) => {
    const modeBtn = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-view-mode]');
    if (modeBtn) {
      store.setViewMode(modeBtn.dataset.viewMode as ViewMode);
      return;
    }
    const togBtn = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-overlay]');
    if (togBtn) {
      store.toggleOverlayFlag(
        togBtn.dataset.overlay as 'showGrid' | 'showRulers' | 'showHoop' | 'showNodes',
      );
    }
  });

  topRight.querySelector('#hud-zoom-out')!.addEventListener('click', () => {
    const r = canvas.getBoundingClientRect();
    renderer.zoomAt(r.width * 0.5, r.height * 0.5, 1 / 1.25);
    store.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  });
  topRight.querySelector('#hud-zoom-in')!.addEventListener('click', () => {
    const r = canvas.getBoundingClientRect();
    renderer.zoomAt(r.width * 0.5, r.height * 0.5, 1.25);
    store.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  });
  topRight.querySelector('#hud-zoom-fit')!.addEventListener('click', () => {
    renderer.fitToHoop(store.doc.hoop, 44);
    store.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  });

  const playBtn = simBar.querySelector<HTMLButtonElement>('#sim-play-btn')!;
  const scrubber = simBar.querySelector<HTMLInputElement>('#sim-scrubber')!;
  const spoolDot = simBar.querySelector<HTMLElement>('#sim-spool-dot')!;
  const spoolLabel = simBar.querySelector<HTMLElement>('#sim-spool-label')!;
  const counterEl = simBar.querySelector<HTMLElement>('#sim-counter')!;
  const speedSelect = simBar.querySelector<HTMLSelectElement>('#sim-speed')!;
  const resetBtn = simBar.querySelector<HTMLButtonElement>('#sim-reset')!;
  const zoomLabel = topRight.querySelector<HTMLButtonElement>('#hud-zoom-fit')!;

  playBtn.addEventListener('click', () => simulator.toggle());
  simBar.querySelector('#sim-prev-stop')!.addEventListener('click', () => simulator.jumpColorStop(-1));
  simBar.querySelector('#sim-next-stop')!.addEventListener('click', () => simulator.jumpColorStop(1));
  scrubber.addEventListener('input', () => {
    simulator.pause();
    simulator.seek(Number(scrubber.value));
  });
  speedSelect.addEventListener('change', () => {
    simulator.setSpeed(Number(speedSelect.value) as 600 | 800 | 1000 | 1200);
  });
  resetBtn.addEventListener('click', () => simulator.resetFull());

  function activeStopForStitch(stitchIdx: number) {
    const stops = store.plan.color_stops;
    if (stops.length === 0) return null;
    for (const stop of stops) {
      if (stitchIdx >= stop.start_stitch && stitchIdx <= stop.end_stitch) {
        return stop;
      }
    }
    return stops[stops.length - 1];
  }

  function update(): void {
    topLeft.querySelectorAll<HTMLButtonElement>('[data-view-mode]').forEach((btn) => {
      btn.classList.toggle('is-active', btn.dataset.viewMode === store.viewMode);
    });
    topLeft.querySelectorAll<HTMLButtonElement>('[data-overlay]').forEach((btn) => {
      const key = btn.dataset.overlay as 'showGrid' | 'showRulers' | 'showHoop' | 'showNodes';
      btn.classList.toggle('is-active', store.overlay[key]);
    });

    // Display scale percentage relative to CSS 96dpi (3.78 px/mm ≈ 100% real-life print scale)
    const realPct = Math.max(10, Math.round((renderer.camera.pxPerMm / 3.78) * 100));
    zoomLabel.textContent = `${realPct}%`;

    const total = store.plan.stitches.length;
    const displayTotal = store.plan.metrics.total_stitches;
    const current = store.overlay.simStitchLimit === null ? total : store.overlay.simStitchLimit;
    const displayCurrent =
      displayTotal === 0
        ? 0
        : store.overlay.simStitchLimit === null
          ? displayTotal
          : Math.min(displayTotal, Math.round((current / Math.max(1, total)) * displayTotal));

    playBtn.innerHTML = store.overlay.simPlaying ? ICONS.pause : ICONS.play;
    playBtn.setAttribute('aria-label', store.overlay.simPlaying ? 'Pause stitch-out' : 'Play stitch-out');

    scrubber.max = String(total);
    if (document.activeElement !== scrubber) {
      scrubber.value = String(current);
    }

    counterEl.textContent = `${formatNumber(displayCurrent)} / ${formatNumber(displayTotal)}`;
    speedSelect.value = String(store.simSpeedSpm);
    resetBtn.hidden = store.overlay.simStitchLimit === null;

    const stop = activeStopForStitch(current);
    if (stop) {
      spoolDot.style.background = stop.thread.hex;
      spoolLabel.textContent = `#${stop.stop_index + 1} ${stop.thread.name}`;
    } else {
      spoolDot.style.background = store.getActiveThread().hex;
      spoolLabel.textContent = 'Ready';
    }
  }

  update();
  return { update };
}
