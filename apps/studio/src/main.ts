import './styles.css';
import { loadTambourEngine } from './engine/tambourEngine';
import { createCanvasRenderer } from './renderer/canvasRenderer';
import { StudioStore } from './state/store';
import { escapeHtml } from './state/utils';
import { CanvasController } from './tools/canvasController';
import { StitchSimulator } from './tools/simulator';
import { mountInspector } from './ui/inspector';
import { mountModals } from './ui/modals';
import { mountStageHud } from './ui/stageHud';
import { mountToolRail } from './ui/toolRail';
import { mountTopBar } from './ui/topBar';

function renderBootError(app: HTMLElement, error: unknown): void {
  const detail = error instanceof Error ? error.message : String(error);
  app.innerHTML = `
    <main class="boot-screen">
      <div class="boot-card">
        <div class="boot-hoop" aria-hidden="true"></div>
        <h1 class="boot-title">Tambour Studio</h1>
        <p class="boot-subtitle">The embroidery stitch engine could not finish loading in this browser tab.</p>
        <div class="boot-error-detail">${escapeHtml(detail)}</div>
        <div style="display:flex; justify-content:center; gap:8px; flex-wrap:wrap;">
          <button type="button" class="btn btn-primary btn-sm" id="boot-reload-btn">Reload Studio</button>
          <a class="btn btn-sm" href="/">Return Home</a>
        </div>
      </div>
    </main>
  `;
  app.querySelector('#boot-reload-btn')?.addEventListener('click', () => window.location.reload());
}

