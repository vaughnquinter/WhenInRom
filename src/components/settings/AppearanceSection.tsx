import { useEffect } from "react";
import { Monitor, Moon, Sun } from "lucide-react";
import type { AppDensity, AppSettings, AppTheme } from "../../types";

interface AppearanceSectionProps {
  settings: AppSettings;
  onUpdate: (patch: Partial<AppSettings>) => void;
}

const THEMES: Array<{ id: AppTheme; label: string; desc: string; icon: typeof Moon }> = [
  { id: "dark", label: "Obsidian Studio", desc: "Deep graphite dark chrome", icon: Moon },
  { id: "light", label: "Paper Studio", desc: "Warm alabaster light mode", icon: Sun },
  {
    id: "high-contrast",
    label: "High Contrast",
    desc: "Pure black & crisp borders",
    icon: Monitor,
  },
];

export function AppearanceSection({ settings, onUpdate }: AppearanceSectionProps) {
  const theme = settings.theme ?? "dark";
  const density = settings.density ?? "comfortable";

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.dataset.density = density;
  }, [theme, density]);

  const applyTheme = (next: AppTheme) => {
    onUpdate({ theme: next });
  };

  const applyDensity = (next: AppDensity) => {
    onUpdate({ density: next });
  };

  return (
    <section className="rounded-2xl border border-border-subtle bg-surface-card p-5 space-y-4">
      <div>
        <h3 className="text-sm font-semibold text-ink-primary">Appearance &amp; Density</h3>
        <p className="text-xs text-ink-secondary mt-0.5">
          Choose your studio theme and table row density.
        </p>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
        {THEMES.map((t) => {
          const Icon = t.icon;
          const active = theme === t.id;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => applyTheme(t.id)}
              className={`p-3 rounded-xl border text-left transition-colors cursor-pointer ${
                active
                  ? "bg-indigo-500/15 border-indigo-500/45"
                  : "bg-surface-elevated border-border-subtle hover:border-border-strong"
              }`}
            >
              <div className="flex items-center gap-2 text-xs font-semibold text-ink-primary">
                <Icon className={`w-3.5 h-3.5 ${active ? "text-indigo-400" : "text-ink-muted"}`} />
                {t.label}
              </div>
              <p className="text-[11px] text-ink-muted mt-1">{t.desc}</p>
            </button>
          );
        })}
      </div>

      <div className="flex items-center justify-between pt-2 border-t border-border-subtle">
        <div>
          <p className="text-xs font-medium text-ink-primary">Table Row Density</p>
          <p className="text-[11px] text-ink-muted">Adjust vertical spacing in the audit table.</p>
        </div>
        <div className="flex items-center rounded-lg bg-surface-base border border-border-subtle p-0.5 text-xs">
          {(["comfortable", "compact"] as const).map((d) => (
            <button
              key={d}
              type="button"
              onClick={() => applyDensity(d)}
              className={`px-3 py-1 rounded-md capitalize font-medium transition-colors cursor-pointer ${
                density === d
                  ? "bg-surface-hover text-ink-primary"
                  : "text-ink-muted hover:text-ink-primary"
              }`}
            >
              {d}
            </button>
          ))}
        </div>
      </div>
    </section>
  );
}
