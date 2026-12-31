export function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null) return "—";
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

export function formatPercent(have: number, total: number, decimals = 2): string {
  if (total <= 0) return (0).toFixed(decimals);
  return ((have / total) * 100).toFixed(decimals);
}

export function getPercentColorClass(have: number, total: number): string {
  if (total > 0 && have >= total) {
    return "text-amber-400 font-bold";
  }
  const pct = total > 0 ? (have / total) * 100 : 0;
  if (pct >= 90) {
    return "text-emerald-400";
  }
  if (pct >= 70) {
    return "text-sky-400";
  }
  return "text-zinc-100";
}

export function formatTailPath(folder: string, segments = 3): string {
  const sep = folder.includes("\\") ? "\\" : "/";
  const parts = folder.split(/[\\/]+/).filter(Boolean);
  if (parts.length <= segments) return folder;
  return `...${parts.slice(-segments).join(sep)}`;
}

export function formatEpoch(secsStr: string): string {
  const secs = Number(secsStr);
  if (!Number.isFinite(secs) || secs <= 0) return secsStr;
  const d = new Date(secs * 1000);
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatDuration(secs: number | null | undefined): string {
  if (secs == null || !Number.isFinite(secs) || secs <= 0) return "0m";
  if (secs < 60) return "< 1m";
  const totalMins = Math.floor(secs / 60);
  const hours = Math.floor(totalMins / 60);
  const mins = totalMins % 60;
  if (hours === 0) return `${mins}m`;
  if (mins === 0) return `${hours}h`;
  return `${hours}h ${mins}m`;
}
