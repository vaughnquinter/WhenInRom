import { useEffect, useState } from "react";
import { Download, Search, Copy, Check } from "lucide-react";
import { api, formatBytes } from "../api";
import type { RomEntryView } from "../types";
import { StatusBadge } from "./SystemDetail";

const REGIONS = [
  "all",
  "USA",
  "Europe",
  "Japan",
  "World",
  "Other Regions",
];

export function MissingTracker({ refreshKey }: { refreshKey: number }) {
  const [roms, setRoms] = useState<RomEntryView[]>([]);
  const [search, setSearch] = useState("");
  const [region, setRegion] = useState("all");
  const [rowLimit, setRowLimit] = useState<number | null>(500);
  const [loading, setLoading] = useState(false);
  const [copiedId, setCopiedId] = useState<number | null>(null);

  useEffect(() => {
    setRowLimit(500);
  }, [search, region, refreshKey]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    api
      .getAllMissingRoms(search, region, rowLimit)
      .then((data) => {
        if (!cancelled) setRoms(data);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [search, region, refreshKey, rowLimit]);

  const handleCopy = (id: number, text: string) => {
    navigator.clipboard.writeText(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 1500);
  };

  const handleExport = async () => {
    const allMissing = await api.getAllMissingRoms(search, region, null);
    const lines = allMissing.map(
      (r) =>
        `[${r.systemName}] ${r.gameName} | CRC:${r.crc ?? ""} | SHA1:${r.sha1 ?? ""}`
    );
    const blob = new Blob([lines.join("\n")], { type: "text/plain" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "romulation_missing_list.txt";
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="h-full flex flex-col">
      <div className="px-8 py-6 border-b border-zinc-800/80 bg-zinc-950/60 flex flex-wrap items-center justify-between gap-4">
        <div>
          <h2 className="text-xl font-semibold tracking-tight text-zinc-100">
            What I Need
          </h2>
          <p className="text-xs text-zinc-400 mt-0.5">
            Missing and mismatched ROMs across all imported systems
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            value={region}
            onChange={(e) => setRegion(e.target.value)}
            className="px-3 py-1.5 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-200 focus:outline-none focus:border-indigo-500"
          >
            {REGIONS.map((r) => (
              <option key={r} value={r}>
                {r === "all" ? "All Regions" : r}
              </option>
            ))}
          </select>

          <div className="relative">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter by game or system..."
              className="pl-8 pr-3 py-1.5 w-64 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-indigo-500"
            />
          </div>

          <button
            onClick={handleExport}
            disabled={roms.length === 0}
            className="px-3 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 disabled:opacity-40 text-xs font-medium text-zinc-200 flex items-center gap-1.5 transition-colors cursor-pointer"
          >
            <Download className="w-3.5 h-3.5" />
            Export List
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-auto">
        <table className="w-full text-left border-collapse">
          <thead className="sticky top-0 bg-zinc-950/95 backdrop-blur border-b border-zinc-800 text-[11px] font-semibold uppercase tracking-wider text-zinc-500 z-10">
            <tr>
              <th className="py-3 pl-8 pr-4 w-28">Status</th>
              <th className="py-3 px-4 w-56">System</th>
              <th className="py-3 px-4">Game / ROM</th>
              <th className="py-3 px-4 w-28">Region</th>
              <th className="py-3 px-4 w-24 text-right">Size</th>
              <th className="py-3 pl-4 pr-8 w-36">Expected CRC32</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-zinc-800/50 text-xs">
            {loading && roms.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-zinc-500">
                  Loading missing ROMs...
                </td>
              </tr>
            ) : roms.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-zinc-500">
                  Nothing missing! Your collection is complete for the current filters.
                </td>
              </tr>
            ) : (
              roms.map((rom) => (
                <tr
                  key={rom.id}
                  className="hover:bg-zinc-900/50 transition-colors"
                >
                  <td className="py-2.5 pl-8 pr-4">
                    <StatusBadge status={rom.status} />
                  </td>
                  <td className="py-2.5 px-4 text-zinc-400 truncate max-w-[220px]">
                    {rom.systemName}
                  </td>
                  <td className="py-2.5 px-4 font-medium text-zinc-100">
                    <button
                      onClick={() => handleCopy(rom.id, rom.gameName)}
                      className="text-left hover:text-indigo-400 inline-flex items-center gap-1.5 cursor-pointer"
                      title="Copy game name"
                    >
                      {rom.gameName}
                      {copiedId === rom.id ? (
                        <Check className="w-3 h-3 text-emerald-400" />
                      ) : (
                        <Copy className="w-3 h-3 opacity-30" />
                      )}
                    </button>
                  </td>
                  <td className="py-2.5 px-4">
                    <span className="px-2 py-0.5 rounded bg-zinc-900 border border-zinc-800 text-[11px] text-zinc-300">
                      {rom.region}
                    </span>
                  </td>
                  <td className="py-2.5 px-4 text-right tabular-nums text-zinc-400">
                    {formatBytes(rom.size)}
                  </td>
                  <td className="py-2.5 pl-4 pr-8 font-mono text-[11px] text-zinc-400">
                    {rom.crc ? rom.crc.toUpperCase() : "—"}
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>

        {rowLimit !== null && roms.length >= rowLimit && (
          <div className="py-4 px-8 border-t border-zinc-800/60 flex items-center justify-center gap-3">
            <button
              onClick={() => setRowLimit((c) => (c ?? 500) + 500)}
              className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
            >
              Load 500 more (showing {roms.length.toLocaleString()})
            </button>
            <button
              onClick={() => setRowLimit(null)}
              className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-400 hover:text-zinc-200 transition-colors cursor-pointer"
            >
              Load all
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
