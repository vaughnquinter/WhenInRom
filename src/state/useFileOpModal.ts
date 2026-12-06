import { useCallback, useState } from "react";
import { tauriApi } from "../api/tauri";
import type { FileOpPreview, FileOpResult, OrganizeOptions, SystemSummary } from "../types";

export interface FileOpModalState {
  open: boolean;
  kind: "rename" | "move_wrong_system" | "move_duplicates" | "organize";
  title: string;
  description: string;
  confirmLabel: string;
  systemId?: number;
  organizeOptions?: OrganizeOptions;
  alsoHideEmpty?: boolean;
  preview: FileOpPreview | null;
  loading: boolean;
}

const INITIAL_MODAL_STATE: FileOpModalState = {
  open: false,
  kind: "rename",
  title: "",
  description: "",
  confirmLabel: "",
  preview: null,
  loading: false,
};

interface UseFileOpModalOptions {
  systems: SystemSummary[];
  onRefreshCollection: () => Promise<void>;
  onHideEmptyFolders: () => void;
  onNotice: (message: string) => void;
  onError: (err: unknown) => void;
  onSetRawError: (message: string | null) => void;
}

export function useFileOpModal({
  systems,
  onRefreshCollection,
  onHideEmptyFolders,
  onNotice,
  onError,
  onSetRawError,
}: UseFileOpModalOptions) {
  const [fileOpModal, setFileOpModal] = useState<FileOpModalState>(INITIAL_MODAL_STATE);

  const closeFileOpModal = useCallback(() => {
    setFileOpModal((prev) => ({ ...prev, open: false }));
  }, []);

  const openRenameModal = useCallback(
    async (systemId: number) => {
      const sys = systems.find((s) => s.id === systemId);
      setFileOpModal({
        open: true,
        kind: "rename",
        title: `Canonical Rename — ${sys?.name ?? "System"}`,
        description:
          "Renames matched ROM files (and single-file .zip archives) to match their canonical DAT names.",
        confirmLabel: "Rename Files",
        systemId,
        preview: null,
        loading: true,
      });
      try {
        const preview = await tauriApi.previewCanonicalRename(systemId);
        setFileOpModal((prev) => ({ ...prev, preview, loading: false }));
      } catch (e) {
        onError(e);
        setFileOpModal((prev) => ({ ...prev, open: false, loading: false }));
      }
    },
    [systems, onError]
  );

  const openMoveWrongSystemModal = useCallback(async () => {
    setFileOpModal({
      open: true,
      kind: "move_wrong_system",
      title: "Move Wrong-System ROMs",
      description:
        "Moves files matched to another system's DAT into that system's linked ROM folder.",
      confirmLabel: "Move Files",
      preview: null,
      loading: true,
    });
    try {
      const preview = await tauriApi.previewMoveWrongSystem();
      setFileOpModal((prev) => ({ ...prev, preview, loading: false }));
    } catch (e) {
      onError(e);
      setFileOpModal((prev) => ({ ...prev, open: false, loading: false }));
    }
  }, [onError]);

  const openMoveDuplicatesModal = useCallback(async () => {
    setFileOpModal({
      open: true,
      kind: "move_duplicates",
      title: "Move Duplicate Files",
      description:
        "Moves duplicate files into a _duplicates subfolder inside each system's ROM folder (ignored by future scans).",
      confirmLabel: "Move Duplicates",
      preview: null,
      loading: true,
    });
    try {
      const preview = await tauriApi.previewMoveDuplicates();
      setFileOpModal((prev) => ({ ...prev, preview, loading: false }));
    } catch (e) {
      onError(e);
      setFileOpModal((prev) => ({ ...prev, open: false, loading: false }));
    }
  }, [onError]);

  const openOrganizeModal = useCallback(
    async (options: OrganizeOptions, title: string, description: string, alsoHideEmpty = false) => {
      setFileOpModal({
        open: true,
        kind: "organize",
        title,
        description,
        confirmLabel: "Apply Changes",
        organizeOptions: options,
        alsoHideEmpty,
        preview: null,
        loading: true,
      });
      try {
        const preview = await tauriApi.previewOrganizeCollection(options);
        setFileOpModal((prev) => ({ ...prev, preview, loading: false }));
      } catch (e) {
        onError(e);
        setFileOpModal((prev) => ({ ...prev, open: false, loading: false }));
      }
    },
    [onError]
  );

  const handleConfirmFileOp = useCallback(async () => {
    onSetRawError(null);
    let res: FileOpResult;
    if (fileOpModal.kind === "rename" && fileOpModal.systemId != null) {
      res = await tauriApi.applyCanonicalRename(fileOpModal.systemId);
      onNotice(
        `Renamed ${res.succeeded} file${res.succeeded === 1 ? "" : "s"}${res.skipped > 0 ? ` (${res.skipped} skipped)` : ""}.`
      );
    } else if (fileOpModal.kind === "move_wrong_system") {
      res = await tauriApi.applyMoveWrongSystem();
      onNotice(
        `Moved ${res.succeeded} wrong-system file${res.succeeded === 1 ? "" : "s"}${res.skipped > 0 ? ` (${res.skipped} skipped)` : ""}. Re-scan destination systems to verify them.`
      );
    } else if (fileOpModal.kind === "organize" && fileOpModal.organizeOptions) {
      res = await tauriApi.applyOrganizeCollection(fileOpModal.organizeOptions);
      if (fileOpModal.alsoHideEmpty) {
        const s = await tauriApi.getSettings();
        await tauriApi.saveSettings({ ...s, hideEmptyConsoles: true });
        onHideEmptyFolders();
      }
      onNotice(
        `Organized ${res.succeeded} system folder${res.succeeded === 1 ? "" : "s"}${res.skipped > 0 ? ` (${res.skipped} skipped)` : ""}.`
      );
    } else {
      res = await tauriApi.applyMoveDuplicates();
      onNotice(
        `Moved ${res.succeeded} duplicate file${res.succeeded === 1 ? "" : "s"} to _duplicates${res.skipped > 0 ? ` (${res.skipped} skipped)` : ""}.`
      );
    }
    if (res.errors.length > 0) {
      onSetRawError(`Some items failed: ${res.errors.slice(0, 3).join("; ")}`);
    }
    await onRefreshCollection();
  }, [fileOpModal, onHideEmptyFolders, onNotice, onRefreshCollection, onSetRawError]);

  return {
    fileOpModal,
    closeFileOpModal,
    openRenameModal,
    openMoveWrongSystemModal,
    openMoveDuplicatesModal,
    openOrganizeModal,
    handleConfirmFileOp,
  };
}
