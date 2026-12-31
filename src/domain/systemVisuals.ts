export type ConsoleSilhouette =
  | "nes"
  | "snes"
  | "n64"
  | "gamecube"
  | "wii"
  | "gameboy"
  | "gba"
  | "ds"
  | "ps1"
  | "ps2"
  | "psp"
  | "genesis"
  | "saturn"
  | "dreamcast"
  | "atari"
  | "handheld"
  | "computer"
  | "disc"
  | "cartridge";

export interface SystemVisualMeta {
  code: string;
  accentHex: string;
  silhouette: ConsoleSilhouette;
}

const BY_ID: Record<string, SystemVisualMeta> = {
  nes: { code: "NES", accentHex: "#ef4444", silhouette: "nes" },
  fds: { code: "FDS", accentHex: "#dc2626", silhouette: "nes" },
  snes: { code: "SNES", accentHex: "#8b5cf6", silhouette: "snes" },
  satellaview: { code: "BS-X", accentHex: "#a78bfa", silhouette: "snes" },
  n64: { code: "N64", accentHex: "#10b981", silhouette: "n64" },
  n64dd: { code: "64DD", accentHex: "#059669", silhouette: "n64" },
  gc: { code: "GC", accentHex: "#6366f1", silhouette: "gamecube" },
  wii: { code: "WII", accentHex: "#38bdf8", silhouette: "wii" },
  gb: { code: "GB", accentHex: "#84cc16", silhouette: "gameboy" },
  gbc: { code: "GBC", accentHex: "#a855f7", silhouette: "gameboy" },
  gba: { code: "GBA", accentHex: "#6366f1", silhouette: "gba" },
  nds: { code: "NDS", accentHex: "#94a3b8", silhouette: "ds" },
  dsi: { code: "DSi", accentHex: "#38bdf8", silhouette: "ds" },
  "3ds": { code: "3DS", accentHex: "#f43f5e", silhouette: "ds" },
  virtualboy: { code: "VB", accentHex: "#ef4444", silhouette: "handheld" },
  pokemini: { code: "MINI", accentHex: "#f59e0b", silhouette: "handheld" },
  psx: { code: "PS1", accentHex: "#64748b", silhouette: "ps1" },
  ps2: { code: "PS2", accentHex: "#3b82f6", silhouette: "ps2" },
  ps3: { code: "PS3", accentHex: "#60a5fa", silhouette: "ps2" },
  psp: { code: "PSP", accentHex: "#0ea5e9", silhouette: "psp" },
  psvita: { code: "VITA", accentHex: "#2563eb", silhouette: "psp" },
  mastersystem: { code: "SMS", accentHex: "#ef4444", silhouette: "cartridge" },
  genesis: { code: "MD", accentHex: "#3b82f6", silhouette: "genesis" },
  segacd: { code: "SCD", accentHex: "#2563eb", silhouette: "disc" },
  sega32x: { code: "32X", accentHex: "#eab308", silhouette: "genesis" },
  gamegear: { code: "GG", accentHex: "#38bdf8", silhouette: "handheld" },
  saturn: { code: "SAT", accentHex: "#6366f1", silhouette: "saturn" },
  dreamcast: { code: "DC", accentHex: "#f97316", silhouette: "dreamcast" },
  sg1000: { code: "SG1K", accentHex: "#ef4444", silhouette: "cartridge" },
  pce: { code: "PCE", accentHex: "#f97316", silhouette: "cartridge" },
  pcecd: { code: "PCCD", accentHex: "#fb923c", silhouette: "disc" },
  supergrafx: { code: "SGX", accentHex: "#f97316", silhouette: "cartridge" },
  pcfx: { code: "PCFX", accentHex: "#f59e0b", silhouette: "disc" },
  ngp: { code: "NGP", accentHex: "#64748b", silhouette: "handheld" },
  ngpc: { code: "NGPC", accentHex: "#14b8a6", silhouette: "handheld" },
  neogeocd: { code: "NGCD", accentHex: "#eab308", silhouette: "disc" },
  wonderswan: { code: "WS", accentHex: "#94a3b8", silhouette: "handheld" },
  wonderswancolor: { code: "WSC", accentHex: "#0ea5e9", silhouette: "handheld" },
  atari2600: { code: "2600", accentHex: "#d97706", silhouette: "atari" },
  atari5200: { code: "5200", accentHex: "#b45309", silhouette: "atari" },
  atari7800: { code: "7800", accentHex: "#92400e", silhouette: "atari" },
  lynx: { code: "LYNX", accentHex: "#f59e0b", silhouette: "handheld" },
  jaguar: { code: "JAG", accentHex: "#ef4444", silhouette: "cartridge" },
  jaguarcd: { code: "JGCD", accentHex: "#dc2626", silhouette: "disc" },
  colecovision: { code: "CV", accentHex: "#06b6d4", silhouette: "cartridge" },
  intellivision: { code: "INTV", accentHex: "#b45309", silhouette: "cartridge" },
  vectrex: { code: "VECT", accentHex: "#a1a1aa", silhouette: "computer" },
  odyssey2: { code: "O2", accentHex: "#eab308", silhouette: "cartridge" },
  channelf: { code: "CHF", accentHex: "#f97316", silhouette: "cartridge" },
  "3do": { code: "3DO", accentHex: "#eab308", silhouette: "disc" },
  cdi: { code: "CD-i", accentHex: "#38bdf8", silhouette: "disc" },
  xbox: { code: "XBOX", accentHex: "#22c55e", silhouette: "disc" },
  xbox360: { code: "X360", accentHex: "#84cc16", silhouette: "disc" },
  c64: { code: "C64", accentHex: "#60a5fa", silhouette: "computer" },
  amiga: { code: "AMG", accentHex: "#f43f5e", silhouette: "computer" },
  msx: { code: "MSX", accentHex: "#64748b", silhouette: "computer" },
  msx2: { code: "MSX2", accentHex: "#3b82f6", silhouette: "computer" },
  supervision: { code: "WSV", accentHex: "#a3e635", silhouette: "handheld" },
};

