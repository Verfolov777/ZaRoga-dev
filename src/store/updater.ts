import { create } from "zustand";
import { getVersion } from "@tauri-apps/api/app";
import {
  check,
  type DownloadEvent,
  type Update,
} from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { errorMessage } from "../components/util";

export type UpdateStatus =
  | "idle"
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "installing"
  | "error";

interface UpdaterState {
  status: UpdateStatus;
  update: Update | null;
  currentVersion: string | null;
  error: string | null;
  progress: number | null;
  bannerDismissed: boolean;
  init: () => Promise<void>;
  check: (options?: { silent?: boolean }) => Promise<void>;
  install: () => Promise<void>;
  dismissBanner: () => void;
}

const CHECK_TIMEOUT_MS = 20_000;

export const useUpdaterStore = create<UpdaterState>((set, get) => ({
  status: "idle",
  update: null,
  currentVersion: null,
  error: null,
  progress: null,
  bannerDismissed: false,

  init: async () => {
    if (get().currentVersion) return;
    try {
      set({ currentVersion: await getVersion() });
    } catch {
      /* version display is non-critical */
    }
  },

  check: async () => {
    const previous = get().update;
    if (previous) {
      try {
        await previous.close();
      } catch {
        /* already released */
      }
    }

    set({
      status: "checking",
      update: null,
      error: null,
      progress: null,
      bannerDismissed: false,
    });

    try {
      const [currentVersion, update] = await Promise.all([
        getVersion().catch(() => null),
        check({ timeout: CHECK_TIMEOUT_MS }),
      ]);
      set({
        currentVersion,
        update,
        status: update ? "available" : "up-to-date",
      });
    } catch (e) {
      set({ status: "error", error: errorMessage(e) });
    }
  },

  install: async () => {
    const update = get().update;
    if (!update) return;

    set({ status: "downloading", progress: 0, error: null });
    let total = 0;
    let downloaded = 0;

    try {
      await update.downloadAndInstall(
        (event: DownloadEvent) => {
          if (event.event === "Started") {
            total = event.data.contentLength ?? 0;
            set({ progress: total > 0 ? 0 : null });
          } else if (event.event === "Progress") {
            downloaded += event.data.chunkLength;
            set({
              progress:
                total > 0
                  ? Math.min(100, Math.round((downloaded / total) * 100))
                  : null,
            });
          } else if (event.event === "Finished") {
            set({ status: "installing", progress: 100 });
          }
        },
        { timeout: 10 * 60 * 1000 },
      );

      // On Windows the installer exits the app automatically. On other
      // platforms (or if it did not) restart explicitly.
      set({ status: "installing", progress: 100 });
      await relaunch();
    } catch (e) {
      set({ status: "error", error: errorMessage(e) });
    }
  },

  dismissBanner: () => set({ bannerDismissed: true }),
}));
