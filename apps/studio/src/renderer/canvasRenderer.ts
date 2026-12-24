import type { CanvasRendererApi, HoopSpec, Point, ViewportCamera } from '../types';

/** Walking-skeleton stub replaced by Stream F (`ws/studio-render`). */
export function createCanvasRenderer(_canvas: HTMLCanvasElement): CanvasRendererApi {
  const camera: ViewportCamera = { centerX: 0, centerY: 0, pxPerMm: 4 };
  return {
    get camera() {
      return camera;
    },
    resize() {},
    fitToHoop(_hoop: HoopSpec) {},
    setCamera(next: Partial<ViewportCamera>) {
      Object.assign(camera, next);
    },
    zoomAt() {},
    panBy() {},
    screenToWorld(x: number, y: number): Point {
      return { x, y };
    },
    worldToScreen(pt: Point): Point {
      return pt;
    },
    render() {},
    hitTestObject() {
      return null;
    },
    dispose() {},
  };
}
