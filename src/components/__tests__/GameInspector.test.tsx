import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { GameInspector } from "../system-detail/GameInspector";
import type { SystemSummary } from "../../types";

vi.mock("../../api/tauri", () => ({
  parseAppError: (e: unknown) => ({ code: "UNKNOWN", message: String(e) }),
  toAssetUrl: (p: string) => `asset://${p}`,
  tauriApi: {
    getGameDetail: vi.fn().mockResolvedValue({
      game: {
        id: 1,
        systemId: 1,
        systemName: "Nintendo - Nintendo 64",
        name: "Legend of Zelda, The - Ocarina of Time (USA)",
        description: "Ocarina of Time",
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
        totalSize: 33554432,
        matchedSize: 33554432,
        romCount: 1,
        matchedRomCount: 1,
        primaryFormat: "loose",
        primaryCrc: "d6a1a43f",
        primaryMatchedPath: "C:\\ROMs\\N64\\OoT.z64",
        raGameId: 10001,
        raAchievementCount: 95,
        raStatus: "supported",
        boxartStatus: "pending",
        boxartPath: null,
        pcPortStatus: "rom_verified_ready",
      },
      roms: [
        {
          id: 10,
          gameId: 1,
          systemId: 1,
          systemName: "Nintendo - Nintendo 64",
          gameName: "Legend of Zelda, The - Ocarina of Time (USA)",
          romName: "OoT.z64",
          region: "USA",
          size: 33554432,
          crc: "d6a1a43f",
          md5: null,
          sha1: "ad69c91157f6705e8ab06c79fe08aad47bb57ba7",
          serial: "NZLE",
          status: "have",
          classification: "retail",
          matchedFilePath: "C:\\ROMs\\N64\\OoT.z64",
          matchedFileSize: 33554432,
          matchedCrc: "d6a1a43f",
        },
      ],
      clones: [],
      nativePorts: [
        {
          portId: 5,
          projectName: "Ship of Harkinian",
          kind: "decomp",
          status: "rom_verified_ready",
          homepageUrl: "https://www.shipofharkinian.com/",
          sourceProviders: ["fallback_catalog"],
          installedVia: null,
          localLaunchPath: null,
          hashes: [
            {
              sha1: "ad69c91157f6705e8ab06c79fe08aad47bb57ba7",
              md5: null,
              crc: "d6a1a43f",
              n64Id: "NZLE",
              discSerial: null,
              requirementLabel: "USA (v1.0)",
            },
          ],
        },
      ],
    }),
    verifyGameFiles: vi.fn(),
    fetchGameBoxart: vi.fn().mockResolvedValue(null),
    launchNativePortHandoff: vi.fn(),
    openExternalUrl: vi.fn(),
  },
}));

afterEach(cleanup);

const mockSystem: SystemSummary = {
  id: 1,
  name: "Nintendo - Nintendo 64",
  description: "",
  version: "2026",
  datPath: "dats/n64.dat",
  romFolder: "C:\\ROMs\\N64",
  lastScanned: "1",
  catalogId: "n64",
  totalRoms: 1,
  haveCount: 1,
  missingCount: 0,
  badHashCount: 0,
  extraCount: 0,
  folderHasFiles: true,
  subcategories: [],
};

describe("GameInspector", () => {
  it("displays RetroAchievements count and Native PC Port panel on Overview tab", async () => {
    render(
      <GameInspector
        gameId={1}
        system={mockSystem}
        onClose={vi.fn()}
        onSelectGame={vi.fn()}
        onConvertGame={vi.fn()}
        onTrashGame={vi.fn()}
        onRevealPath={vi.fn()}
        onCopyText={vi.fn()}
        onToast={vi.fn()}
      />
    );

    await waitFor(() => {
      expect(screen.getByText("Ship of Harkinian")).toBeTruthy();
    });
    expect(screen.getByText(/95 achievements verified/)).toBeTruthy();
    expect(screen.getByText("ROM Verified Ready")).toBeTruthy();
    expect(screen.getByText("Copy Verified ROM Path")).toBeTruthy();
  });

  it("switches to Files & Hashes tab and renders ROM details and hashes", async () => {
    render(
      <GameInspector
        gameId={1}
        system={mockSystem}
        onClose={vi.fn()}
        onSelectGame={vi.fn()}
        onConvertGame={vi.fn()}
        onTrashGame={vi.fn()}
        onRevealPath={vi.fn()}
        onCopyText={vi.fn()}
        onToast={vi.fn()}
      />
    );

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Files & Hashes/i })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: /Files & Hashes/i }));

    expect(screen.getByText("OoT.z64")).toBeTruthy();
    expect(screen.getByText("D6A1A43F")).toBeTruthy();
  });
});
