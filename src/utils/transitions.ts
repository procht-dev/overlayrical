export type LyricTransitionStyle =
  | "smooth"
  | "ease-in-out"
  | "spring"
  | "snappy"
  | "fade"
  | "blur-glide"
  | "instant";

export interface TransitionPresetMeta {
  id: LyricTransitionStyle;
  label: string;
  description: string;
  usesScroll: boolean;
  usesBlur: boolean;
}

export const DEFAULT_TRANSITION_STYLE: LyricTransitionStyle = "smooth";

export const TRANSITION_PRESETS: readonly TransitionPresetMeta[] = [
  {
    id: "smooth",
    label: "Smooth Glide",
    description: "Silky ease-out glide with crisp deceleration and zero overshoot",
    usesScroll: true,
    usesBlur: false,
  },
  {
    id: "ease-in-out",
    label: "Ease In-Out",
    description: "Gentle symmetrical acceleration and settle — ideal for ballads",
    usesScroll: true,
    usesBlur: false,
  },
  {
    id: "spring",
    label: "Spring Bounce",
    description: "GPU-composited physics spring with subtle momentum and settle",
    usesScroll: true,
    usesBlur: false,
  },
  {
    id: "snappy",
    label: "Snappy",
    description: "Fast, ultra-responsive 210ms slide for high-BPM tracks & gaming",
    usesScroll: true,
    usesBlur: false,
  },
  {
    id: "fade",
    label: "Soft Fade",
    description: "Pure crossfade & gentle scale with zero vertical movement",
    usesScroll: false,
    usesBlur: false,
  },
  {
    id: "blur-glide",
    label: "Apple Blur",
    description: "Smooth glide with subtle depth-of-field blur on surrounding lines",
    usesScroll: true,
    usesBlur: true,
  },
  {
    id: "instant",
    label: "Instant",
    description: "Immediate hard switch on the beat with zero animation overhead",
    usesScroll: false,
    usesBlur: false,
  },
];

const VALID_STYLES = new Set<string>(TRANSITION_PRESETS.map((p) => p.id));

/**
 * Normalizes a persisted `transitionStyle` value, seamlessly migrating the legacy
 * boolean `smoothTransitions` setting (`false` -> `"instant"`, `true` -> `"smooth"`).
 */
export function normalizeTransitionStyle(
  raw: unknown,
  legacySmoothTransitions?: unknown,
): LyricTransitionStyle {
  if (typeof raw === "string" && VALID_STYLES.has(raw)) {
    return raw as LyricTransitionStyle;
  }
  if (legacySmoothTransitions === false) {
    return "instant";
  }
  return DEFAULT_TRANSITION_STYLE;
}

export function getTransitionPresetMeta(
  style: LyricTransitionStyle,
): TransitionPresetMeta {
  return (
    TRANSITION_PRESETS.find((p) => p.id === style) ?? TRANSITION_PRESETS[0]
  );
}

export interface ReelLayoutInput {
  /** Measured height of every slot (index 0 = intro "♪", 1..N = lyrics.lines) */
  slotHeights: readonly number[];
  /** Measured offsetTop of every slot inside the unscaled reel track */
  slotTops: readonly number[];
  /** Number of visible previous lines (0..4) */
  prevSlots: number;
  /** Number of visible upcoming lines (0..4) */
  nextSlots: number;
  /** Vertical padding (px) top & bottom inside viewport to protect text-shadow / outline */
  verticalPad: number;
  /** Single-line reference height (px) used to cap outlier multi-line paragraphs */
  typicalLineHeight: number;
}

/**
 * Computes a single FIXED viewport height for the entire track (at the current width/font/mode)
 * so the viewport NEVER animates `height` during lyric playback (zero layout reflow & zero
 * ProgressBar / flex-centering jitter).
 *
 * Uses the 65th-percentile measured window span rather than the worst-case single outlier so
 * occasional long wrapped lines never leave a large empty gap above the Progress Bar.
 */
