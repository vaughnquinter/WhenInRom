import { useCallback, useEffect, useState } from "react";
import { onJobUpdated, tauriApi } from "../api/tauri";
import type { JobSnapshot } from "../types";

export function useJobs() {
  const [jobs, setJobs] = useState<JobSnapshot[]>([]);

  useEffect(() => {
    let active = true;
    void tauriApi
      .getJobs()
      .then((list) => {
        if (active) setJobs(list);
      })
      .catch(() => {});

    const unlisten = onJobUpdated((snap) => {
      setJobs((prev) => {
        const idx = prev.findIndex((j) => j.id === snap.id);
        if (idx >= 0) {
          const next = prev.slice();
          next[idx] = snap;
          return next;
        }
        return [snap, ...prev].slice(0, 50);
      });
    });

    return () => {
      active = false;
      unlisten();
    };
  }, []);

  const cancelJob = useCallback(async (jobId: string) => {
    try {
      await tauriApi.cancelJob(jobId);
    } catch {
      // ignore
    }
  }, []);

  const clearCompletedJobs = useCallback(async () => {
    try {
      await tauriApi.clearCompletedJobs();
      setJobs((prev) => prev.filter((j) => j.status === "running" || j.status === "queued"));
    } catch {
      // ignore
    }
  }, []);

  const activeJobs = jobs.filter((j) => j.status === "running" || j.status === "queued");

  return { jobs, activeJobs, cancelJob, clearCompletedJobs };
}
