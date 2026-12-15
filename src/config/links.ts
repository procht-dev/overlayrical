export const APP_VERSION = "1.0.1";
export const REPO_URL = "https://github.com/procht-dev/overlayrical";
export const LRCLIB_URL = "https://lrclib.net";

export interface SupportLinkItem {
  id: "kofi" | "patreon";
  label: string;
  /** Set to your live `https://...` URL when ready; `null` renders a disabled placeholder pill. */
  url: string | null;
}

export const SUPPORT_LINKS: readonly SupportLinkItem[] = [
  { id: "kofi", label: "Ko-fi", url: "https://ko-fi.com/prochtdev" },
  { id: "patreon", label: "Patreon", url: "https://www.patreon.com/cw/prochtdev" },
];
