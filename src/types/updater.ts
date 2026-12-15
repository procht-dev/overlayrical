import { APP_VERSION } from "../config/links";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "installing"
  | "error";

export interface UpdateState {
  supported: boolean;
  status: UpdatePhase;
  currentVersion: string;
  availableVersion: string | null;
  releaseNotes: string | null;
  releaseUrl: string | null;
  pubDate: string | null;
  downloadedBytes: number;
  totalBytes: number | null;
  progressPercent: number | null;
  dismissed: boolean;
  error: string | null;
}

export const EVENT_UPDATER_STATE = "updater://state-changed";

export const DEFAULT_UPDATE_STATE: UpdateState = {
  supported: false,
  status: "idle",
  currentVersion: APP_VERSION,
  availableVersion: null,
  releaseNotes: null,
  releaseUrl: null,
  pubDate: null,
  downloadedBytes: 0,
  totalBytes: null,
  progressPercent: null,
  dismissed: false,
  error: null,
};

export function hasVisibleUpdateNotice(update: UpdateState): boolean {
  return (
    update.supported &&
    update.status === "available" &&
    Boolean(update.availableVersion) &&
    !update.dismissed
  );
}