export function getSystemVisual(systemName: string, catalogId?: string | null): SystemVisualMeta {
  if (catalogId && BY_ID[catalogId.toLowerCase()]) {
    return BY_ID[catalogId.toLowerCase()]!;
  }

  const lower = systemName.toLowerCase();
  if (lower.includes("super nintendo") || lower.includes("snes")) return BY_ID["snes"]!;
  if (lower.includes("nintendo 64")) return BY_ID["n64"]!;
  if (lower.includes("gamecube")) return BY_ID["gc"]!;
  if (lower.includes("wii")) return BY_ID["wii"]!;
  if (lower.includes("game boy advance")) return BY_ID["gba"]!;
  if (lower.includes("game boy color")) return BY_ID["gbc"]!;
  if (lower.includes("game boy")) return BY_ID["gb"]!;
  if (lower.includes("nintendo 3ds")) return BY_ID["3ds"]!;
  if (lower.includes("nintendo ds")) return BY_ID["nds"]!;
  if (lower.includes("playstation portable") || lower.includes("psp")) return BY_ID["psp"]!;
  if (lower.includes("playstation 2") || lower.includes("ps2")) return BY_ID["ps2"]!;
  if (lower.includes("playstation 3") || lower.includes("ps3")) return BY_ID["ps3"]!;
  if (lower.includes("playstation")) return BY_ID["psx"]!;
  if (lower.includes("dreamcast")) return BY_ID["dreamcast"]!;
  if (lower.includes("saturn")) return BY_ID["saturn"]!;
  if (lower.includes("genesis") || lower.includes("mega drive")) return BY_ID["genesis"]!;
  if (lower.includes("nintendo entertainment system") || lower.includes("nes"))
    return BY_ID["nes"]!;
  if (lower.includes("atari")) return BY_ID["atari2600"]!;
  if (lower.includes("xbox 360")) return BY_ID["xbox360"]!;
  if (lower.includes("xbox")) return BY_ID["xbox"]!;
  if (lower.includes("amiga") || lower.includes("commodore") || lower.includes("msx")) {
    return { code: "PC", accentHex: "#64748b", silhouette: "computer" };
  }

  const words = systemName.split(/[\s-]+/).filter(Boolean);
  const code = (words[words.length - 1] ?? "ROM").slice(0, 4).toUpperCase();
  return { code, accentHex: "#6366f1", silhouette: "cartridge" };
}
