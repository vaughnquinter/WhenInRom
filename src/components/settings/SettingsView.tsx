import { type FormEvent, useEffect, useRef, useState } from "react";
import { AlertCircle, Check, FolderOpen, Save } from "lucide-react";
import { pickFolder } from "../../api/dialogs";
import { parseAppError, tauriApi } from "../../api/tauri";
import { useAppContext } from "../../state/context";
import type { AppSettings } from "../../types";
import { DatManagementSection } from "./DatManagementSection";
import { GeneralPathsSection } from "./GeneralPathsSection";
import { IntegrationsSection } from "./IntegrationsSection";
import { OrganizerSection } from "./OrganizerSection";

type SettingsSection = "dats" | "organizer" | "general" | "integrations";

export function SettingsView() {
  const {
    showEmptyFolders,
    oneG1rEnabled,
    isScanning,
    handleToggleShowEmpty,
    handleToggleOneG1r,
    refreshCollection,
    openOrganizeModal,
    setPreloadOpen,
    handleImportDats,
    handleImportDatPackZip,
    handleImportDatPackFolder,
    handleRefreshAllDats,
  } = useAppContext();

  const [settings, setSettings] = useState<AppSettings>({
    sevenZipPath: "",
    chdmanPath: "",
    raUsername: "",
    raApiKey: "",
    mainRomFolder: "",
    hideEmptyConsoles: false,
    oneG1rEnabled: false,
    oneG1rRegionOrder: "USA,World,Europe,Japan,Other",
    oneG1rFilterImports: false,
  });
  const [saved, setSaved] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [activeSection, setActiveSection] = useState<SettingsSection>("dats");
  const savedTimerRef = useRef<number | null>(null);

  useEffect(() => {
    let active = true;
    tauriApi
      .getSettings()
      .then((loaded) => {
        if (active) setSettings(loaded);
      })
      .catch((e) => {
        if (active) setFormError(parseAppError(e).message);
      });
    return () => {
      active = false;
      if (savedTimerRef.current !== null) {
        window.clearTimeout(savedTimerRef.current);
      }
    };
  }, []);

  const handlePickMainFolder = async () => {
    setFormError(null);
    try {
      const folder = await pickFolder("Select Main ROMs Folder");
      if (!folder) return;
      const updated = { ...settings, mainRomFolder: folder };
      setSettings(updated);
      await tauriApi.saveSettings({
        ...updated,
        hideEmptyConsoles: !showEmptyFolders,
        oneG1rEnabled,
      });
    } catch (e) {
      setFormError(parseAppError(e).message);
    }
  };

  const handleToggleHideEmpty = (hide: boolean) => {
    setSettings((prev) => ({ ...prev, hideEmptyConsoles: hide }));
    void handleToggleShowEmpty(!hide);
  };

  const handleToggle1G1R = (enabled: boolean) => {
    setSettings((prev) => ({ ...prev, oneG1rEnabled: enabled }));
    void handleToggleOneG1r(enabled);
  };

  const handleToggle1G1RFilterImports = (enabled: boolean) => {
    setFormError(null);
    const updated = { ...settings, oneG1rFilterImports: enabled };
    setSettings(updated);
    void tauriApi
      .saveSettings({
        ...updated,
        hideEmptyConsoles: !showEmptyFolders,
        oneG1rEnabled,
      })
      .catch((e) => setFormError(parseAppError(e).message));
  };

  const handleSave = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);
    try {
      await tauriApi.saveSettings({
        ...settings,
        hideEmptyConsoles: !showEmptyFolders,
        oneG1rEnabled,
      });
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
    <div className="p-6 lg:p-8 max-w-3xl mx-auto space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-xl font-semibold tracking-tight text-zinc-100">
            Settings &amp; Tools
          </h2>
          <p className="text-xs text-zinc-400 mt-1">
            Manage DATs, organize folders, configure 1G1R &amp; archive helpers
          </p>
        </div>

        <div className="flex items-center rounded-xl bg-surface-elevated border border-border-subtle p-1 text-xs">
          {(
            [
              { id: "dats", label: "DATs" },
              { id: "organizer", label: "Organizer" },
              { id: "general", label: "1G1R & Paths" },
              { id: "integrations", label: "Integrations" },
            ] as const
          ).map((tab) => (
            <button
              key={tab.id}
              type="button"
              onClick={() => setActiveSection(tab.id)}
              className={`px-3 py-1.5 rounded-lg font-medium transition-colors cursor-pointer ${
                activeSection === tab.id
                  ? "bg-zinc-800 text-zinc-100"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>
      </div>

      {formError && (
        <div className="px-4 py-2.5 rounded-xl bg-rose-950/70 border border-rose-800/60 text-rose-200 text-xs flex items-center gap-2">
          <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
          <span>{formError}</span>
        </div>
      )}

      {activeSection === "dats" && (
        <DatManagementSection
          isScanning={isScanning}
          onOpenPreload={() => setPreloadOpen(true)}
          onImportDats={() => void handleImportDats()}
          onImportDatPackZip={() => void handleImportDatPackZip()}
          onImportDatPackFolder={() => void handleImportDatPackFolder()}
          onRefreshAllDats={() => void handleRefreshAllDats()}
        />
      )}

      {activeSection === "organizer" && (
        <OrganizerSection
          mainRomFolder={settings.mainRomFolder}
          showEmptyFolders={showEmptyFolders}
          isScanning={isScanning}
          hasMainFolder={hasMainFolder}
          onChangeMainFolder={(value) => setSettings((prev) => ({ ...prev, mainRomFolder: value }))}
          onPickMainFolder={() => void handlePickMainFolder()}
          onToggleHideEmpty={handleToggleHideEmpty}
          onOrganize={(options, title, description, alsoHideEmpty) =>
            void openOrganizeModal(options, title, description, alsoHideEmpty)
          }
        />
      )}

      <form onSubmit={(e) => void handleSave(e)} className="space-y-6">
        {activeSection === "general" && (
          <GeneralPathsSection
            oneG1rEnabled={oneG1rEnabled}
            oneG1rFilterImports={settings.oneG1rFilterImports}
            oneG1rRegionOrder={settings.oneG1rRegionOrder}
            sevenZipPath={settings.sevenZipPath}
            chdmanPath={settings.chdmanPath}
            onToggle1G1R={handleToggle1G1R}
            onToggle1G1RFilterImports={handleToggle1G1RFilterImports}
            onChangeRegionOrder={(value) =>
              setSettings((prev) => ({ ...prev, oneG1rRegionOrder: value }))
            }
            onChangeSevenZipPath={(value) =>
              setSettings((prev) => ({ ...prev, sevenZipPath: value }))
            }
            onChangeChdmanPath={(value) => setSettings((prev) => ({ ...prev, chdmanPath: value }))}
          />
        )}

        {activeSection === "integrations" && (
          <IntegrationsSection
            raUsername={settings.raUsername}
            raApiKey={settings.raApiKey}
            onChangeUsername={(value) => setSettings((prev) => ({ ...prev, raUsername: value }))}
            onChangeApiKey={(value) => setSettings((prev) => ({ ...prev, raApiKey: value }))}
          />
        )}

        <div className="flex items-center justify-between gap-3 pt-2">
          <button
            type="button"
            onClick={() => void handleOpenDataDir()}
            className="px-3.5 py-2 rounded-xl bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-zinc-300 text-xs font-medium flex items-center gap-2 transition-colors cursor-pointer"
            title="Open the portable data folder containing your database, DATs, and window state"
          >
            <FolderOpen className="w-4 h-4 text-zinc-400" />
            Open Data Folder
          </button>

          <button
            type="submit"
            className="px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium flex items-center gap-2 transition-colors cursor-pointer"
          >
            {saved ? (
              <>
                <Check className="w-4 h-4" />
                Saved
              </>
            ) : (
              <>
                <Save className="w-4 h-4" />
                Save Settings
              </>
            )}
          </button>
        </div>
      </form>
    </div>
  );
}
