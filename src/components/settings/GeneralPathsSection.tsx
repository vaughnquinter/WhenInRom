const REGION_PRESETS = [
  "USA,World,Europe,Japan,Other",
  "Europe,World,USA,Japan,Other",
  "Japan,World,USA,Europe,Other",
];

interface GeneralPathsSectionProps {
  oneG1rEnabled: boolean;
  oneG1rFilterImports: boolean;
  oneG1rRegionOrder: string;
  sevenZipPath: string;
  chdmanPath: string;
  onToggle1G1R: (enabled: boolean) => void;
  onToggle1G1RFilterImports: (enabled: boolean) => void;
  onChangeRegionOrder: (value: string) => void;
  onChangeSevenZipPath: (value: string) => void;
  onChangeChdmanPath: (value: string) => void;
}

export function GeneralPathsSection({
  oneG1rEnabled,
  oneG1rFilterImports,
  oneG1rRegionOrder,
  sevenZipPath,
  chdmanPath,
  onToggle1G1R,
  onToggle1G1RFilterImports,
  onChangeRegionOrder,
  onChangeSevenZipPath,
  onChangeChdmanPath,
}: GeneralPathsSectionProps) {
  return (
    <>
      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold text-zinc-200">1G1R Mode (One Game, One ROM)</h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Avoid seeing five versions of the same game in your library. This automatically picks
              your best playable copy using the region priority below and the newest revisions,
              while keeping extra regional releases, BIOS files, and prototypes out of your
              completion stats.
            </p>
          </div>
        </div>

        <label className="flex items-center gap-3 p-3 rounded-xl bg-zinc-950/70 border border-zinc-800/80 cursor-pointer">
          <input
            type="checkbox"
            checked={oneG1rEnabled}
            onChange={(e) => onToggle1G1R(e.target.checked)}
            className="rounded border-zinc-700 bg-zinc-900 text-indigo-600 focus:ring-indigo-500"
          />
          <span className="text-xs font-medium text-zinc-200">
            Enable 1G1R filtering across Overview, Systems, and What I Need
          </span>
        </label>

        <label
          className={`flex items-start gap-3 p-3 rounded-xl bg-zinc-950/70 border border-zinc-800/80 ${
            oneG1rEnabled ? "cursor-pointer" : "opacity-50 cursor-not-allowed"
          }`}
        >
          <input
            type="checkbox"
            disabled={!oneG1rEnabled}
            checked={oneG1rFilterImports}
            onChange={(e) => onToggle1G1RFilterImports(e.target.checked)}
            className="mt-0.5 rounded border-zinc-700 bg-zinc-900 text-indigo-600 focus:ring-indigo-500"
          />
          <div>
            <div className="text-xs font-medium text-zinc-200">
              Also apply 1G1R filter when importing &amp; copying ROMs
            </div>
            <div className="text-[11px] text-zinc-400 mt-0.5">
              Skip non-preferred regions and older revisions during drag-and-drop and portable copy.
            </div>
          </div>
        </label>

        <div className="space-y-2">
          <label className="text-xs font-medium text-zinc-400">
            Region Priority Order (comma-separated, highest priority first)
          </label>
          <input
            type="text"
            value={oneG1rRegionOrder}
            onChange={(e) => onChangeRegionOrder(e.target.value)}
            placeholder="USA,World,Europe,Japan,Other"
            className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
          />
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-[11px] text-zinc-500 mr-1">Presets:</span>
            {REGION_PRESETS.map((preset) => (
              <button
                key={preset}
                type="button"
                onClick={() => onChangeRegionOrder(preset)}
                className="px-2 py-0.5 rounded bg-zinc-950 hover:bg-zinc-800 border border-zinc-800 text-[10px] text-zinc-400 hover:text-zinc-200 cursor-pointer"
              >
                {preset}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
        <h3 className="text-sm font-semibold text-zinc-200">Archive &amp; Disc Tools</h3>
        <div className="space-y-1.5">
          <label className="text-xs font-medium text-zinc-400">
            7-Zip Executable Path (for .7z / .rar scanning)
          </label>
          <input
            type="text"
            value={sevenZipPath}
            onChange={(e) => onChangeSevenZipPath(e.target.value)}
            placeholder="C:\Program Files\7-Zip\7z.exe"
            className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
          />
          <p className="text-[11px] text-zinc-500">
            Reads archive headers directly without extracting files to disk.
          </p>
        </div>

        <div className="space-y-1.5">
          <label className="text-xs font-medium text-zinc-400">
            chdman Executable Path (optional — .chd v4/v5 SHA1 is built-in)
          </label>
          <input
            type="text"
            value={chdmanPath}
            onChange={(e) => onChangeChdmanPath(e.target.value)}
            placeholder="C:\Emulation\tools\chdman.exe"
            className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
          />
        </div>
      </div>
    </>
  );
}
