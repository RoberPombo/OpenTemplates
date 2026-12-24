/** Piezas pequeñas compartidas por las pestañas del Inspector. */

export function resetText(at: number) {
  const delta = at - Date.now();
  if (!Number.isFinite(at) || delta <= 0) return "ahora";
  const minutes = Math.round(delta / 60_000);
  if (minutes < 60) return `en ${minutes} min`;
  const hours = Math.floor(minutes / 60);
  if (hours < 48) return `en ${hours} h ${minutes % 60} min`;
  return `en ${Math.round(hours / 24)} d`;
}

export function Bar({ ratio }: { ratio: number | null }) {
  const value = ratio === null ? 0 : Math.max(0, Math.min(1, ratio));
  return (
    <div className="inspector-bar">
      <span style={{ width: `${value * 100}%` }} />
    </div>
  );
}

export function Line({ label, value }: { label: string; value: string }) {
  return (
    <div className="inspector-line">
      <span>{label}</span>
      <span className="inspector-value">{value}</span>
    </div>
  );
}
