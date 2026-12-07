import { useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  Check,
  Copy,
  FileArchive,
  FolderOpen,
  FolderSearch,
  Globe,
  HardDrive,
  Loader2,
  Sparkles,
  X,
} from "lucide-react";
import { pickFolder } from "../../api/dialogs";
import { parseAppError, tauriApi } from "../../api/tauri";
import { useAppContext } from "../../state/context";
import type {
  CatalogEntryView,
  FolderDiscoveryPreview,
  FolderMappingInput,
  OnboardingInfo,
  OnboardingMode,
} from "../../types";

type WizardStep = "welcome" | "existing_review" | "regions" | "running";

const REGION_PRESETS = [
  { label: "USA first", order: "USA, World, Europe, Japan" },
  { label: "Europe first", order: "Europe, World, USA, Japan" },
  { label: "Japan first", order: "Japan, World, USA, Europe" },
] as const;

export function OnboardingWizard() {
  const {
    isScanning,
    scanProgress,
    handleRunOnboardingSetup,
    handleCancelOperation,
    handleImportDats,
    handleImportDatPackZip,
    handleLoadSample,
  } = useAppContext();

  const [step, setStep] = useState<WizardStep>("welcome");
  const [info, setInfo] = useState<OnboardingInfo | null>(null);
  const [catalog, setCatalog] = useState<CatalogEntryView[]>([]);
  const [localError, setLocalError] = useState<string | null>(null);
  const [previewBusy, setPreviewBusy] = useState(false);

  // Existing flow state ("copy_verified" is the preferred default)
  const [existingMode, setExistingMode] = useState<"copy_verified" | "catalog_in_place">(
    "copy_verified"
  );
  const [folderPreview, setFolderPreview] = useState<FolderDiscoveryPreview | null>(null);
  const [includedMatchedPaths, setIncludedMatchedPaths] = useState<Record<string, boolean>>({});
  const [unmatchedMappings, setUnmatchedMappings] = useState<Record<string, string>>({});

  // Shared region preference state
  const [oneG1rEnabled, setOneG1rEnabled] = useState(true);
  const [oneG1rFilterImports, setOneG1rFilterImports] = useState(false);
  const [regionOrder, setRegionOrder] = useState<string>(REGION_PRESETS[0].order);

  // Track which branch led to regions
  const [branch, setBranch] = useState<"fresh" | "existing">("fresh");

  useEffect(() => {
    let active = true;
    void Promise.all([tauriApi.getOnboardingInfo(), tauriApi.getDatCatalog()])
      .then(([onboardingInfo, catalogItems]) => {
        if (!active) return;
        setInfo(onboardingInfo);
        setCatalog(catalogItems);
      })
      .catch((e) => {
        if (active) setLocalError(parseAppError(e).message);
      });
    return () => {
      active = false;
    };
  }, []);

  const existingMappings = useMemo((): FolderMappingInput[] => {
    if (!folderPreview) return [];
    const out: FolderMappingInput[] = [];
    for (const m of folderPreview.matched) {
      if (m.catalogId && includedMatchedPaths[m.folderPath]) {
        out.push({ catalogId: m.catalogId, folderPath: m.folderPath });
      }
    }
    for (const u of folderPreview.unmatched) {
      const mappedId = unmatchedMappings[u.folderPath];
      if (mappedId) {
        out.push({ catalogId: mappedId, folderPath: u.folderPath });
      }
    }
    return out;
  }, [folderPreview, includedMatchedPaths, unmatchedMappings]);

  const handlePickExistingFolder = async () => {
    setLocalError(null);
    const picked = await pickFolder("Select your existing ROMs folder");
    if (!picked) return;
    setPreviewBusy(true);
    try {
      const preview = await tauriApi.previewRomFolder(picked);
      setFolderPreview(preview);
      const initialIncluded: Record<string, boolean> = {};
      for (const m of preview.matched) {
        initialIncluded[m.folderPath] = true;
      }
      setIncludedMatchedPaths(initialIncluded);
      setUnmatchedMappings({});
      setBranch("existing");
      setStep("existing_review");
    } catch (e) {
      setLocalError(parseAppError(e).message);
    } finally {
      setPreviewBusy(false);
    }
  };

  const handleStartSetup = async () => {
    setLocalError(null);
    const mode: OnboardingMode = branch === "fresh" ? "fresh" : existingMode;
    setStep("running");

    const ok = await handleRunOnboardingSetup({
      mode,
      sourceFolder: branch === "existing" ? (folderPreview?.mainFolder ?? null) : null,
      folderMappings: branch === "existing" ? existingMappings : [],
      oneG1rEnabled,
      oneG1rRegionOrder: regionOrder,
      oneG1rFilterImports: oneG1rEnabled && oneG1rFilterImports,
    });

    if (!ok) {
      setStep("regions");
    }
  };

  const systemCount = catalog.length > 0 ? catalog.length : 43;

  return (
    <div className="min-h-full flex items-center justify-center p-6 lg:p-10">
      <div className="max-w-3xl w-full rounded-2xl border border-zinc-800 bg-zinc-900/60 p-6 lg:p-8 space-y-6 shadow-xl">
        {localError && (
          <div className="px-4 py-2.5 rounded-xl bg-rose-950/70 border border-rose-800/60 text-rose-200 text-xs flex items-center justify-between gap-2">
            <span className="flex items-center gap-2">
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
              {localError}
            </span>
            <button
              type="button"
              onClick={() => setLocalError(null)}
              className="p-1 rounded hover:bg-rose-900/50 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {step === "welcome" && (
          <div className="space-y-6">
            <div className="text-center space-y-2">
              <div className="w-12 h-12 mx-auto rounded-2xl bg-indigo-500/15 border border-indigo-500/30 flex items-center justify-center text-indigo-400">
                <Sparkles className="w-6 h-6" />
              </div>
              <h2 className="text-xl font-semibold text-zinc-100">Welcome to WhenInRom</h2>
              <p className="text-sm text-zinc-400 max-w-lg mx-auto leading-relaxed">
                Do you already have a ROM collection, or are you starting fresh?
              </p>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <button
                type="button"
                disabled={previewBusy}
                onClick={() => {
                  setBranch("fresh");
                  setStep("regions");
                }}
                className="text-left p-5 rounded-xl border border-zinc-800 bg-zinc-950/60 hover:border-indigo-500/60 hover:bg-zinc-900/80 transition-colors space-y-2.5 cursor-pointer group"
              >
                <div className="flex items-center justify-between">
                  <span className="w-9 h-9 rounded-lg bg-indigo-500/15 text-indigo-400 flex items-center justify-center">
                    <Sparkles className="w-4 h-4" />
                  </span>
                  <ArrowRight className="w-4 h-4 text-zinc-600 group-hover:text-indigo-400 transition-colors" />
                </div>
                <div className="font-semibold text-sm text-zinc-100">I&apos;m starting fresh</div>
                <p className="text-xs text-zinc-400 leading-relaxed">
                  We&apos;ll create a portable{" "}
                  <span className="text-zinc-200 font-medium">ROMs</span> folder right next to
                  WhenInRom with subfolders and game lists for all {systemCount} supported
                  consoles—ready to verify and sort anything you drop in.
                </p>
              </button>

              <button
                type="button"
                disabled={previewBusy}
                onClick={() => void handlePickExistingFolder()}
                className="text-left p-5 rounded-xl border border-zinc-800 bg-zinc-950/60 hover:border-emerald-500/60 hover:bg-zinc-900/80 transition-colors space-y-2.5 cursor-pointer group"
              >
                <div className="flex items-center justify-between">
                  <span className="w-9 h-9 rounded-lg bg-emerald-500/15 text-emerald-400 flex items-center justify-center">
                    {previewBusy ? (
                      <Loader2 className="w-4 h-4 animate-spin" />
                    ) : (
                      <FolderSearch className="w-4 h-4" />
                    )}
                  </span>
                  <ArrowRight className="w-4 h-4 text-zinc-600 group-hover:text-emerald-400 transition-colors" />
                </div>
                <div className="font-semibold text-sm text-zinc-100">
                  I already have a ROM collection
                </div>
                <p className="text-xs text-zinc-400 leading-relaxed">
                  Point us to your existing folder. We&apos;ll help you copy verified games into a
                  clean portable <span className="text-zinc-200 font-medium">ROMs</span> folder (or
                  catalog them in place).
                </p>
              </button>
            </div>

            <div className="pt-2 border-t border-zinc-800/80 flex flex-wrap items-center justify-center gap-3 text-xs text-zinc-500">
              <span>Want to import custom DATs manually?</span>
              <button
                type="button"
                onClick={() => void handleImportDats()}
                className="text-zinc-300 hover:text-white underline underline-offset-2 cursor-pointer"
              >
                Import DAT files
              </button>
              <span>·</span>
              <button
                type="button"
                onClick={() => void handleImportDatPackZip()}
                className="text-zinc-300 hover:text-white underline underline-offset-2 cursor-pointer"
              >
                Import DAT pack (.zip)
              </button>
              <span>·</span>
              <button
                type="button"
                onClick={() => void handleLoadSample()}
                className="text-zinc-300 hover:text-white underline underline-offset-2 cursor-pointer"
              >
                Try sample SNES set
              </button>
            </div>
          </div>
        )}

        {step === "existing_review" && folderPreview && (
          <div className="space-y-5">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div className="space-y-1">
                <h2 className="text-lg font-semibold text-zinc-100">
                  How should we handle your existing files?
                </h2>
                <p className="text-xs text-zinc-400">
                  Folder:{" "}
                  <span className="text-zinc-200 font-medium">{folderPreview.mainFolder}</span>
                </p>
              </div>
              <button
                type="button"
                onClick={() => void handlePickExistingFolder()}
                className="px-2.5 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 text-xs text-zinc-200 flex items-center gap-1.5 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                Change Folder
              </button>
            </div>

            <div className="space-y-2.5">
              <button
                type="button"
                onClick={() => setExistingMode("copy_verified")}
                className={`w-full text-left p-4 rounded-xl border-2 transition-colors space-y-1.5 cursor-pointer ${
                  existingMode === "copy_verified"
                    ? "bg-emerald-500/12 border-emerald-500/70 shadow-sm shadow-emerald-500/10"
                    : "bg-zinc-950/60 border-zinc-800 hover:border-emerald-500/40"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-semibold text-zinc-100 flex items-center gap-2">
                    <Copy className="w-4 h-4 text-emerald-400 shrink-0" />
                    <span>Copy verified games into a clean portable ROMs folder</span>
                    <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-500/20 text-emerald-300 border border-emerald-500/30">
                      Recommended
                    </span>
                  </span>
                  {existingMode === "copy_verified" && (
                    <Check className="w-4 h-4 text-emerald-400 shrink-0" />
                  )}
                </div>
                <p className="text-[11px] text-zinc-300 leading-relaxed pl-6">
                  Leaves your original folder untouched, creates{" "}
                  <code className="px-1 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-zinc-200">
                    {info?.portableRomsPath ?? "ROMs"}
                  </code>{" "}
                  with all {systemCount} console folders &amp; game lists, and copies only your
                  verified games into the right spots.
                </p>
              </button>

              <button
                type="button"
                onClick={() => setExistingMode("catalog_in_place")}
                className={`w-full text-left p-3.5 rounded-xl border transition-colors space-y-1 cursor-pointer ${
                  existingMode === "catalog_in_place"
                    ? "bg-indigo-500/12 border-indigo-500/50"
                    : "bg-zinc-950/40 border-zinc-800/80 hover:border-zinc-700"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-medium text-zinc-200 flex items-center gap-2">
                    <HardDrive className="w-4 h-4 text-zinc-400 shrink-0" />
                    Catalog in place instead
                  </span>
                  {existingMode === "catalog_in_place" && (
                    <Check className="w-4 h-4 text-indigo-400 shrink-0" />
                  )}
                </div>
                <p className="text-[11px] text-zinc-400 leading-relaxed pl-6">
                  Leave all files where they are and just scan &amp; track what you have.
                </p>
              </button>
            </div>

            <div className="max-h-52 overflow-y-auto rounded-xl border border-zinc-800 bg-zinc-950/60 p-3 space-y-3">
              {folderPreview.matched.length > 0 && (
                <div className="space-y-1.5">
                  <div className="text-[11px] font-semibold text-zinc-400 px-1">
                    Recognized console folders ({folderPreview.matched.length})
                  </div>
                  {folderPreview.matched.map((m) => {
                    const checked = !!includedMatchedPaths[m.folderPath];
                    return (
                      <label
                        key={m.folderPath}
                        className="flex items-center justify-between gap-3 px-2.5 py-1.5 rounded-lg bg-zinc-900/50 border border-zinc-800/80 text-xs cursor-pointer"
                      >
                        <span className="flex items-center gap-2 min-w-0">
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={() =>
                              setIncludedMatchedPaths((prev) => ({
                                ...prev,
                                [m.folderPath]: !prev[m.folderPath],
                              }))
                            }
                            className="rounded border-zinc-700 bg-zinc-900 text-indigo-600 focus:ring-indigo-500"
                          />
                          <span className="text-zinc-100 font-medium truncate">
                            {m.systemName ?? m.folderName}
                          </span>
                          <span className="text-zinc-500 truncate">({m.folderName})</span>
                        </span>
                        <span
                          className={`text-[10px] shrink-0 ${
                            m.hasFiles ? "text-emerald-400" : "text-zinc-500"
                          }`}
                        >
                          {m.hasFiles ? "Has files" : "Empty"}
                        </span>
                      </label>
                    );
                  })}
                </div>
              )}

              {folderPreview.unmatched.length > 0 && (
                <div className="space-y-1.5">
                  <div className="text-[11px] font-semibold text-amber-400/90 px-1">
                    Unrecognized folders ({folderPreview.unmatched.length}) — map or skip
                  </div>
                  {folderPreview.unmatched.map((u) => (
                    <div
                      key={u.folderPath}
                      className="flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-zinc-900/50 border border-zinc-800/80 text-xs"
                    >
                      <span className="text-zinc-200 truncate">
                        {u.folderName}{" "}
                        <span className="text-zinc-500">
                          ({u.hasFiles ? "has files" : "empty"})
                        </span>
                      </span>
                      <select
                        value={unmatchedMappings[u.folderPath] ?? ""}
                        onChange={(e) =>
                          setUnmatchedMappings((prev) => ({
                            ...prev,
                            [u.folderPath]: e.target.value,
                          }))
                        }
                        className="px-2 py-1 rounded bg-zinc-950 border border-zinc-800 text-xs text-zinc-200 focus:outline-none focus:border-indigo-500"
                      >
                        <option value="">Skip folder</option>
                        {catalog.map((c) => (
                          <option key={c.id} value={c.id}>
                            {c.systemName}
                          </option>
                        ))}
                      </select>
                    </div>
                  ))}
                </div>
              )}

              {folderPreview.matched.length === 0 && folderPreview.unmatched.length === 0 && (
                <div className="py-6 text-center text-xs text-zinc-400">
                  No subfolders found in this folder. Try picking the parent folder that holds your
                  console folders, or start fresh instead.
                </div>
              )}
            </div>

            <div className="flex items-center justify-between pt-2">
              <button
                type="button"
                onClick={() => setStep("welcome")}
                className="px-3 py-2 rounded-lg text-xs text-zinc-400 hover:text-zinc-200 flex items-center gap-1.5 cursor-pointer"
              >
                <ArrowLeft className="w-3.5 h-3.5" />
                Back
              </button>
              <div className="flex items-center gap-3">
                <span className="text-xs text-zinc-400">
                  {existingMappings.length} folder{existingMappings.length === 1 ? "" : "s"} mapped
                </span>
                <button
                  type="button"
                  disabled={existingMappings.length === 0}
                  onClick={() => setStep("regions")}
                  className="px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 disabled:cursor-not-allowed text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer"
                >
                  Next: Region Preference
                  <ArrowRight className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          </div>
        )}

        {step === "regions" && (
          <div className="space-y-5">
            <div className="space-y-1.5">
              <h2 className="text-lg font-semibold text-zinc-100 flex items-center gap-2">
                <Globe className="w-5 h-5 text-indigo-400" />
                How should we handle regional versions?
              </h2>
              <p className="text-xs text-zinc-400 leading-relaxed">
                {branch === "fresh" ? (
                  <>
                    We&apos;ll create{" "}
                    <code className="px-1.5 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-zinc-300">
                      {info?.portableRomsPath ?? "ROMs"}
                    </code>{" "}
                    with all {systemCount} supported console folders &amp; game lists.{" "}
                  </>
                ) : null}
                Many games have separate USA, Europe, and Japan releases. You can change this
                anytime on the Overview screen.
              </p>
            </div>

            <div className="space-y-3">
              <div
                onClick={() => setOneG1rEnabled(true)}
                className={`p-4 rounded-xl border transition-colors space-y-3 cursor-pointer ${
                  oneG1rEnabled
                    ? "bg-indigo-500/12 border-indigo-500/50"
                    : "bg-zinc-950/60 border-zinc-800 hover:border-zinc-700"
                }`}
              >
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-xs font-semibold text-zinc-100">
                      Track one version per game (Recommended)
                    </div>
                    <div className="text-[11px] text-zinc-400 mt-0.5">
                      Hides duplicate regional releases and picks your preferred region first.
                    </div>
                  </div>
                  {oneG1rEnabled && <Check className="w-4 h-4 text-indigo-400 shrink-0" />}
                </div>

                {oneG1rEnabled && (
                  <div className="space-y-3 pt-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-[11px] text-zinc-400 mr-1">Preferred region:</span>
                      {REGION_PRESETS.map((preset) => (
                        <button
                          key={preset.order}
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            setRegionOrder(preset.order);
                          }}
                          className={`px-2.5 py-1 rounded-lg text-xs font-medium border cursor-pointer transition-colors ${
                            regionOrder === preset.order
                              ? "bg-indigo-600 border-indigo-500 text-white"
                              : "bg-zinc-900 border-zinc-700 text-zinc-300 hover:border-zinc-600"
                          }`}
                        >
                          {preset.label}
                        </button>
                      ))}
                    </div>

                    <label
                      onClick={(e) => e.stopPropagation()}
                      className="flex items-start gap-2.5 p-2.5 rounded-lg bg-zinc-950/60 border border-zinc-800/80 cursor-pointer"
                    >
                      <input
                        type="checkbox"
                        checked={oneG1rFilterImports}
                        onChange={(e) => setOneG1rFilterImports(e.target.checked)}
                        className="mt-0.5 rounded border-zinc-700 bg-zinc-900 text-indigo-600 focus:ring-indigo-500"
                      />
                      <div>
                        <div className="text-xs font-medium text-zinc-200">
                          Also apply this filter when importing &amp; copying ROMs
                        </div>
                        <div className="text-[11px] text-zinc-400 mt-0.5">
                          Only import or copy your preferred region and newest revision per game;
                          extra regional duplicates will be skipped.
                        </div>
                      </div>
                    </label>
                  </div>
                )}
              </div>

              <button
                type="button"
                onClick={() => setOneG1rEnabled(false)}
                className={`w-full text-left p-4 rounded-xl border transition-colors flex items-center justify-between cursor-pointer ${
                  !oneG1rEnabled
                    ? "bg-indigo-500/12 border-indigo-500/50"
                    : "bg-zinc-950/60 border-zinc-800 hover:border-zinc-700"
                }`}
              >
                <div>
                  <div className="text-xs font-semibold text-zinc-100">
                    Track every regional release
                  </div>
                  <div className="text-[11px] text-zinc-400 mt-0.5">
                    Shows all USA, Europe, Japan, and other regional dumps for full-set collecting.
                  </div>
                </div>
                {!oneG1rEnabled && <Check className="w-4 h-4 text-indigo-400 shrink-0" />}
              </button>
            </div>

            {info && (!info.sevenZipFound || !info.chdmanFound) && (
              <div className="px-3.5 py-2.5 rounded-xl bg-zinc-950/80 border border-zinc-800 text-[11px] text-zinc-400 flex items-start gap-2.5">
                <FileArchive className="w-4 h-4 text-zinc-500 shrink-0 mt-0.5" />
                <span>
                  Optional tools:{" "}
                  {!info.sevenZipFound && (
                    <span>
                      <strong className="text-zinc-300">7-Zip</strong> wasn&apos;t auto-detected
                      (only needed for <code className="text-zinc-300">.7z</code>/
                      <code className="text-zinc-300">.rar</code> archives).{" "}
                    </span>
                  )}
                  {!info.chdmanFound && (
                    <span>
                      <strong className="text-zinc-300">chdman</strong> wasn&apos;t auto-detected
                      (only needed for <code className="text-zinc-300">.chd</code> disc
                      verification).{" "}
                    </span>
                  )}
                  You can configure them anytime in Settings.
                </span>
              </div>
            )}

            <div className="flex items-center justify-between pt-2">
              <button
                type="button"
                onClick={() => setStep(branch === "fresh" ? "welcome" : "existing_review")}
                className="px-3 py-2 rounded-lg text-xs text-zinc-400 hover:text-zinc-200 flex items-center gap-1.5 cursor-pointer"
              >
                <ArrowLeft className="w-3.5 h-3.5" />
                Back
              </button>
              <button
                type="button"
                disabled={isScanning}
                onClick={() => void handleStartSetup()}
                className="px-5 py-2.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 disabled:opacity-50 text-white text-xs font-semibold flex items-center gap-2 cursor-pointer"
              >
                Set Up My Collection
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        )}

        {step === "running" && (
          <div className="py-8 text-center space-y-5">
            <Loader2 className="w-8 h-8 mx-auto text-indigo-400 animate-spin" />
            <div className="space-y-1">
              <h2 className="text-base font-semibold text-zinc-100">
                Setting up your collection...
              </h2>
              <p className="text-xs text-zinc-400">
                {scanProgress
                  ? `${scanProgress.phase === "downloading DAT" ? "Downloading game list" : scanProgress.phase === "parsing DAT" ? "Loading game list" : scanProgress.phase === "copying verified" ? "Copying verified ROM" : "Scanning"}: ${scanProgress.systemName} (${scanProgress.current}/${scanProgress.total})`
                  : "Preparing folders and loading game lists..."}
              </p>
              {scanProgress?.currentFile && (
                <p className="text-[11px] text-zinc-500 truncate max-w-md mx-auto">
                  {scanProgress.currentFile}
                </p>
              )}
            </div>
            <button
              type="button"
              onClick={() => void handleCancelOperation()}
              className="px-4 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 text-xs text-zinc-300 cursor-pointer"
            >
              Cancel
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
