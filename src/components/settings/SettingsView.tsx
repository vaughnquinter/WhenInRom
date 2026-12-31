import { type FormEvent, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertCircle,
  Check,
  ClipboardCopy,
  Database,
  Download,
  FileDown,
  FolderOpen,
  Gamepad2,
  Palette,
  Plug,
  RefreshCw,
  Save,
  ShieldAlert,
  Sliders,
} from "lucide-react";
import { pickFolder, pickSaveDiagnosticsPath } from "../../api/dialogs";
import { parseAppError, tauriApi } from "../../api/tauri";
import { findInboxFolderConflict } from "../../domain/paths";
import { useAppContext } from "../../state/context";
import type { AppSettings, LibraryMode, OnboardingInfo, UpdateCheckResult } from "../../types";
import { AppearanceSection } from "./AppearanceSection";
import { DatManagementSection } from "./DatManagementSection";
import { EmulatorsSection } from "./EmulatorsSection";
import { GeneralPathsSection } from "./GeneralPathsSection";
import { IntegrationsSection } from "./IntegrationsSection";
import { OrganizerSection } from "./OrganizerSection";

type SettingsSection =
  "organizer" | "dats" | "emulators" | "general" | "integrations" | "appearance" | "diagnostics";

const NAV_ITEMS: Array<{
  id: SettingsSection;
  label: string;
  icon: typeof FolderOpen;
}> = [
  { id: "organizer", label: "Library & Folders", icon: FolderOpen },
  { id: "dats", label: "DAT Catalog", icon: Database },
  { id: "emulators", label: "Emulators", icon: Gamepad2 },
  { id: "general", label: "1G1R & Tools", icon: Sliders },
  { id: "integrations", label: "Integrations", icon: Plug },
  { id: "appearance", label: "Appearance", icon: Palette },
  { id: "diagnostics", label: "Diagnostics & Updates", icon: ShieldAlert },
];

const DEFAULT_SETTINGS: AppSettings = {
  sevenZipPath: "",
  chdmanPath: "",
  dolphinToolPath: "",
  raUsername: "",
  raApiKey: "",
  screenscraperUsername: "",
  screenscraperPassword: "",
  screenscraperDevId: "",
  screenscraperDevPassword: "",
  igdbClientId: "",
  igdbClientSecret: "",
  mainRomFolder: "",
  libraryMode: "managed",
  hideEmptyConsoles: false,
  oneG1rEnabled: false,
  oneG1rRegionOrder: "USA,World,Europe,Japan,Other",
  oneG1rFilterImports: false,
  inboxFolder: "",
  inboxMode: "off",
  theme: "dark",
  density: "comfortable",
  datUpdateFrequency: "manual",
  autoFetchBoxart: false,
  autoCheckAppUpdates: false,
};

