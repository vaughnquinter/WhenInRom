import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { JobQueueDrawer } from "../modals/JobQueueDrawer";
import type { JobSnapshot } from "../../types";

vi.mock("../../api/tauri", () => ({
  parseAppError: (e: unknown) => ({ code: "UNKNOWN", message: String(e) }),
  tauriApi: {
    getFileOpBatches: vi.fn().mockResolvedValue([
      {
        id: 7,
        timestamp: "1700000000",
        action: "rename",
        summary: "Renamed 3 ROMs",
        status: "applied",
        entryCount: 3,
        canUndo: true,
      },
    ]),
    getActivityLog: vi.fn().mockResolvedValue([]),
    undoFileOpBatch: vi.fn().mockResolvedValue({
      batchId: 7,
      reverted: 3,
      skipped: 0,
      failed: 0,
      status: "undone",
      errors: [],
    }),
    clearActivityLog: vi.fn().mockResolvedValue(undefined),
  },
}));

afterEach(cleanup);

describe("JobQueueDrawer", () => {
  const sampleJobs: JobSnapshot[] = [
    {
      id: "job-1",
      kind: "scan",
      title: "Scanning SNES",
      phase: "hashing",
      status: "running",
      current: 5,
      total: 10,
      bytesCurrent: 0,
      bytesTotal: 0,
      currentItem: "Chrono Trigger.sfc",
      error: null,
      createdAt: "1",
      updatedAt: "2",
      undoBatchId: null,
      cancellable: true,
    },
  ];

  it("renders running jobs and allows cancellation", () => {
    const onCancelJob = vi.fn();
    render(
      <JobQueueDrawer
        open={true}
        onClose={vi.fn()}
        jobs={sampleJobs}
        onCancelJob={onCancelJob}
        onClearCompletedJobs={vi.fn()}
        onUndoSuccess={vi.fn()}
        onToast={vi.fn()}
      />
    );

    expect(screen.getByText("Scanning SNES")).toBeTruthy();
    fireEvent.click(screen.getByText("Cancel"));
    expect(onCancelJob).toHaveBeenCalledWith("job-1");
  });

  it("switches to Undo tab and triggers rollback", async () => {
    const onUndoSuccess = vi.fn();
    render(
      <JobQueueDrawer
        open={true}
        onClose={vi.fn()}
        jobs={[]}
        onCancelJob={vi.fn()}
        onClearCompletedJobs={vi.fn()}
        onUndoSuccess={onUndoSuccess}
        onToast={vi.fn()}
      />
    );

    fireEvent.click(screen.getByText("Undo & Activity"));
    await waitFor(() => {
      expect(screen.getByText("Renamed 3 ROMs")).toBeTruthy();
    });
    fireEvent.click(screen.getByText("Undo"));
    await waitFor(() => {
      expect(onUndoSuccess).toHaveBeenCalled();
    });
  });
});
