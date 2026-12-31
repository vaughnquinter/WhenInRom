import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { SystemDetail } from "../system-detail/SystemDetail";
import type { SystemSummary } from "../../types";

beforeAll(() => {
  if (typeof globalThis.ResizeObserver === "undefined") {
    globalThis.ResizeObserver = class ResizeObserver {
      observe() {}
      unobserve() {}
      disconnect() {}
    };
  }
});

const getSystemGamesMock = vi.fn().mockResolvedValue({
  items: [
    {
      id: 1,
      systemId: 1,
      systemName: "Nintendo - Super Nintendo Entertainment System",
      name: "Chrono Trigger (USA)",
      description: "",
      cloneOf: null,
      parentGameId: null,
      category: "Games",
      region: "USA",
      languages: "En",
      revisionScore: 0,
      discNumber: null,
      classification: "retail",
      is1g1r: true,
      status: "have",
      totalSize: 4194304,
      matchedSize: 4194304,
      romCount: 1,
      matchedRomCount: 1,
      primaryFormat: "loose",
      primaryCrc: "2d206bf7",
      primaryMatchedPath: null,
      raGameId: 300,
      raAchievementCount: 80,
      raStatus: "supported",
      boxartStatus: "pending",
      boxartPath: null,
      pcPortStatus: null,
    },
  ],
  totalCount: 1,
  hasMore: false,
});

vi.mock("../../api/tauri", () => ({
  parseAppError: (e: unknown) => ({ code: "UNKNOWN", message: String(e) }),
  toAssetUrl: (p: string) => p,
  tauriApi: {
    getSystemGames: (...args: unknown[]) => getSystemGamesMock(...args),
    getSystemRoms: vi.fn().mockResolvedValue([]),
    applyTrashFiles: vi.fn().mockResolvedValue({ succeeded: 1, skipped: 0, failed: 0, errors: [] }),
    fetchSystemBoxart: vi
      .fn()
      .mockResolvedValue({ fetched: 1, alreadyCached: 0, missing: 0, failed: 0, cancelled: false }),
    syncRetroachievements: vi
      .fn()
      .mockResolvedValue({ systemsSynced: 1, gamesMatched: 1, wrongRevisionCount: 0, errors: [] }),
  },
}));

vi.mock("../../state/context", () => ({
  useAppContext: () => ({
    refreshKey: 0,
    refreshCollection: vi.fn(),
    setActiveTab: vi.fn(),
    isScanning: false,
    handleLinkFolder: vi.fn(),
    handleScanSystem: vi.fn(),
    handleRefreshSystemDat: vi.fn(),
    handleReplaceSystemDat: vi.fn(),
    openRenameModal: vi.fn(),
    handleRevealInExplorer: vi.fn(),
    handleCopyText: vi.fn(),
    pushToast: vi.fn(),
  }),
}));

afterEach(() => {
  cleanup();
  getSystemGamesMock.mockClear();
});

const snesSystem: SystemSummary = {
  id: 1,
  name: "Nintendo - Super Nintendo Entertainment System",
  description: "",
  version: "2026",
  datPath: "dats/snes.dat",
  romFolder: "C:\\ROMs\\SNES",
  lastScanned: "1",
  catalogId: "snes",
  totalRoms: 1,
  haveCount: 1,
  missingCount: 0,
  badHashCount: 0,
  extraCount: 0,
  folderHasFiles: true,
  subcategories: [],
};

describe("SystemDetail", () => {
  it("loads games, opens Filters popover, toggles RA and PC Port filters, and shows removable chips", async () => {
    render(<SystemDetail system={snesSystem} />);

    await waitFor(() => {
      expect(screen.getByText("Chrono Trigger (USA)")).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: /Filters/i }));

    fireEvent.click(screen.getByText("Has RA"));
    await waitFor(() => {
      expect(getSystemGamesMock).toHaveBeenCalledWith(
        1,
        expect.objectContaining({ raFilter: "any" })
      );
    });

    fireEvent.click(screen.getByText("Has PC Port"));
    await waitFor(() => {
      expect(getSystemGamesMock).toHaveBeenCalledWith(
        1,
        expect.objectContaining({ portFilter: "any" })
      );
    });

    expect(screen.getByRole("button", { name: "Remove Has RA filter" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Remove Has PC Port filter" })).toBeTruthy();
  });
});