export function SettingsView() {
  const {
    systems,
    showEmptyFolders,
    oneG1rEnabled,
    isScanning,
    ingesting,
    ingestPaths,
    handleToggleShowEmpty,
    handleToggleOneG1r,
    refreshCollection,
    openOrganizeModal,
    setPreloadOpen,
    setExternalFolderModalOpen,
    handleRevealInExplorer,
    handleImportDats,
    handleImportDatPackZip,
    handleImportDatPackFolder,
    handleRefreshAllDats,
  } = useAppContext();

  const linkedFolders = useMemo(
    () => systems.map((s) => s.romFolder).filter((f): f is string => Boolean(f && f.trim())),
    [systems]
  );

  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [savedSnapshot, setSavedSnapshot] = useState<AppSettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [onboardingInfo, setOnboardingInfo] = useState<OnboardingInfo | null>(null);
  const [formError, setFormError] = useState<string | null>(null);
  const [activeSection, setActiveSection] = useState<SettingsSection>("organizer");
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [diagCopied, setDiagCopied] = useState(false);
  const savedTimerRef = useRef<number | null>(null);

  useEffect(() => {
    let active = true;
    tauriApi
      .getSettings()
      .then((loaded) => {
        if (!active) return;
        setSettings(loaded);
        setSavedSnapshot(loaded);
      })
      .catch((e) => {
        if (active) setFormError(parseAppError(e).message);
      });
    tauriApi
      .getOnboardingInfo()
      .then((info) => {
        if (active) setOnboardingInfo(info);
      })
      .catch(() => {});
    return () => {
      active = false;
      if (savedTimerRef.current !== null) {
        window.clearTimeout(savedTimerRef.current);
      }
    };
  }, []);

  const isDirty = useMemo(
    () => savedSnapshot !== null && JSON.stringify(settings) !== JSON.stringify(savedSnapshot),
    [settings, savedSnapshot]
  );

  const persistInstant = (updated: AppSettings) => {
    setFormError(null);
    setSettings(updated);
    const payload = {
      ...updated,
      hideEmptyConsoles: !showEmptyFolders,
      oneG1rEnabled,
    };
    void tauriApi
      .saveSettings(payload)
      .then(() => {
        setSavedSnapshot(payload);
        return refreshCollection();
      })
      .catch((e) => setFormError(parseAppError(e).message));
  };

  const handleChangeLibraryMode = (mode: LibraryMode) => {
    persistInstant({ ...settings, libraryMode: mode });
  };

  const handleResetToPortableRoms = () => {
    if (!onboardingInfo?.portableRomsPath) return;
    persistInstant({
      ...settings,
      libraryMode: "managed",
      mainRomFolder: onboardingInfo.portableRomsPath,
    });
  };

  const handlePickMainFolder = async () => {
    setFormError(null);
    try {
      const folder = await pickFolder("Select Main ROMs Folder");
      if (!folder) return;
      const updated = { ...settings, mainRomFolder: folder };
      setSettings(updated);
      const payload = {
        ...updated,
        hideEmptyConsoles: !showEmptyFolders,
        oneG1rEnabled,
      };
      await tauriApi.saveSettings(payload);
      setSavedSnapshot(payload);
    } catch (e) {
      setFormError(parseAppError(e).message);
    }
  };

  const handleToggleHideEmpty = (hide: boolean) => {
    setSettings((prev) => ({ ...prev, hideEmptyConsoles: hide }));
    setSavedSnapshot((prev) => (prev ? { ...prev, hideEmptyConsoles: hide } : prev));
    void handleToggleShowEmpty(!hide);
  };

  const handleToggle1G1R = (enabled: boolean) => {
    setSettings((prev) => ({ ...prev, oneG1rEnabled: enabled }));
    setSavedSnapshot((prev) => (prev ? { ...prev, oneG1rEnabled: enabled } : prev));
    void handleToggleOneG1r(enabled);
  };

  const handleToggle1G1RFilterImports = (enabled: boolean) => {
    persistInstant({ ...settings, oneG1rFilterImports: enabled });
  };

  const handleSave = async (e?: FormEvent) => {
    e?.preventDefault();
    setFormError(null);
    if ((settings.inboxMode ?? "off") !== "off" && (settings.inboxFolder ?? "").trim()) {
      const conflict = findInboxFolderConflict(
        settings.inboxFolder ?? "",
        settings.mainRomFolder,
        linkedFolders
      );
      if (conflict) {
        setFormError(
          `Downloads Inbox overlaps "${conflict}". Pick a separate downloads folder outside your ROM library.`
        );
        return;
      }
    }
    try {
      const payload = {
        ...settings,
        hideEmptyConsoles: !showEmptyFolders,
        oneG1rEnabled,
      };
      await tauriApi.saveSettings(payload);
      setSavedSnapshot(payload);
      await refreshCollection();
      setSaved(true);
      if (savedTimerRef.current !== null) {
        window.clearTimeout(savedTimerRef.current);
      }
      savedTimerRef.current = window.setTimeout(() => {
        savedTimerRef.current = null;
        setSaved(false);
      }, 2000);
    } catch (err) {
      setFormError(parseAppError(err).message);
    }
  };

  const handleDiscard = () => {
    if (!savedSnapshot) return;
    setSettings(savedSnapshot);
    setFormError(null);
  };

  const handleOpenDataDir = async () => {
    setFormError(null);
    try {
      await tauriApi.openDataDir();
    } catch (e) {
      setFormError(parseAppError(e).message);
    }
  };

  const hasMainFolder = settings.mainRomFolder.trim().length > 0;

  return (
    <div className="h-full flex flex-col">
      <div className="flex-1 min-h-0 flex flex-col md:flex-row">
        {/* Left Vertical Navigation Rail */}
        <aside className="md:w-56 shrink-0 border-b md:border-b-0 md:border-r border-border-subtle bg-surface-elevated/50 p-4 md:p-5 flex flex-col gap-4">
          <div className="hidden md:block px-2">
            <h2 className="text-base font-semibold tracking-tight text-ink-primary">Settings</h2>
            <p className="text-[11px] text-ink-muted mt-0.5">Configure library &amp; tools</p>
          </div>

          <nav
            aria-label="Settings sections"
            className="flex md:flex-col gap-1 overflow-x-auto md:overflow-visible"
          >
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const active = activeSection === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setActiveSection(item.id)}
                  className={`px-3 py-2 rounded-xl text-xs font-medium flex items-center gap-2.5 transition-colors cursor-pointer shrink-0 text-left ${
                    active
                      ? "bg-indigo-500/15 text-indigo-400"
                      : "text-ink-secondary hover:bg-surface-hover hover:text-ink-primary"
                  }`}
                >
                  <Icon className="w-4 h-4 shrink-0" />
                  <span className="truncate">{item.label}</span>
                </button>
              );
            })}
          </nav>

          <div className="hidden md:block mt-auto pt-3 border-t border-border-subtle">
            <button
              type="button"
              onClick={() => void handleOpenDataDir()}
              className="w-full px-3 py-2 rounded-xl text-xs font-medium text-ink-muted hover:text-ink-primary hover:bg-surface-hover flex items-center gap-2 transition-colors cursor-pointer"
              title="Open portable data folder containing your database, DATs, and window state"
            >
              <FolderOpen className="w-3.5 h-3.5 shrink-0" />
              Open Data Folder
            </button>
          </div>
        </aside>

        {/* Right Content Pane */}
        <div className="flex-1 min-w-0 overflow-y-auto p-6 lg:p-8">
          <form onSubmit={(e) => void handleSave(e)} className="max-w-2xl space-y-5">
            {formError && (
              <div className="px-4 py-2.5 rounded-xl bg-rose-500/15 border border-rose-500/35 text-rose-500 text-xs flex items-center gap-2">
                <AlertCircle className="w-4 h-4 shrink-0" />
                <span>{formError}</span>
              </div>
            )}

            {activeSection === "organizer" && (
              <OrganizerSection
                libraryMode={settings.libraryMode ?? "managed"}
                isPortableMode={onboardingInfo?.isPortableMode ?? false}
                portableRomsPath={onboardingInfo?.portableRomsPath ?? ""}
                mainRomFolder={settings.mainRomFolder}
                showEmptyFolders={showEmptyFolders}
                isScanning={isScanning}
                hasMainFolder={hasMainFolder}
                onChangeLibraryMode={handleChangeLibraryMode}
                onResetToPortableRoms={handleResetToPortableRoms}
                onOpenExternalFolders={() => setExternalFolderModalOpen(true)}
                onOpenFolder={(p) => void handleRevealInExplorer(p)}
                onChangeMainFolder={(value) =>
                  setSettings((prev) => ({ ...prev, mainRomFolder: value }))
                }
                onPickMainFolder={() => void handlePickMainFolder()}
                onToggleHideEmpty={handleToggleHideEmpty}
                onOrganize={(options, title, description, alsoHideEmpty) =>
                  void openOrganizeModal(options, title, description, alsoHideEmpty)
                }
              />
            )}

            {activeSection === "dats" && (
              <DatManagementSection
                isScanning={isScanning}
                datUpdateFrequency={settings.datUpdateFrequency ?? "manual"}
                onChangeDatUpdateFrequency={(value) =>
                  setSettings((prev) => ({ ...prev, datUpdateFrequency: value }))
                }
                onOpenPreload={() => setPreloadOpen(true)}
                onImportDats={() => void handleImportDats()}
                onImportDatPackZip={() => void handleImportDatPackZip()}
                onImportDatPackFolder={() => void handleImportDatPackFolder()}
                onRefreshAllDats={() => void handleRefreshAllDats()}
              />
            )}

            {activeSection === "emulators" && <EmulatorsSection systems={systems} />}

            {activeSection === "general" && (
              <GeneralPathsSection
                oneG1rEnabled={oneG1rEnabled}
                oneG1rFilterImports={settings.oneG1rFilterImports}
                oneG1rRegionOrder={settings.oneG1rRegionOrder}
                sevenZipPath={settings.sevenZipPath}
                chdmanPath={settings.chdmanPath}
                dolphinToolPath={settings.dolphinToolPath ?? ""}
                inboxFolder={settings.inboxFolder ?? ""}
                inboxMode={settings.inboxMode ?? "off"}
                mainRomFolder={settings.mainRomFolder}
                linkedFolders={linkedFolders}
                ingesting={ingesting}
                onToggle1G1R={handleToggle1G1R}
                onToggle1G1RFilterImports={handleToggle1G1RFilterImports}
                onChangeRegionOrder={(value) =>
                  setSettings((prev) => ({ ...prev, oneG1rRegionOrder: value }))
                }
                onChangeSevenZipPath={(value) =>
                  setSettings((prev) => ({ ...prev, sevenZipPath: value }))
                }
                onChangeChdmanPath={(value) =>
                  setSettings((prev) => ({ ...prev, chdmanPath: value }))
                }
                onChangeDolphinToolPath={(value) =>
                  setSettings((prev) => ({ ...prev, dolphinToolPath: value }))
                }
                onChangeInboxFolder={(value) =>
                  setSettings((prev) => ({ ...prev, inboxFolder: value }))
                }
                onChangeInboxMode={(value) =>
                  setSettings((prev) => ({ ...prev, inboxMode: value }))
                }
                onSortInboxNow={() => {
                  const folder = (settings.inboxFolder ?? "").trim();
                  if (folder) {
                    void ingestPaths([folder], { showDetails: true });
                  }
                }}
              />
            )}

            {activeSection === "appearance" && (
              <AppearanceSection
                settings={settings}
                onUpdate={(patch) => setSettings((prev) => ({ ...prev, ...patch }))}
              />
            )}

            {activeSection === "integrations" && (
              <IntegrationsSection
                raUsername={settings.raUsername}
                raApiKey={settings.raApiKey}
                screenscraperUsername={settings.screenscraperUsername ?? ""}
                screenscraperPassword={settings.screenscraperPassword ?? ""}
                screenscraperDevId={settings.screenscraperDevId ?? ""}
                screenscraperDevPassword={settings.screenscraperDevPassword ?? ""}
                igdbClientId={settings.igdbClientId ?? ""}
                igdbClientSecret={settings.igdbClientSecret ?? ""}
                autoFetchBoxart={settings.autoFetchBoxart ?? false}
                onChangeUsername={(value) =>
                  setSettings((prev) => ({ ...prev, raUsername: value }))
                }
                onChangeApiKey={(value) => setSettings((prev) => ({ ...prev, raApiKey: value }))}
                onChangeScreenscraper={(patch) => setSettings((prev) => ({ ...prev, ...patch }))}
                onChangeIgdb={(patch) => setSettings((prev) => ({ ...prev, ...patch }))}
                onChangeAutoFetchBoxart={(value) =>
                  setSettings((prev) => ({ ...prev, autoFetchBoxart: value }))
                }
                onSynced={() => void refreshCollection()}
              />
            )}

            {activeSection === "diagnostics" && (
              <div className="rounded-2xl border border-border-subtle bg-surface-card p-6 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h3 className="text-sm font-semibold text-ink-primary">
                      Diagnostics &amp; App Updates
                    </h3>
                    <p className="text-xs text-ink-secondary mt-0.5">
                      WhenInRom v1.0.0 · Rolling logs in{" "}
                      <code className="font-mono">data/logs/</code> (API keys are always redacted)
                    </p>
                  </div>
                  <label className="flex items-center gap-2 text-xs text-ink-secondary cursor-pointer">
                    <input
                      type="checkbox"
                      checked={settings.autoCheckAppUpdates ?? false}
                      onChange={(e) =>
                        setSettings((prev) => ({ ...prev, autoCheckAppUpdates: e.target.checked }))
                      }
                      className="rounded border-border-strong accent-indigo-600"
                    />
                    Auto-check updates
                  </label>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    onClick={() => {
                      void tauriApi
                        .getDiagnosticsReport()
                        .then((r) => navigator.clipboard.writeText(r.formattedText))
                        .then(() => {
                          setDiagCopied(true);
                          window.setTimeout(() => setDiagCopied(false), 1800);
                        })
                        .catch((e) => setFormError(parseAppError(e).message));
                    }}
                    className="px-3 py-1.5 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1.5 cursor-pointer"
                  >
                    {diagCopied ? (
                      <Check className="w-3.5 h-3.5 text-emerald-500" />
                    ) : (
                      <ClipboardCopy className="w-3.5 h-3.5 text-ink-muted" />
                    )}
                    {diagCopied ? "Copied" : "Copy Diagnostics"}
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      void pickSaveDiagnosticsPath()
                        .then((p) => (p ? tauriApi.exportDiagnosticsLog(p) : undefined))
                        .catch((e) => setFormError(parseAppError(e).message));
                    }}
                    className="px-3 py-1.5 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1.5 cursor-pointer"
                  >
                    <FileDown className="w-3.5 h-3.5 text-ink-muted" />
                    Export Log...
                  </button>
                  <button
                    type="button"
                    onClick={() => void tauriApi.openLogsDir()}
                    className="px-3 py-1.5 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1.5 cursor-pointer"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-ink-muted" />
                    Open Logs Folder
                  </button>
                  <button
                    type="button"
                    disabled={checkingUpdates}
                    onClick={() => {
                      setCheckingUpdates(true);
                      setFormError(null);
                      void tauriApi
                        .checkAppUpdates()
                        .then((res) => setUpdateResult(res))
                        .catch((e) => setFormError(parseAppError(e).message))
                        .finally(() => setCheckingUpdates(false));
                    }}
                    className="px-3 py-1.5 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                  >
                    <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdates ? "animate-spin" : ""}`} />
                    Check for App Updates
                  </button>
                </div>

                {updateResult && (
                  <div className="px-3 py-2 rounded-xl bg-surface-base border border-border-subtle text-xs flex flex-wrap items-center justify-between gap-2">
                    <span className="text-ink-secondary">
                      {updateResult.updateAvailable
                        ? `Update available: v${updateResult.latestVersion} (current v${updateResult.currentVersion})`
                        : `You are up to date (v${updateResult.currentVersion}).`}
                    </span>
                    {updateResult.updateAvailable && updateResult.releaseUrl && (
                      <button
                        type="button"
                        onClick={() => void tauriApi.openExternalUrl(updateResult.releaseUrl!)}
                        className="text-indigo-400 hover:text-indigo-300 font-medium inline-flex items-center gap-1 cursor-pointer"
                      >
                        <Download className="w-3 h-3" />
                        View Release
                      </button>
                    )}
                  </div>
                )}
              </div>
            )}
          </form>
        </div>
      </div>

      {/* Contextual Sticky Save Bar (shown only when dirty or just saved) */}
      {(isDirty || saved) && (
        <div className="shrink-0 border-t border-border-strong bg-surface-elevated/95 backdrop-blur px-6 py-3 flex items-center justify-between gap-4">
          <div className="text-xs font-medium flex items-center gap-2">
            {saved && !isDirty ? (
              <>
                <Check className="w-4 h-4 text-emerald-500" />
                <span className="text-emerald-500">Settings saved</span>
              </>
            ) : (
              <span className="text-ink-secondary">You have unsaved settings changes</span>
            )}
          </div>
          {isDirty && (
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={handleDiscard}
                className="px-3 py-1.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-secondary hover:text-ink-primary cursor-pointer"
              >
                Discard
              </button>
              <button
                type="button"
                onClick={() => void handleSave()}
                className="px-4 py-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
              >
                <Save className="w-3.5 h-3.5" />
                Save Changes
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
