export function seasonLabel(season: number, type: string): string {
  const value = String(season);
  return `${value.slice(0, 4)}–${value.slice(-2)} · ${type === 'playoff' ? 'Playoffs' : 'Regular season'}`;
}
