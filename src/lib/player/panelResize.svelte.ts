export type PanelResize = {
  readonly width: number;
  readonly dragging: boolean;
  start: (e: MouseEvent) => void;
  move: (e: MouseEvent) => void;
  stop: () => void;
};

export function createPanelResize(initialWidth = 320, minWidth = 200, maxWidth = 600): PanelResize {
  let width = $state(initialWidth);
  let dragging = $state(false);
  let dragStartX = 0;
  let dragStartWidth = 0;

  return {
    get width() {
      return width;
    },
    get dragging() {
      return dragging;
    },
    start(e: MouseEvent) {
      e.preventDefault();
      dragging = true;
      dragStartX = e.clientX;
      dragStartWidth = width;
    },
    move(e: MouseEvent) {
      if (!dragging) return;
      const delta = dragStartX - e.clientX;
      width = Math.max(minWidth, Math.min(maxWidth, dragStartWidth + delta));
    },
    stop() {
      dragging = false;
    },
  };
}
