interface IntegrationsSectionProps {
  raUsername: string;
  raApiKey: string;
  onChangeUsername: (value: string) => void;
  onChangeApiKey: (value: string) => void;
}

export function IntegrationsSection({
  raUsername,
  raApiKey,
  onChangeUsername,
  onChangeApiKey,
}: IntegrationsSectionProps) {
  return (
    <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
      <div className="flex items-center justify-between">
        <h3 className="text-sm font-semibold text-zinc-200">RetroAchievements (Upcoming)</h3>
        <span className="px-2 py-0.5 rounded-full text-[10px] font-medium bg-indigo-500/15 text-indigo-300 border border-indigo-500/25">
          Ready for API
        </span>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
        <div className="space-y-1.5">
          <label className="text-xs font-medium text-zinc-400">Username</label>
          <input
            type="text"
            value={raUsername}
            onChange={(e) => onChangeUsername(e.target.value)}
            placeholder="Your RA username"
            className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
          />
        </div>

        <div className="space-y-1.5">
          <label className="text-xs font-medium text-zinc-400">Web API Key</label>
          <input
            type="password"
            value={raApiKey}
            onChange={(e) => onChangeApiKey(e.target.value)}
            placeholder="••••••••••••••••"
            className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
          />
        </div>
      </div>
    </div>
  );
}
