import { AlertTriangle, CheckCircle2, XCircle } from "lucide-react";

export function FilterPill({
  active,
  onClick,
  label,
  tone = "zinc",
}: {
  active: boolean;
  onClick: () => void;
  label: string;
  tone?: "zinc" | "emerald" | "amber" | "rose";
}) {
  const activeStyles = {
    zinc: "bg-zinc-100 text-zinc-950",
    emerald: "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40",
    amber: "bg-amber-500/20 text-amber-300 border border-amber-500/40",
    rose: "bg-rose-500/20 text-rose-300 border border-rose-500/40",
  }[tone];

  return (
    <button
      onClick={onClick}
      className={`px-3 py-1 rounded-full text-xs font-medium transition-colors cursor-pointer ${
        active
          ? activeStyles
          : "bg-zinc-900 text-zinc-400 hover:text-zinc-200 border border-zinc-800"
      }`}
    >
      {label}
    </button>
  );
}

export function StatusBadge({ status }: { status: string }) {
  if (status === "have") {
    return (
      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-emerald-500/15 text-emerald-300 border border-emerald-500/25">
        <CheckCircle2 className="w-3 h-3" />
        Have
      </span>
    );
  }
  if (status === "bad_hash") {
    return (
      <span
        title="Matched by filename — file hash does not match the DAT"
        className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-rose-500/15 text-rose-300 border border-rose-500/25"
      >
        <AlertTriangle className="w-3 h-3" />
        Hash Mismatch
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium bg-amber-500/15 text-amber-300 border border-amber-500/25">
      <XCircle className="w-3 h-3" />
      Missing
    </span>
  );
}

const CLASS_BADGE_MAP: Record<string, { label: string; style: string }> = {
  prototype: {
    label: "Proto / Beta",
    style: "bg-violet-500/15 text-violet-300 border-violet-500/30",
  },
  hack: {
    label: "Hack / Trans",
    style: "bg-cyan-500/15 text-cyan-300 border-cyan-500/30",
  },
  homebrew: {
    label: "Homebrew / Unl",
    style: "bg-pink-500/15 text-pink-300 border-pink-500/30",
  },
  bios: {
    label: "BIOS",
    style: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  },
  revision: {
    label: "Revision",
    style: "bg-zinc-800 text-zinc-300 border-zinc-700",
  },
  wrong_system: {
    label: "Wrong System",
    style: "bg-orange-500/15 text-orange-300 border-orange-500/30",
  },
  duplicate: {
    label: "Duplicate",
    style: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  },
  disc_compressed: {
    label: "Compressed Disc",
    style: "bg-indigo-500/15 text-indigo-300 border-indigo-500/30",
  },
  unidentified: {
    label: "Unidentified",
    style: "bg-zinc-900 text-zinc-400 border-zinc-800",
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
