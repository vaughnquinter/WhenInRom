import { describeMismatchTooltip, isUnverifiedReason } from "../../domain/mismatch";

export function FilterPill({
  active,
  onClick,
  label,
  tone = "neutral",
}: {
  active: boolean;
  onClick: () => void;
  label: string;
  tone?: "neutral" | "zinc" | "emerald" | "amber" | "rose";
}) {
  const activeStyles = {
    neutral: "bg-indigo-500/15 text-indigo-400 border border-indigo-500/35",
    zinc: "bg-indigo-500/15 text-indigo-400 border border-indigo-500/35",
    emerald: "bg-emerald-500/15 text-emerald-500 border border-emerald-500/35",
    amber: "bg-amber-500/15 text-amber-500 border border-amber-500/35",
    rose: "bg-rose-500/15 text-rose-500 border border-rose-500/35",
  }[tone];

  return (
    <button
      type="button"
      onClick={onClick}
      className={`px-3 py-1 rounded-full text-xs font-medium transition-colors cursor-pointer ${
        active
          ? activeStyles
          : "bg-surface-card text-ink-secondary hover:text-ink-primary hover:bg-surface-hover border border-border-subtle"
      }`}
    >
      {label}
    </button>
  );
}

export function StatusBadge({
  status,
  mismatchReason,
  matchMethod,
  tooltip,
}: {
  status: string;
  mismatchReason?: string | null;
  matchMethod?: string | null;
  tooltip?: string;
}) {
  if (status === "have") {
    return (
      <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[11px] font-medium bg-emerald-500/10 text-emerald-500 border border-emerald-500/20">
        <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0" />
        Owned
      </span>
    );
  }
  if (status === "bad_hash") {
    const unverified = isUnverifiedReason(mismatchReason);
    const title = tooltip ?? describeMismatchTooltip(mismatchReason, matchMethod);
    if (unverified) {
      return (
        <span
          title={title}
          className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[11px] font-medium bg-indigo-500/10 text-indigo-400 border border-indigo-500/20"
        >
          <span className="w-1.5 h-1.5 rounded-full bg-indigo-400 shrink-0" />
          Unverified
        </span>
      );
    }
    return (
      <span
        title={title}
        className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[11px] font-medium bg-rose-500/10 text-rose-500 border border-rose-500/20"
      >
        <span className="w-1.5 h-1.5 rounded-full bg-rose-500 shrink-0" />
        Mismatch
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[11px] font-medium bg-amber-500/10 text-amber-500 border border-amber-500/20">
      <span className="w-1.5 h-1.5 rounded-full bg-amber-500 shrink-0" />
      Missing
    </span>
  );
}

const CLASS_BADGE_MAP: Record<string, { label: string; style: string }> = {
  prototype: {
    label: "Proto / Beta",
    style: "bg-violet-500/12 text-violet-400 border-violet-500/25",
  },
  hack: {
    label: "Hack / Trans",
    style: "bg-cyan-500/12 text-cyan-400 border-cyan-500/25",
  },
  homebrew: {
    label: "Homebrew / Unl",
    style: "bg-pink-500/12 text-pink-400 border-pink-500/25",
  },
  bios: {
    label: "BIOS",
    style: "bg-sky-500/12 text-sky-400 border-sky-500/25",
  },
  revision: {
    label: "Revision",
    style: "bg-surface-hover text-ink-secondary border-border-subtle",
  },
  wrong_system: {
    label: "Wrong System",
    style: "bg-orange-500/12 text-orange-400 border-orange-500/25",
  },
  duplicate: {
    label: "Duplicate",
    style: "bg-amber-500/12 text-amber-500 border-amber-500/25",
  },
  disc_compressed: {
    label: "Compressed Disc",
    style: "bg-indigo-500/12 text-indigo-400 border-indigo-500/25",
  },
  unidentified: {
    label: "Unidentified",
    style: "bg-surface-card text-ink-muted border-border-subtle",
  },
};

export function ClassificationBadge({ type }: { type: string }) {
  const meta = CLASS_BADGE_MAP[type];
  if (!meta) return null;
  return (
    <span
      className={`inline-block px-1.5 py-0.5 rounded text-[10px] font-medium border ${meta.style}`}
    >
      {meta.label}
    </span>
  );
}