async function bootstrap(): Promise<void> {
  const app = document.getElementById('app');
  if (!app) return;

  let engine;
  try {
    engine = await loadTambourEngine();
  } catch (err) {
    renderBootError(app, err);
    return;
  }

  const store = new StudioStore(engine);

  app.innerHTML = `
    <div class="studio-shell">
      <header class="atelier-header" id="atelier-header"></header>
      <div class="recovery-banner" id="recovery-banner" hidden role="status"></div>
      <div class="studio-workspace">
        <aside class="tool-rail" id="tool-rail" aria-label="Digitizing tools"></aside>
        <main class="stage-column">
          <div class="tool-options-bar" id="tool-options-bar" aria-label="Active tool options"></div>
          <div class="viewport-stage" id="viewport-stage">
            <canvas id="tambour-canvas" aria-label="Embroidery hoop canvas"></canvas>
          </div>
        </main>
        <aside class="inspector-pane" id="inspector-pane" aria-label="Stitch and hoop inspector"></aside>
      </div>
      <div id="modal-host" hidden></div>
      <div class="toast-container" id="toast-container" aria-live="polite"></div>
    </div>
  `;

  const headerEl = document.getElementById('atelier-header')!;
  const recoveryEl = document.getElementById('recovery-banner')!;
  const toolRailEl = document.getElementById('tool-rail')!;
  const toolOptionsEl = document.getElementById('tool-options-bar')!;
  const stageEl = document.getElementById('viewport-stage')!;
  const canvas = document.getElementById('tambour-canvas') as HTMLCanvasElement;
  const inspectorEl = document.getElementById('inspector-pane')!;
  const modalHostEl = document.getElementById('modal-host')!;
  const toastHostEl = document.getElementById('toast-container')!;

  const renderer = createCanvasRenderer(canvas);
  const simulator = new StitchSimulator(store);
  const canvasController = new CanvasController(canvas, renderer, store, simulator);

  const topBar = mountTopBar(headerEl, recoveryEl, store);
  const toolRail = mountToolRail(toolRailEl, toolOptionsEl, store, canvasController);
  const stageHud = mountStageHud(stageEl, canvas, renderer, store, simulator);
  const inspector = mountInspector(inspectorEl, renderer, store, simulator);
  const modals = mountModals(modalHostEl, store);

  let lastToastId = 0;
  function updateToast(): void {
    const t = store.toast;
    const id = t ? t.id : 0;
    if (id === lastToastId) return;
    lastToastId = id;
    if (!t) {
      toastHostEl.innerHTML = '';
      return;
    }
    toastHostEl.innerHTML = `
      <div class="toast toast--${t.tone}" role="status">
        <span style="flex:1;">${escapeHtml(t.message)}</span>
        <button type="button" class="btn btn-xs btn-ghost" id="toast-dismiss-btn" aria-label="Dismiss notification">×</button>
      </div>
    `;
    toastHostEl.querySelector('#toast-dismiss-btn')?.addEventListener('click', () => store.dismissToast());
  }

  let renderQueued = false;
  function scheduleRender(): void {
    if (renderQueued) return;
    renderQueued = true;
    window.requestAnimationFrame(() => {
      renderQueued = false;
      renderer.render(store.doc, store.plan, store.viewMode, store.overlay);
    });
  }

  store.subscribe((ev) => {
    if (ev.fitHoopRequested) {
      renderer.fitToHoop(store.doc.hoop, 44);
    }
    if (ev.uiChanged) {
      topBar.update();
      toolRail.update();
      stageHud.update();
      inspector.update();
      modals.update();
      updateToast();
    }
    if (ev.docChanged || ev.overlayChanged || ev.fitHoopRequested) {
      scheduleRender();
    }
  });

  // Resize observer keeps canvas pixel ratio sharp across window and mobile drawer resizes
  const ro = new ResizeObserver(() => {
    renderer.resize();
    scheduleRender();
  });
  ro.observe(stageEl);

  // Drag-and-drop embroidery files directly onto the stage
  stageEl.addEventListener('dragover', (e) => {
    if (store.activeModal) return;
    e.preventDefault();
  });
  stageEl.addEventListener('drop', (e) => {
    if (store.activeModal) return;
    e.preventDefault();
    const file = e.dataTransfer?.files?.[0];
    if (!file) return;
    const ext = file.name.split('.').pop()?.toLowerCase() ?? '';
    if (['dst', 'pes', 'jef', 'exp', 'vp3', 'svg', 'tmb'].includes(ext)) {
      void store.importFile(file);
    } else if (['png', 'jpg', 'jpeg'].includes(ext)) {
      store.openModal('autodigitize');
      store.showToast('Drop raster artwork into the Auto-Digitize window to trace thread regions.', 'info');
    }
  });

  // Initial layout, fit-to-hoop, and first paint
  renderer.resize();
  renderer.fitToHoop(store.doc.hoop, 44);
  stageHud.update();
  modals.update(); // opens the dialog named in the link, e.g. ?tool=names
  updateToast();
  scheduleRender();

  // Clean up on page unload
  window.addEventListener('beforeunload', () => {
    ro.disconnect();
    simulator.dispose();
    canvasController.dispose();
    renderer.dispose();
  });
}

/** Keep the studio opening without internet: hand the loaded files to the service worker. */
function enableOffline(): void {
  if (!('serviceWorker' in navigator) || !import.meta.url.includes('/assets/') || '__TAURI_INTERNALS__' in window) return;
  navigator.serviceWorker.addEventListener('message', (e) => {
    if (e.data?.type === 'kept') document.documentElement.dataset.offline = 'ready';
  });
  void navigator.serviceWorker
    .register('/studio-sw.js', { scope: '/studio' })
    .then(() => navigator.serviceWorker.ready)
    .then((reg) => {
      const urls = performance
        .getEntriesByType('resource')
        .map((e) => e.name)
        .filter((u) => /\/assets\/|fonts\.(googleapis|gstatic)\.com/.test(u));
      reg.active?.postMessage({ type: 'keep', urls: [...new Set(urls)] });
    })
    .catch(() => {
      // Private windows can refuse service workers; the studio still works online.
    });
}

void bootstrap().then(enableOffline);
