import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { OnboardingWizard } from "../onboarding/OnboardingWizard";

const { pickFolderMock, previewRomFolderMock, handleRunOnboardingSetupMock } = vi.hoisted(() => ({
  pickFolderMock: vi.fn().mockResolvedValue(null),
  previewRomFolderMock: vi.fn(),
  handleRunOnboardingSetupMock: vi.fn().mockResolvedValue(true),
}));

vi.mock("../../api/dialogs", () => ({
  pickFolder: pickFolderMock,
}));

vi.mock("../../api/tauri", () => ({
  parseAppError: (e: unknown) => ({ code: "UNKNOWN", message: String(e) }),
  tauriApi: {
    getOnboardingInfo: vi.fn().mockResolvedValue({
      portableRomsPath: "E:\\WhenInRom\\ROMs",
      isPortableMode: true,
      sevenZipFound: false,
      chdmanFound: false,
    }),
    getDatCatalog: vi.fn().mockResolvedValue([
      {
        id: "snes",
        systemName: "Nintendo - Super Nintendo Entertainment System",
        category: "No-Intro",
        tier: "core",
        alreadyImported: false,
      },
    ]),
    previewRomFolder: previewRomFolderMock,
  },
}));

vi.mock("../../state/context", () => ({
  useAppContext: () => ({
    isScanning: false,
    scanProgress: null,
    handleRunOnboardingSetup: handleRunOnboardingSetupMock,
    handleCancelOperation: vi.fn(),
    handleImportDats: vi.fn(),
    handleImportDatPackZip: vi.fn(),
    handleLoadSample: vi.fn(),
  }),
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("OnboardingWizard", () => {
  it("renders both modes and completes the managed library flow", async () => {
    render(<OnboardingWizard />);

    await waitFor(() => {
      expect(screen.getByText("Welcome to WhenInRom")).toBeTruthy();
      expect(screen.getByText("Create a Managed Library")).toBeTruthy();
      expect(screen.getByText("Track an Existing Collection in Place")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Create a Managed Library"));
    await waitFor(() => {
      expect(screen.getByText("Set Up Your Managed Library")).toBeTruthy();
      expect(screen.getByText("E:\\WhenInRom\\ROMs")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Next: Region Preference"));
    await waitFor(() => {
      expect(screen.getByText("How should we handle regional versions?")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Set Up My Collection"));
    await waitFor(() => {
      expect(handleRunOnboardingSetupMock).toHaveBeenCalledWith(
        expect.objectContaining({
          mode: "managed",
          libraryFolder: "E:\\WhenInRom\\ROMs",
          folderMappings: [],
          oneG1rEnabled: true,
        }),
        null
      );
    });
  });

  it("offers switching to managed library when an external folder has no subfolders", async () => {
    pickFolderMock.mockResolvedValueOnce("E:\\FlatROMs");
    previewRomFolderMock.mockResolvedValueOnce({
      mainFolder: "E:\\FlatROMs",
      matched: [],
      unmatched: [],
    });

    render(<OnboardingWizard />);

    await waitFor(() => {
      expect(screen.getByText("Track an Existing Collection in Place")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Track an Existing Collection in Place"));

    await waitFor(() => {
      expect(screen.getByText("Switch to Managed Library & Import This Folder")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Switch to Managed Library & Import This Folder"));

    await waitFor(() => {
      expect(screen.getByText("Set Up Your Managed Library")).toBeTruthy();
      expect(screen.getByText(/Will open in Import Review: E:\\FlatROMs/)).toBeTruthy();
    });
  });
});