export function computeFixedViewportHeight(input: ReelLayoutInput): number {
  const { slotHeights, slotTops, prevSlots, nextSlots, verticalPad, typicalLineHeight } = input;
  const totalVisibleSlots = prevSlots + 1 + nextSlots;
  const minH = Math.max(24, Math.ceil(typicalLineHeight + verticalPad * 2));

  if (slotHeights.length <= 1 || slotHeights.length !== slotTops.length) {
    return Math.max(
      minH,
      Math.ceil(typicalLineHeight * totalVisibleSlots + verticalPad * 2),
    );
  }

  const realCount = slotHeights.length - 1;
  const spans: number[] = [];

  for (let i = 1; i <= realCount; i++) {
    const start = Math.max(1, i - prevSlots);
    const end = Math.min(realCount, i + nextSlots);
    const windowLen = end - start + 1;
    if (realCount >= totalVisibleSlots && windowLen < totalVisibleSlots) {
      continue;
    }
    const span = slotTops[end] + slotHeights[end] - slotTops[start];
    if (span > 0) {
      spans.push(span);
    }
  }

  if (spans.length === 0) {
    return Math.max(
      minH,
      Math.ceil(typicalLineHeight * totalVisibleSlots + verticalPad * 2),
    );
  }

  spans.sort((a, b) => a - b);
  const p65Span = spans[Math.floor((spans.length - 1) * 0.65)];

  // Cap height so tracks where most lines are multi-line paragraphs stay compact.
  const softCap =
    totalVisibleSlots === 1
      ? typicalLineHeight * 2.0
      : typicalLineHeight * (totalVisibleSlots + 0.75);

  const chosenSpan = Math.min(p65Span, softCap);
  return Math.max(minH, Math.ceil(chosenSpan + verticalPad * 2));
}

/**
 * Computes the deterministic GPU `translate3d(0, Y, 0)` offset for `activeSlot` inside
 * a fixed-height viewport, keeping every active line anchored consistently:
 * - `upcoming` (`prev=0, next>0`): pinned cleanly to top (`verticalPad`)
 * - `previous` (`prev>0, next=0`): pinned cleanly to bottom (`viewportHeight - verticalPad`)
 * - `current` / `taskbar` (`prev=0, next=0`): vertically centered
 * - `both` (`prev>0, next>0`): weighted proportional center `(prev + 0.5) / total`
 */
export function computeAnchorTranslateY(
  slotTops: readonly number[],
  slotHeights: readonly number[],
  activeSlot: number,
  viewportHeight: number,
  prevSlots: number,
  nextSlots: number,
  verticalPad: number,
): number {
  if (
    slotTops.length === 0 ||
    activeSlot < 0 ||
    activeSlot >= slotTops.length ||
    activeSlot >= slotHeights.length
  ) {
    return verticalPad;
  }

  const activeTop = slotTops[activeSlot];
  const activeH = slotHeights[activeSlot];
  const activeCenter = activeTop + activeH / 2;

  let rawY: number;
  if (prevSlots === 0 && nextSlots > 0) {
    // Upcoming mode: active line always lands at top anchor.
    rawY = verticalPad - activeTop;
  } else if (prevSlots > 0 && nextSlots === 0) {
    // Previous mode: active line always lands at bottom anchor.
    rawY = viewportHeight - verticalPad - (activeTop + activeH);
  } else if (prevSlots === 0 && nextSlots === 0) {
    // Single-line / Taskbar mode: active line always centered.
    rawY = viewportHeight / 2 - activeCenter;
  } else {
    // Both mode: weighted proportional anchor so previous & upcoming lines balance cleanly.
    const total = prevSlots + 1 + nextSlots;
    const anchorY = viewportHeight * ((prevSlots + 0.5) / total);
    rawY = anchorY - activeCenter;

    // Ensure the active line itself stays inside the padded viewport bounds:
    // activeTop + rawY >= verticalPad  ==>  rawY >= verticalPad - activeTop (minY)
    // activeTop + activeH + rawY <= viewportHeight - verticalPad  ==>  rawY <= ... (maxY)
    const minY = verticalPad - activeTop;
    const maxY = viewportHeight - verticalPad - (activeTop + activeH);
    if (minY <= maxY) {
      rawY = Math.max(minY, Math.min(maxY, rawY));
    } else {
      rawY = minY;
    }
  }

  return Math.round(rawY);
}
