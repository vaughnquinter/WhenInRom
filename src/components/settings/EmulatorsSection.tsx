import { useEffect, useState } from "react";
import { FolderOpen, Gamepad2, Loader2, Plus, Search, Star, Trash2 } from "lucide-react";
import { pickCoreFile, pickExecutable } from "../../api/dialogs";
import { parseAppError, tauriApi } from "../../api/tauri";
import type {
  DetectedEmulatorView,
  EmulatorPresetView,
  EmulatorProfileView,
  SystemSummary,
} from "../../types";

interface EmulatorsSectionProps {
  systems: SystemSummary[];
}

export function EmulatorsSection({ systems }: EmulatorsSectionProps) {
  const [profiles, setProfiles] = useState<EmulatorProfileView[]>([]);
  const [presets, setPresets] = useState<EmulatorPresetView[]>([]);
  const [detected, setDetected] = useState<DetectedEmulatorView[]>([]);
  const [detecting, setDetecting] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [selectedSystemId, setSelectedSystemId] = useState<number>(systems[0]?.id ?? 0);
  const [name, setName] = useState("");
  const [exePath, setExePath] = useState("");
  const [corePath, setCorePath] = useState("");
  const [argsTemplate, setArgsTemplate] = useState('"{rom}"');
  const [extractArchives, setExtractArchives] = useState(false);
  const [isDefault, setIsDefault] = useState(true);
  const [saving, setSaving] = useState(false);

  const reload = async () => {
    try {
      const [pList, prList] = await Promise.all([
        tauriApi.listEmulatorProfiles(),
        tauriApi.getEmulatorPresets(),
      ]);
      setProfiles(pList);
      setPresets(prList);
    } catch (e) {
      setError(parseAppError(e).message);
    }
  };

  useEffect(() => {
    let active = true;
    void Promise.all([tauriApi.listEmulatorProfiles(), tauriApi.getEmulatorPresets()])
      .then(([pList, prList]) => {
        if (!active) return;
        setProfiles(pList);
        setPresets(prList);
      })
      .catch((e) => {
        if (active) setError(parseAppError(e).message);
      });
    return () => {
      active = false;
    };
  }, []);

  const handleApplyPreset = (presetId: string) => {
    const preset = presets.find((p) => p.id === presetId);
    if (!preset) return;
    setName(preset.name);
    setArgsTemplate(preset.argsTemplate);
    setExtractArchives(preset.extractArchives);
  };

  const handleAutodetect = async () => {
    setDetecting(true);
    setError(null);
    setMessage(null);
    try {
      const found = await tauriApi.autodetectEmulators();
      setDetected(found);
      setMessage(
        found.length > 0
          ? `Detected ${found.length} emulator(s) on this machine.`
          : "No emulators found in standard paths. Browse manually below."
      );
    } catch (e) {
      setError(parseAppError(e).message);
    } finally {
      setDetecting(false);
    }
  };

  const handleSaveProfile = async () => {
    if (!selectedSystemId) {
      setError("Select a system first.");
      return;
    }
    setSaving(true);
    setError(null);
    setMessage(null);
    try {
      await tauriApi.saveEmulatorProfile({
        systemId: selectedSystemId,
        name,
        exePath,
        corePath: corePath.trim() || null,
        argsTemplate,
        extractArchives,
        isDefault,
      });
      setName("");
      setExePath("");
      setCorePath("");
      setArgsTemplate('"{rom}"');
      setMessage("Emulator profile saved.");
      await reload();
    } catch (e) {
      setError(parseAppError(e).message);
    } finally {
      setSaving(false);
    }
  };

  const handleSetDefault = async (p: EmulatorProfileView) => {
    try {
      await tauriApi.setDefaultEmulatorProfile(p.systemId, p.id);
      await reload();
    } catch (e) {
      setError(parseAppError(e).message);
    }
  };

  const handleDelete = async (id: number) => {
    try {
      await tauriApi.deleteEmulatorProfile(id);
      await reload();
    } catch (e) {
      setError(parseAppError(e).message);
    }
  };

  const systemNameById = new Map(systems.map((s) => [s.id, s.name]));

  return (
    <div className="space-y-5">
      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Gamepad2 className="w-4 h-4 text-indigo-400" />
            <h3 className="text-sm font-semibold text-ink-primary">
              Emulator Profiles &amp; Unified Launching
            </h3>
          </div>
          <button
            type="button"
            disabled={detecting}
            onClick={() => void handleAutodetect()}
            className="px-3 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            {detecting ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Search className="w-3.5 h-3.5" />
            )}
            Auto-Detect Emulators
          </button>
        </div>

        <p className="text-xs text-ink-secondary leading-relaxed">
          Link RetroArch cores or standalone emulators (Dolphin, PCSX2, DuckStation, ares, Mesen,
          mGBA, etc.) per system. Placeholders:{" "}
          <code className="font-mono text-ink-primary">{`{rom}`}</code>,{" "}
          <code className="font-mono text-ink-primary">{`{core}`}</code>,{" "}
          <code className="font-mono text-ink-primary">{`{rom_dir}`}</code>,{" "}
          <code className="font-mono text-ink-primary">{`{rom_stem}`}</code>.
        </p>

        {detected.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {detected.map((d) => (
              <button
                key={`${d.presetId}:${d.exePath}`}
                type="button"
                onClick={() => {
                  setName(d.name);
                  setExePath(d.exePath);
                  setArgsTemplate(d.argsTemplate);
                  setExtractArchives(d.extractArchives);
                  const matchingSys = systems.find(
                    (s) => s.catalogId && d.catalogIds.includes(s.catalogId)
                  );
                  if (matchingSys) setSelectedSystemId(matchingSys.id);
                }}
                className="px-2.5 py-1 rounded-lg bg-emerald-500/10 hover:bg-emerald-500/20 border border-emerald-500/30 text-emerald-400 text-[11px] font-medium cursor-pointer"
                title={d.exePath}
              >
                Use {d.name}
              </button>
            ))}
          </div>
        )}

        {error && <p className="text-xs text-rose-400">{error}</p>}
        {message && <p className="text-xs text-emerald-400">{message}</p>}

        {/* Add Profile Form */}
        <div className="rounded-xl border border-border-subtle bg-surface-elevated p-4 space-y-3">
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div className="space-y-1">
              <label className="text-[11px] font-medium text-ink-secondary">System</label>
              <select
                value={selectedSystemId}
                onChange={(e) => setSelectedSystemId(Number(e.target.value))}
                className="w-full px-2.5 py-1.5 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
              >
                {systems.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name}
                  </option>
                ))}
              </select>
            </div>
            <div className="space-y-1">
              <label className="text-[11px] font-medium text-ink-secondary">Preset</label>
              <select
                defaultValue=""
                onChange={(e) => handleApplyPreset(e.target.value)}
                className="w-full px-2.5 py-1.5 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
              >
                <option value="">Choose preset (optional)</option>
                {presets.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div className="space-y-1">
              <label className="text-[11px] font-medium text-ink-secondary">Profile Name</label>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="e.g. RetroArch (Snes9x)"
                className="w-full px-3 py-1.5 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
              />
            </div>
            <div className="space-y-1">
              <label className="text-[11px] font-medium text-ink-secondary">Arguments</label>
              <input
                type="text"
                value={argsTemplate}
                onChange={(e) => setArgsTemplate(e.target.value)}
                placeholder='-L "{core}" "{rom}"'
                className="w-full px-3 py-1.5 rounded-lg bg-surface-base border border-border-subtle text-xs font-mono text-ink-primary focus:outline-none focus:border-indigo-500"
              />
            </div>
          </div>

          <div className="space-y-1">
            <label className="text-[11px] font-medium text-ink-secondary">Executable Path</label>
            <div className="flex gap-2">
              <input
                type="text"
                value={exePath}
                onChange={(e) => setExePath(e.target.value)}
                placeholder="C:\RetroArch-Win64\retroarch.exe"
                className="flex-1 px-3 py-1.5 rounded-lg bg-surface-base border border-border-subtle text-xs font-mono text-ink-primary focus:outline-none focus:border-indigo-500"
              />
              <button
                type="button"
                onClick={() => {
                  void pickExecutable("Select Emulator Executable").then((p) => {
                    if (p) setExePath(p);
                  });
                }}
                className="px-2.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1 cursor-pointer shrink-0"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                Browse
              </button>
            </div>
          </div>

          <div className="space-y-1">
            <label className="text-[11px] font-medium text-ink-secondary">
              Core Path (optional — RetroArch)
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={corePath}
                onChange={(e) => setCorePath(e.target.value)}
                placeholder="C:\RetroArch-Win64\cores\snes9x_libretro.dll"
                className="flex-1 px-3 py-1.5 rounded-lg bg-surface-base border border-border-subtle text-xs font-mono text-ink-primary focus:outline-none focus:border-indigo-500"
              />
              <button
                type="button"
                onClick={() => {
                  void pickCoreFile().then((p) => {
                    if (p) setCorePath(p);
                  });
                }}
                className="px-2.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs text-ink-primary flex items-center gap-1 cursor-pointer shrink-0"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                Browse
              </button>
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
            <div className="flex flex-wrap items-center gap-4 text-xs text-ink-secondary">
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={extractArchives}
                  onChange={(e) => setExtractArchives(e.target.checked)}
                  className="rounded border-border-strong accent-indigo-600"
                />
                Extract .zip/.7z before launch
              </label>
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={isDefault}
                  onChange={(e) => setIsDefault(e.target.checked)}
                  className="rounded border-border-strong accent-indigo-600"
                />
                Set as default for system
              </label>
            </div>
            <button
              type="button"
              disabled={saving || !name.trim() || !exePath.trim() || !selectedSystemId}
              onClick={() => void handleSaveProfile()}
              className="px-3.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              Add Profile
            </button>
          </div>
        </div>

        {/* Saved Profiles List */}
        {profiles.length > 0 && (
          <div className="space-y-2">
            {profiles.map((p) => (
              <div
                key={p.id}
                className="rounded-xl border border-border-subtle bg-surface-elevated px-3.5 py-2.5 flex items-center justify-between gap-3 text-xs"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-semibold text-ink-primary">{p.name}</span>
                    <span className="text-[11px] text-ink-muted">
                      {systemNameById.get(p.systemId) ?? `System #${p.systemId}`}
                    </span>
                    {p.isDefault && (
                      <span className="px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-400 text-[10px] font-semibold">
                        Default
                      </span>
                    )}
                  </div>
                  <p className="text-[10px] font-mono text-ink-muted truncate mt-0.5">
                    {p.exePath} {p.argsTemplate}
                  </p>
                </div>
                <div className="flex items-center gap-1 shrink-0">
                  {!p.isDefault && (
                    <button
                      type="button"
                      onClick={() => void handleSetDefault(p)}
                      title="Set as default"
                      className="p-1.5 rounded hover:bg-surface-hover text-ink-muted hover:text-amber-400 cursor-pointer"
                    >
                      <Star className="w-3.5 h-3.5" />
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => void handleDelete(p.id)}
                    title="Delete profile"
                    className="p-1.5 rounded hover:bg-rose-500/15 text-ink-muted hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
