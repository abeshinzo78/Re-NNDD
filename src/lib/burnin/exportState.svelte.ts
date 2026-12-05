let activeCount = $state(0);

export const burnInExport = {
  get active(): boolean {
    return activeCount > 0;
  },
  begin(): void {
    activeCount += 1;
  },
  end(): void {
    activeCount = Math.max(0, activeCount - 1);
  },
};
