import { useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  Check,
  FileArchive,
  FolderInput,
  FolderOpen,
  FolderSearch,
  Globe,
  HardDrive,
  Loader2,
  RotateCcw,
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
} from "../../types";

type WizardStep = "welcome" | "managed_config" | "existing_review" | "regions" | "running";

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

  // Branch selection ("managed" | "external")
  const [branch, setBranch] = useState<"managed" | "external">("managed");

  // Managed Vault config
  const [customVaultFolder, setCustomVaultFolder] = useState<string | null>(null);
  const [importSourceFolder, setImportSourceFolder] = useState<string | null>(null);

  // External in-place review state
  const [folderPreview, setFolderPreview] = useState<FolderDiscoveryPreview | null>(null);
  const [includedMatchedPaths, setIncludedMatchedPaths] = useState<Record<string, boolean>>({});
  const [unmatchedMappings, setUnmatchedMappings] = useState<Record<string, string>>({});

  // Shared region preference state
  const [oneG1rEnabled, setOneG1rEnabled] = useState(true);
  const [oneG1rFilterImports, setOneG1rFilterImports] = useState(false);
  const [regionOrder, setRegionOrder] = useState<string>(REGION_PRESETS[0].order);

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

  const vaultFolder = customVaultFolder ?? info?.portableRomsPath ?? "";
  const isDefaultPortableVault =
    Boolean(info?.isPortableMode) &&
    (customVaultFolder === null || customVaultFolder === info?.portableRomsPath);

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

  const usedCatalogIds = useMemo(() => {
    const set = new Set<string>();
    if (!folderPreview) return set;
    for (const m of folderPreview.matched) {
      if (m.catalogId && includedMatchedPaths[m.folderPath]) {
        set.add(m.catalogId);
      }
    }
    for (const mappedId of Object.values(unmatchedMappings)) {
      if (mappedId) set.add(mappedId);
    }
    return set;
  }, [folderPreview, includedMatchedPaths, unmatchedMappings]);

  const handlePickVaultFolder = async () => {
    setLocalError(null);
    const picked = await pickFolder("Choose Managed Library Vault Folder");
    if (picked) {
      setCustomVaultFolder(picked);
    }
  };

  const handlePickImportSource = async () => {
    setLocalError(null);
    const picked = await pickFolder("Select Existing ROM Folder to Import");
    if (picked) {
      setImportSourceFolder(picked);
    }
  };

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
      setBranch("external");
      setStep("existing_review");
    } catch (e) {
      setLocalError(parseAppError(e).message);
    } finally {
      setPreviewBusy(false);
    }
  };

  const handleSwitchFlatToManaged = () => {
    if (folderPreview?.mainFolder) {
      setImportSourceFolder(folderPreview.mainFolder);
    }
    setBranch("managed");
    setStep("managed_config");
  };

  const handleStartSetup = async () => {
    setLocalError(null);
    if (branch === "external" && existingMappings.length === 0) {
      setStep("existing_review");
      return;
    }
    setStep("running");

    const ok = await handleRunOnboardingSetup(
      {
        mode: branch,
        libraryFolder:
          branch === "managed" ? vaultFolder.trim() || null : (folderPreview?.mainFolder ?? null),
        folderMappings: branch === "external" ? existingMappings : [],
        oneG1rEnabled,
        oneG1rRegionOrder: regionOrder,
        oneG1rFilterImports: oneG1rEnabled && oneG1rFilterImports,
      },
      branch === "managed" ? importSourceFolder : null
    );

    if (!ok) {
      setStep("regions");
    }
  };

  const coreCatalog = useMemo(() => catalog.filter((c) => c.tier === "core"), [catalog]);
  const extendedCatalog = useMemo(() => catalog.filter((c) => c.tier === "extended"), [catalog]);
  const coreCount = coreCatalog.length > 0 ? coreCatalog.length : 43;
  const totalCount = catalog.length > 0 ? catalog.length : 112;

  return (
    <div className="min-h-full flex items-center justify-center p-6 lg:p-10">
      <div className="max-w-3xl w-full rounded-2xl border border-border-subtle bg-surface-card p-6 lg:p-8 space-y-6 shadow-xl">
        {localError && (
          <div className="px-4 py-2.5 rounded-xl bg-rose-500/15 border border-rose-500/35 text-rose-400 text-xs flex items-center justify-between gap-2">
            <span className="flex items-center gap-2">
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
              {localError}
            </span>
            <button
              type="button"
              onClick={() => setLocalError(null)}
              className="p-1 rounded hover:bg-rose-500/20 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {step !== "welcome" && step !== "running" && (
          <div className="flex items-center justify-center gap-2 text-[11px] text-ink-muted">
            <span className="px-2 py-0.5 rounded-full bg-surface-elevated border border-border-subtle">
              1. Mode
            </span>
            <ArrowRight className="w-3 h-3 opacity-50" />
            <span
              className={`px-2 py-0.5 rounded-full border ${
                step === "managed_config" || step === "existing_review"
                  ? "bg-indigo-500/15 border-indigo-500/40 text-indigo-400 font-semibold"
                  : "bg-surface-elevated border-border-subtle"
              }`}
            >
              {branch === "managed" ? "2. Vault Location" : "2. Link Folders"}
            </span>
            <ArrowRight className="w-3 h-3 opacity-50" />
            <span
              className={`px-2 py-0.5 rounded-full border ${
                step === "regions"
                  ? "bg-indigo-500/15 border-indigo-500/40 text-indigo-400 font-semibold"
                  : "bg-surface-elevated border-border-subtle"
              }`}
            >
              3. Regions
            </span>
          </div>
        )}

        {step === "welcome" && (
          <div className="space-y-6">
            <div className="text-center space-y-2">
              <div className="w-12 h-12 mx-auto rounded-2xl bg-indigo-500/15 border border-indigo-500/30 flex items-center justify-center text-indigo-400">
                <Sparkles className="w-6 h-6" />
              </div>
              <h2 className="text-xl font-semibold text-ink-primary">Welcome to WhenInRom</h2>
              <p className="text-sm text-ink-secondary max-w-lg mx-auto leading-relaxed">
                Choose how you want WhenInRom to manage your ROM library. You can change this later
                in Settings.
              </p>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <button
                type="button"
                disabled={previewBusy}
                onClick={() => {
                  setBranch("managed");
                  setStep("managed_config");
                }}
                className="text-left p-5 rounded-xl border border-border-subtle bg-surface-elevated hover:border-indigo-500/60 hover:bg-surface-hover transition-colors space-y-2.5 cursor-pointer group"
              >
                <div className="flex items-center justify-between">
                  <span className="w-9 h-9 rounded-lg bg-indigo-500/15 text-indigo-400 flex items-center justify-center">
                    <Sparkles className="w-4 h-4" />
                  </span>
                  <ArrowRight className="w-4 h-4 text-ink-muted group-hover:text-indigo-400 transition-colors" />
                </div>
                <div className="font-semibold text-sm text-ink-primary">
                  Create a Managed Library
                </div>
                <p className="text-xs text-ink-secondary leading-relaxed">
                  Start fresh, build a portable drive, or clean up a messy folder into one organized
                  vault. Console folders are created automatically as you add games.
                </p>
              </button>

              <button
                type="button"
                disabled={previewBusy}
                onClick={() => void handlePickExistingFolder()}
                className="text-left p-5 rounded-xl border border-border-subtle bg-surface-elevated hover:border-emerald-500/60 hover:bg-surface-hover transition-colors space-y-2.5 cursor-pointer group"
              >
                <div className="flex items-center justify-between">
                  <span className="w-9 h-9 rounded-lg bg-emerald-500/15 text-emerald-500 flex items-center justify-center">
                    {previewBusy ? (
                      <Loader2 className="w-4 h-4 animate-spin" />
                    ) : (
                      <FolderSearch className="w-4 h-4" />
                    )}
                  </span>
                  <ArrowRight className="w-4 h-4 text-ink-muted group-hover:text-emerald-500 transition-colors" />
                </div>
                <div className="font-semibold text-sm text-ink-primary">
                  Track an Existing Collection in Place
                </div>
                <p className="text-xs text-ink-secondary leading-relaxed">
                  Point to your current ROMs folder (RetroArch, ES-DE, LaunchBox). WhenInRom scans
                  and verifies files right where they are without moving anything.
                </p>
              </button>
            </div>

            <div className="pt-2 border-t border-border-subtle flex flex-wrap items-center justify-center gap-3 text-xs text-ink-muted">
              <span>Want to import custom DATs manually?</span>
              <button
                type="button"
                onClick={() => void handleImportDats()}
                className="text-ink-secondary hover:text-ink-primary underline underline-offset-2 cursor-pointer"
              >
                Import DAT files
              </button>
              <span>·</span>
              <button
                type="button"
                onClick={() => void handleImportDatPackZip()}
                className="text-ink-secondary hover:text-ink-primary underline underline-offset-2 cursor-pointer"
              >
                Import DAT pack (.zip)
              </button>
              <span>·</span>
              <button
                type="button"
                onClick={() => void handleLoadSample()}
                className="text-ink-secondary hover:text-ink-primary underline underline-offset-2 cursor-pointer"
              >
                Try sample SNES set
              </button>
            </div>
          </div>
        )}

        {step === "managed_config" && (
          <div className="space-y-5">
            <div className="space-y-1">
              <h2 className="text-lg font-semibold text-ink-primary flex items-center gap-2">
                <FolderInput className="w-5 h-5 text-indigo-400" />
                Set Up Your Managed Library
              </h2>
              <p className="text-xs text-ink-secondary leading-relaxed">
                WhenInRom preloads {coreCount} popular console game lists ({totalCount} total
                available in Settings) and creates console subfolders{" "}
                <span className="text-ink-primary font-medium">only when you add games</span>—no
                clutter of 40+ empty folders on disk.
              </p>
            </div>

            <div className="rounded-xl border border-border-subtle bg-surface-elevated p-4 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="text-xs font-semibold text-ink-primary">Vault Location</span>
                  {isDefaultPortableVault && (
                    <span className="px-2 py-0.5 rounded-full bg-indigo-500/15 border border-indigo-500/35 text-[10px] font-semibold text-indigo-400">
                      Portable · next to WhenInRom
                    </span>
                  )}
                </div>
                <div className="flex items-center gap-2">
                  {info?.isPortableMode && !isDefaultPortableVault && (
                    <button
                      type="button"
                      onClick={() => setCustomVaultFolder(null)}
                      className="text-[11px] text-indigo-400 hover:text-indigo-300 inline-flex items-center gap-1 cursor-pointer"
                    >
                      <RotateCcw className="w-3 h-3" />
                      Reset to Portable
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => void handlePickVaultFolder()}
                    className="px-2.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1.5 cursor-pointer"
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                    Change Folder
                  </button>
                </div>
              </div>
              <div className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle font-mono text-xs text-ink-primary truncate">
                {vaultFolder || "ROMs"}
              </div>
              <p className="text-[11px] text-ink-muted">
                {info?.isPortableMode
                  ? "Moving the WhenInRom folder or USB drive automatically updates your portable library paths on startup."
                  : "Installed builds default to your Documents folder so app upgrades never touch your ROMs."}
              </p>
            </div>

            <div className="rounded-xl border border-border-subtle bg-surface-elevated p-4 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="text-xs font-semibold text-ink-primary">
                    Import from an existing folder right after setup (optional)
                  </div>
                  <p className="text-[11px] text-ink-secondary mt-0.5">
                    Opens the Import Review overlay in safe{" "}
                    <strong className="text-ink-primary">Copy</strong> mode so you can choose
                    Copy/Move, Unzip, Rename, and 1G1R filtering before touching any files.
                  </p>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  {importSourceFolder && (
                    <button
                      type="button"
                      onClick={() => setImportSourceFolder(null)}
                      className="p-1.5 rounded-lg text-ink-muted hover:text-ink-primary hover:bg-surface-hover cursor-pointer"
                      title="Clear import folder"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => void handlePickImportSource()}
                    className="px-2.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1.5 cursor-pointer"
                  >
                    <FolderSearch className="w-3.5 h-3.5" />
                    {importSourceFolder ? "Change Source" : "Pick Folder..."}
                  </button>
                </div>
              </div>
              {importSourceFolder && (
                <div className="px-3 py-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 font-mono text-[11px] text-emerald-400 truncate">
                  Will open in Import Review: {importSourceFolder}
                </div>
              )}
            </div>

            <div className="flex items-center justify-between pt-2">
              <button
                type="button"
                onClick={() => setStep("welcome")}
                className="px-3 py-2 rounded-lg text-xs text-ink-secondary hover:text-ink-primary flex items-center gap-1.5 cursor-pointer"
              >
                <ArrowLeft className="w-3.5 h-3.5" />
                Back
              </button>
              <button
                type="button"
                onClick={() => setStep("regions")}
                className="px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer"
              >
                Next: Region Preference
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        )}

        {step === "existing_review" && folderPreview && (
          <div className="space-y-5">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div className="space-y-1">
                <h2 className="text-lg font-semibold text-ink-primary flex items-center gap-2">
                  <HardDrive className="w-5 h-5 text-emerald-500" />
                  Link Your Existing Console Folders
                </h2>
                <p className="text-xs text-ink-secondary">
                  Tracking in place inside{" "}
                  <span className="text-ink-primary font-medium">{folderPreview.mainFolder}</span>.
                  Every file stays right where it is.
                </p>
              </div>
              <button
                type="button"
                onClick={() => void handlePickExistingFolder()}
                className="px-2.5 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1.5 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                Change Folder
              </button>
            </div>

            <div className="max-h-64 overflow-y-auto rounded-xl border border-border-subtle bg-surface-base p-3 space-y-3">
              {folderPreview.matched.length > 0 && (
                <div className="space-y-1.5">
                  <div className="text-[11px] font-semibold text-ink-secondary px-1">
                    Recognized console folders ({folderPreview.matched.length})
                  </div>
                  {folderPreview.matched.map((m) => {
                    const checked = !!includedMatchedPaths[m.folderPath];
                    return (
                      <label
                        key={m.folderPath}
                        className="flex items-center justify-between gap-3 px-2.5 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs cursor-pointer"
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
                            className="rounded border-border-strong accent-indigo-600"
                          />
                          <span className="text-ink-primary font-medium truncate">
                            {m.systemName ?? m.folderName}
                          </span>
                          <span className="text-ink-muted truncate">({m.folderName})</span>
                        </span>
                        <span
                          className={`text-[10px] shrink-0 ${
                            m.hasFiles ? "text-emerald-500" : "text-ink-muted"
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
                  <div className="text-[11px] font-semibold text-amber-500 px-1">
                    Unrecognized folders ({folderPreview.unmatched.length}) — map or skip
                  </div>
                  {folderPreview.unmatched.map((u) => {
                    const currentVal = unmatchedMappings[u.folderPath] ?? "";
                    return (
                      <div
                        key={u.folderPath}
                        className="flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs"
                      >
                        <span className="text-ink-primary truncate">
                          {u.folderName}{" "}
                          <span className="text-ink-muted">
                            ({u.hasFiles ? "has files" : "empty"})
                          </span>
                        </span>
                        <select
                          value={currentVal}
                          onChange={(e) =>
                            setUnmatchedMappings((prev) => ({
                              ...prev,
                              [u.folderPath]: e.target.value,
                            }))
                          }
                          className="px-2 py-1 rounded bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
                        >
                          <option value="">Skip folder</option>
                          <optgroup label="Popular Consoles">
                            {coreCatalog.map((c) => {
                              const taken = usedCatalogIds.has(c.id) && currentVal !== c.id;
                              return (
                                <option key={c.id} value={c.id} disabled={taken}>
                                  {c.systemName}
                                  {taken ? " (already mapped)" : ""}
                                </option>
                              );
                            })}
                          </optgroup>
                          {extendedCatalog.length > 0 && (
                            <optgroup label="All Other Supported Systems (Libretro-DB)">
                              {extendedCatalog.map((c) => {
                                const taken = usedCatalogIds.has(c.id) && currentVal !== c.id;
                                return (
                                  <option key={c.id} value={c.id} disabled={taken}>
                                    {c.systemName}
                                    {taken ? " (already mapped)" : ""}
                                  </option>
                                );
                              })}
                            </optgroup>
                          )}
                        </select>
                      </div>
                    );
                  })}
                </div>
              )}

              {folderPreview.matched.length === 0 && folderPreview.unmatched.length === 0 && (
                <div className="py-6 px-4 text-center space-y-3">
                  <p className="text-xs text-ink-secondary">
                    No console subfolders were found in this folder. If all your ROMs are in one
                    flat folder, WhenInRom can create a Managed Library and sort them for you.
                  </p>
                  <button
                    type="button"
                    onClick={handleSwitchFlatToManaged}
                    className="px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
                  >
                    <Sparkles className="w-3.5 h-3.5" />
                    Switch to Managed Library &amp; Import This Folder
                  </button>
                </div>
              )}
            </div>

            <div className="flex items-center justify-between pt-2">
              <button
                type="button"
                onClick={() => setStep("welcome")}
                className="px-3 py-2 rounded-lg text-xs text-ink-secondary hover:text-ink-primary flex items-center gap-1.5 cursor-pointer"
              >
                <ArrowLeft className="w-3.5 h-3.5" />
                Back
              </button>
              <div className="flex items-center gap-3">
                <span className="text-xs text-ink-secondary">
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
              <h2 className="text-lg font-semibold text-ink-primary flex items-center gap-2">
                <Globe className="w-5 h-5 text-indigo-400" />
                How should we handle regional versions?
              </h2>
              <p className="text-xs text-ink-secondary leading-relaxed">
                {branch === "managed" ? (
                  <>
                    Vault:{" "}
                    <code className="px-1.5 py-0.5 rounded bg-surface-base border border-border-subtle text-ink-primary">
                      {vaultFolder || "ROMs"}
                    </code>{" "}
                    ({coreCount} popular console lists).{" "}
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
                    : "bg-surface-elevated border-border-subtle hover:border-border-strong"
                }`}
              >
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-xs font-semibold text-ink-primary">
                      Track one version per game (Recommended)
                    </div>
                    <div className="text-[11px] text-ink-secondary mt-0.5">
                      Hides duplicate regional releases and picks your preferred region first.
                    </div>
                  </div>
                  {oneG1rEnabled && <Check className="w-4 h-4 text-indigo-400 shrink-0" />}
                </div>

                {oneG1rEnabled && (
                  <div className="space-y-3 pt-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-[11px] text-ink-secondary mr-1">Preferred region:</span>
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
                              : "bg-surface-base border-border-subtle text-ink-secondary hover:border-border-strong"
                          }`}
                        >
                          {preset.label}
                        </button>
                      ))}
                    </div>

                    <label
                      onClick={(e) => e.stopPropagation()}
                      className="flex items-start gap-2.5 p-2.5 rounded-lg bg-surface-base border border-border-subtle cursor-pointer"
                    >
                      <input
                        type="checkbox"
                        checked={oneG1rFilterImports}
                        onChange={(e) => setOneG1rFilterImports(e.target.checked)}
                        className="mt-0.5 rounded border-border-strong accent-indigo-600"
                      />
                      <div>
                        <div className="text-xs font-medium text-ink-primary">
                          Also apply this filter when importing ROMs
                        </div>
                        <div className="text-[11px] text-ink-secondary mt-0.5">
                          Defaults the Import Review overlay to only import your preferred region
                          and newest revision per game.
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
                    : "bg-surface-elevated border-border-subtle hover:border-border-strong"
                }`}
              >
                <div>
                  <div className="text-xs font-semibold text-ink-primary">
                    Track every regional release
                  </div>
                  <div className="text-[11px] text-ink-secondary mt-0.5">
                    Shows all USA, Europe, Japan, and other regional dumps for full-set collecting.
                  </div>
                </div>
                {!oneG1rEnabled && <Check className="w-4 h-4 text-indigo-400 shrink-0" />}
              </button>
            </div>

            {info && (!info.sevenZipFound || !info.chdmanFound) && (
              <div className="px-3.5 py-2.5 rounded-xl bg-surface-base border border-border-subtle text-[11px] text-ink-secondary flex items-start gap-2.5">
                <FileArchive className="w-4 h-4 text-ink-muted shrink-0 mt-0.5" />
                <span>
                  Optional tools:{" "}
                  {!info.sevenZipFound && (
                    <span>
                      <strong className="text-ink-primary">7-Zip</strong> wasn&apos;t auto-detected
                      (only needed for <code className="text-ink-primary">.rar</code> or encrypted{" "}
                      <code className="text-ink-primary">.7z</code> archives).{" "}
                    </span>
                  )}
                  {!info.chdmanFound && (
                    <span>
                      <strong className="text-ink-primary">chdman</strong> can be 1-click installed
                      in Settings for deep <code className="text-ink-primary">.chd</code>{" "}
                      verification &amp; conversion.{" "}
                    </span>
                  )}
                  You can configure them anytime in Settings.
                </span>
              </div>
            )}

            <div className="flex items-center justify-between pt-2">
              <button
                type="button"
                onClick={() => setStep(branch === "managed" ? "managed_config" : "existing_review")}
                className="px-3 py-2 rounded-lg text-xs text-ink-secondary hover:text-ink-primary flex items-center gap-1.5 cursor-pointer"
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
                {branch === "managed" && importSourceFolder
                  ? "Set Up & Review Import"
                  : "Set Up My Collection"}
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        )}

        {step === "running" && (
          <div className="py-8 text-center space-y-5">
            <Loader2 className="w-8 h-8 mx-auto text-indigo-400 animate-spin" />
            <div className="space-y-1">
              <h2 className="text-base font-semibold text-ink-primary">
                Setting up your collection...
              </h2>
              <p className="text-xs text-ink-secondary">
                {scanProgress
                  ? `${scanProgress.phase === "downloading DAT" ? "Downloading game list" : scanProgress.phase === "parsing DAT" ? "Loading game list" : "Scanning"}: ${scanProgress.systemName} (${scanProgress.current}/${scanProgress.total})`
                  : "Preparing library and loading game lists..."}
              </p>
              {scanProgress?.currentFile && (
                <p className="text-[11px] text-ink-muted truncate max-w-md mx-auto">
                  {scanProgress.currentFile}
                </p>
              )}
            </div>
            <button
              type="button"
              onClick={() => void handleCancelOperation()}
              className="px-4 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs text-ink-secondary cursor-pointer"
            >
              Cancel
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
