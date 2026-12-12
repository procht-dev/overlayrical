import {
  memo,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import {
  computeAnchorTranslateY,
  computeFixedViewportHeight,
} from "../../utils/transitions";
import {
  ALIGN_CLASS,
  DISTANCE_OPACITY,
  TRANSFORM_ORIGIN,
  displayTextForLine,
  type SyncedRendererProps,
} from "./shared";

interface CachedReelMetrics {
  tops: number[];
  heights: number[];
  viewportHeight: number;
}

interface LyricSlotRowProps {
  text: string;
  romanized: string | null;
  showSubtitleRow: boolean;
  alignClass: string;
  isVisible: boolean;
  withinBuffer: boolean;
  lineStyle: CSSProperties;
  subtitleStyle: CSSProperties;
}

/**
 * Memoized single lyric row: out-of-buffer rows share a single frozen `hiddenSlotStyle`
 * reference so React skips reconciling ~90% of the track on every active line change.
 */
const LyricSlotRow = memo(function LyricSlotRow({
  text,
  romanized,
  showSubtitleRow,
  alignClass,
  isVisible,
  withinBuffer,
  lineStyle,
  subtitleStyle,
}: LyricSlotRowProps) {
  return (
    <div
      data-in-buffer={withinBuffer ? "true" : "false"}
      className={`lyric-reel-line flex w-full flex-col py-0.5 ${alignClass}`}
      style={lineStyle}
      aria-hidden={!isVisible}
    >
      <p className="tracking-tight">{text}</p>
      {showSubtitleRow && romanized && (
        <p className="mt-0.5 font-medium italic" style={subtitleStyle}>
          {romanized}
        </p>
      )}
    </div>
  );
});

/**
 * Continuous Pure-GPU Fixed-Viewport Lyric Reel:
 * - Pre-measures every slot's `offsetTop`/`offsetHeight` ONCE per track/width/font/mode change
 *   by reading `trackRef.current.children` directly (zero per-slot inline ref callbacks).
 * - Keeps viewport height FIXED during playback (zero `height` animation, zero layout reflow),
 *   while flexing cleanly inside `max-h-full` when the user resizes the Edit Mode window smaller
 *   so top lyrics never clip under the Edit Mode bar and auxiliary bars never disappear.
 * - Omits romanization subtitle height budget on tracks without romanized text so English/Latin
 *   songs never get a dead gap above the Progress Bar when Romanization is set to Subtitle.
 */
export const SyncedLyricReel = memo(function SyncedLyricReel({
  trackKey,
  lines,
  activeIndex,
  isPaused,
  settings,
  effectiveFontSize,
  fontFamily,
  activeColor,
  contextColor,
  activeShadow,
  contextShadow,
}: SyncedRendererProps) {
  const alignClass = ALIGN_CLASS[settings.alignment];
  const transformOrigin = TRANSFORM_ORIGIN[settings.alignment];

  const showPrevious =
    settings.contextLineMode === "both" || settings.contextLineMode === "previous";
  const showUpcoming =
    settings.contextLineMode === "both" || settings.contextLineMode === "upcoming";

  const prevSlots = showPrevious ? settings.previousLineCount : 0;
  const nextSlots = showUpcoming ? settings.upcomingLineCount : 0;
  const verticalPad = 4;

  // Slot 0 is the virtual intro marker ("♪") shown when activeIndex === -1;
  // slots 1..=N correspond to lines[0..N].
  const lineCount = lines.length;
  const activeSlot = activeIndex < 0 ? 0 : Math.min(lineCount, activeIndex + 1);
  const renderRadius = Math.max(prevSlots, nextSlots) + 2;

  const viewportRef = useRef<HTMLDivElement | null>(null);
  const trackRef = useRef<HTMLDivElement | null>(null);
  const lastSizeRef = useRef<{ width: number; height: number }>({ width: 0, height: 0 });
  const [widthTick, setWidthTick] = useState(0);
  const [renderedHeight, setRenderedHeight] = useState<number>(0);
  const [metrics, setMetrics] = useState<CachedReelMetrics | null>(null);

  const prevRenderRef = useRef<{
    trackKey: string;
    activeSlot: number;
    widthTick: number;
    renderedHeight: number;
  }>({
    trackKey,
    activeSlot,
    widthTick: 0,
    renderedHeight: 0,
  });

  // Observe width (for text-wrap re-measurement) and externally-clamped height (when Edit Mode
  // window shrinks smaller than desired height). Never fires during normal lyric playback!
  useEffect(() => {
    const el = viewportRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const rect = el.getBoundingClientRect();
    lastSizeRef.current = {
      width: Math.round(rect.width),
      height: Math.round(rect.height),
    };
    if (lastSizeRef.current.height > 0) {
      setRenderedHeight(lastSizeRef.current.height);
    }

    const observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (!entry) return;
      const nextWidth = Math.round(entry.contentRect.width);
      const nextHeight = Math.round(entry.contentRect.height);

      if (nextWidth > 0 && nextWidth !== lastSizeRef.current.width) {
        lastSizeRef.current.width = nextWidth;
        setWidthTick((t) => t + 1);
      }
      if (nextHeight > 0 && nextHeight !== lastSizeRef.current.height) {
        lastSizeRef.current.height = nextHeight;
        setRenderedHeight(nextHeight);
      }
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const showSubtitleRow = settings.romanizationMode === "subtitle";
  const hasAnyRomanized = useMemo(
    () => lines.some((l) => Boolean(l.romanized?.trim())),
    [lines],
  );

  // Pre-measure all slot tops/heights ONCE when track, width, font, or layout mode changes.
  // Intentionally omits `activeSlot` and `renderedHeight` so normal playback performs ZERO layout reads!
  useLayoutEffect(() => {
    const trackEl = trackRef.current;
    const count = lineCount + 1;
    const tops = new Array<number>(count);
    const heights = new Array<number>(count);

    for (let i = 0; i < count; i++) {
      const node = trackEl?.children[i] as HTMLElement | undefined;
      tops[i] = node ? node.offsetTop : 0;
      heights[i] = node ? node.offsetHeight : 0;
    }

    const subtitleBudget =
      showSubtitleRow && hasAnyRomanized
        ? Math.max(14, Math.round(effectiveFontSize * 0.56 * 1.24)) + 2
        : 0;
    const typicalLineHeight = Math.ceil(effectiveFontSize * 1.24) + 4 + subtitleBudget;

    const viewportHeight = computeFixedViewportHeight({
      slotHeights: heights,
      slotTops: tops,
      prevSlots,
      nextSlots,
      verticalPad,
      typicalLineHeight,
    });

    setMetrics({ tops, heights, viewportHeight });
  }, [
    trackKey,
    lineCount,
    effectiveFontSize,
    settings.alignment,
    settings.romanizationMode,
    prevSlots,
    nextSlots,
    showSubtitleRow,
    hasAnyRomanized,
    verticalPad,
    fontFamily,
    widthTick,
  ]);

  const effectiveViewportHeight = metrics
    ? renderedHeight > 0
      ? Math.min(metrics.viewportHeight, renderedHeight)
      : metrics.viewportHeight
    : 0;

  const isTrackChange = prevRenderRef.current.trackKey !== trackKey;
  const isWidthChange = prevRenderRef.current.widthTick !== widthTick;
  const isHeightResize = prevRenderRef.current.renderedHeight !== renderedHeight;
  const isBigJump = Math.abs(activeSlot - prevRenderRef.current.activeSlot) > 4;
  const skipTransition =
    !metrics ||
    settings.transitionStyle === "instant" ||
    isTrackChange ||
    isWidthChange ||
    isHeightResize ||
    isBigJump;

  useEffect(() => {
    prevRenderRef.current = { trackKey, activeSlot, widthTick, renderedHeight };
  }, [trackKey, activeSlot, widthTick, renderedHeight]);

  const translateY = metrics
    ? computeAnchorTranslateY(
        metrics.tops,
        metrics.heights,
        activeSlot,
        effectiveViewportHeight,
        prevSlots,
        nextSlots,
        verticalPad,
      )
    : verticalPad;

  const isBlurPreset = settings.transitionStyle === "blur-glide";

  const slots = useMemo(() => {
    const list: Array<{
      slotIdx: number;
      text: string;
      romanized: string | null;
      isIntro: boolean;
    }> = [
      {
        slotIdx: 0,
        text: "♪",
        romanized: null,
        isIntro: true,
      },
    ];

    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];
      list.push({
        slotIdx: i + 1,
        text: displayTextForLine(line, settings.romanizationMode),
        romanized: line.romanized?.trim() ? line.romanized.trim() : null,
        isIntro: false,
      });
    }
    return list;
  }, [lines, settings.romanizationMode]);

  const lineHeight = 1.24;

  // Shared frozen style objects for out-of-buffer lines and subtitles so memoized rows
  // outside the visible window skip reconciliation cleanly on every line advance.
  const hiddenSlotStyle = useMemo<CSSProperties>(
    () => ({
      fontSize: `${effectiveFontSize}px`,
      lineHeight,
      fontWeight: 700,
      color: contextColor,
      opacity: 0,
      textShadow: contextShadow,
      transform: "translate3d(0, 0, 0) scale(0.72)",
      transformOrigin,
      visibility: "hidden",
    }),
    [effectiveFontSize, contextColor, contextShadow, transformOrigin],
  );

  const activeSubtitleStyle = useMemo<CSSProperties>(
    () => ({
      fontSize: `${Math.max(11, Math.round(effectiveFontSize * 0.56))}px`,
      lineHeight: 1.24,
      color: contextColor,
      opacity: 0.84,
      textShadow: contextShadow,
    }),
    [effectiveFontSize, contextColor, contextShadow],
  );

  const contextSubtitleStyle = useMemo<CSSProperties>(
    () => ({
      fontSize: `${Math.max(11, Math.round(effectiveFontSize * 0.56))}px`,
      lineHeight: 1.24,
      color: contextColor,
      opacity: 0.72,
      textShadow: contextShadow,
    }),
    [effectiveFontSize, contextColor, contextShadow],
  );

  return (
    <div
      data-lyric-transition={settings.transitionStyle}
      data-instant={skipTransition ? "true" : "false"}
      className={`flex min-h-0 w-full shrink flex-col overflow-hidden transition-opacity duration-300 ease-in-out ${
        isPaused ? "opacity-75" : "opacity-100"
      }`}
      style={{ fontFamily }}
    >
      <div
        ref={viewportRef}
        className="relative min-h-0 w-full max-h-full overflow-hidden"
        style={{
          height: metrics ? `${metrics.viewportHeight}px` : undefined,
        }}
      >
        <div
          ref={trackRef}
          className={`lyric-reel-track flex w-full flex-col px-3 ${alignClass}`}
          style={{
            transform: `translate3d(0, ${translateY}px, 0)`,
          }}
        >
          {slots.map((slot) => {
            const delta = slot.slotIdx - activeSlot;
            const absDelta = Math.abs(delta);
            const withinBuffer = absDelta <= renderRadius;

            if (!withinBuffer) {
              return (
                <LyricSlotRow
                  key={`${trackKey}-${slot.slotIdx}`}
                  text={slot.text}
                  romanized={slot.romanized}
                  showSubtitleRow={showSubtitleRow}
                  alignClass={alignClass}
                  isVisible={false}
                  withinBuffer={false}
                  lineStyle={hiddenSlotStyle}
                  subtitleStyle={contextSubtitleStyle}
                />
              );
            }

            const isActive = delta === 0;
            const isVisible = slot.isIntro
              ? activeSlot === 0
              : delta >= -prevSlots && delta <= nextSlots;

            const scale = isActive
              ? 1
              : isVisible
                ? Math.max(0.68, 0.80 - (absDelta - 1) * 0.05)
                : 0.72;

            const opacity = isActive
              ? settings.opacity
              : isVisible
                ? Math.max(
                    0.14,
                    settings.opacity *
                      DISTANCE_OPACITY[Math.min(absDelta - 1, DISTANCE_OPACITY.length - 1)],
                  )
                : 0;

            const blurPx = !isBlurPreset
              ? undefined
              : isActive
                ? "blur(0px)"
                : absDelta === 1
                  ? "blur(1.2px)"
                  : "blur(2.2px)";

            const lineStyle: CSSProperties = {
              fontSize: `${effectiveFontSize}px`,
              lineHeight,
              fontWeight: 700,
              color: isActive ? activeColor : contextColor,
              opacity,
              textShadow: isActive ? activeShadow : contextShadow,
              transform: `translate3d(0, 0, 0) scale(${scale})`,
              transformOrigin,
              filter: blurPx,
              visibility: "visible",
            };

            return (
              <LyricSlotRow
                key={`${trackKey}-${slot.slotIdx}`}
                text={slot.text}
                romanized={slot.romanized}
                showSubtitleRow={showSubtitleRow}
                alignClass={alignClass}
                isVisible={isVisible}
                withinBuffer={true}
                lineStyle={lineStyle}
                subtitleStyle={isActive ? activeSubtitleStyle : contextSubtitleStyle}
              />
            );
          })}
        </div>
      </div>
    </div>
  );
});
