import { memo, type CSSProperties } from "react";
import {
  ALIGN_CLASS,
  DISTANCE_OPACITY,
  TRANSFORM_ORIGIN,
  displayTextForLine,
  type SyncedRendererProps,
} from "./shared";

type FadeStyle = CSSProperties & {
  "--lyric-fade-target"?: number;
};

/**
 * Zero-motion pure crossfade renderer (`transitionStyle === "fade"`).
 * Uses only GPU opacity + gentle scale with 0px vertical movement.
 */
export const SoftFadeLyrics = memo(function SoftFadeLyrics({
  trackKey,
  lines,
  activeIndex,
  isPaused,
  settings,
  isTaskbarStrip,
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
    !isTaskbarStrip &&
    (settings.contextLineMode === "both" || settings.contextLineMode === "previous");
  const showUpcoming =
    !isTaskbarStrip &&
    (settings.contextLineMode === "both" || settings.contextLineMode === "upcoming");

  const prevSlots = showPrevious ? settings.previousLineCount : 0;
  const nextSlots = showUpcoming ? settings.upcomingLineCount : 0;

  const currentLine = activeIndex >= 0 && activeIndex < lines.length ? lines[activeIndex] : null;
  const activeDisplay = currentLine
    ? displayTextForLine(currentLine, settings.romanizationMode)
    : "♪";
  const showSubtitleRow = !isTaskbarStrip && settings.romanizationMode === "subtitle";
  const activeSub =
    showSubtitleRow && currentLine?.romanized?.trim() ? currentLine.romanized.trim() : null;

  const makeContextStyle = (distance: number): FadeStyle => {
    const idx = Math.max(0, Math.min(DISTANCE_OPACITY.length - 1, distance - 1));
    const scale = Math.max(0.68, 0.80 - idx * 0.05);
    const targetOpacity = Math.max(0.14, settings.opacity * DISTANCE_OPACITY[idx]);
    return {
      fontSize: `${effectiveFontSize}px`,
      lineHeight: 1.24,
      fontWeight: 700,
      color: contextColor,
      opacity: targetOpacity,
      textShadow: contextShadow,
      transform: `translate3d(0, 0, 0) scale(${scale})`,
      transformOrigin,
      "--lyric-fade-target": targetOpacity,
    };
  };

  const activeStyle: FadeStyle = {
    fontSize: `${effectiveFontSize}px`,
    lineHeight: isTaskbarStrip ? 1.15 : 1.24,
    fontWeight: 700,
    color: activeColor,
    opacity: settings.opacity,
    textShadow: activeShadow,
    transformOrigin,
    "--lyric-fade-target": settings.opacity,
  };

  return (
    <div
      className={`flex w-full flex-col justify-center ${
        isTaskbarStrip ? "gap-0 px-2" : "gap-0.5 px-3 py-1"
      } transition-opacity duration-300 ease-in-out ${alignClass} ${
        isPaused ? "opacity-75" : "opacity-100"
      }`}
      style={{ fontFamily }}
    >
      {Array.from({ length: prevSlots }, (_, i) => {
        const distance = prevSlots - i;
        const idx = activeIndex - distance;
        const line = idx >= 0 && idx < lines.length ? lines[idx] : null;
        const text = line ? displayTextForLine(line, settings.romanizationMode) : "\u00A0";
        return (
          <div
            key={`prev-${distance}-${idx}`}
            className={`flex w-full flex-col ${alignClass} ${line ? "lyric-fade-context" : ""}`}
            style={makeContextStyle(distance)}
          >
            <p className="min-h-[1.2em] tracking-tight">{text}</p>
          </div>
        );
      })}

      <div
        key={`active-${trackKey}-${activeIndex}`}
        className={`flex w-full flex-col ${alignClass} lyric-fade-active`}
        style={activeStyle}
      >
        <p className={`tracking-tight ${isTaskbarStrip ? "w-full truncate" : ""}`}>
          {activeDisplay}
        </p>
        {activeSub && (
          <p
            className="mt-0.5 font-medium italic"
            style={{
              fontSize: `${Math.max(11, Math.round(effectiveFontSize * 0.56))}px`,
              lineHeight: 1.24,
              color: contextColor,
              opacity: 0.84,
              textShadow: contextShadow,
            }}
          >
            {activeSub}
          </p>
        )}
      </div>

      {Array.from({ length: nextSlots }, (_, i) => {
        const distance = i + 1;
        const idx = activeIndex + distance;
        const line = idx >= 0 && idx < lines.length ? lines[idx] : null;
        const text = line ? displayTextForLine(line, settings.romanizationMode) : "\u00A0";
        return (
          <div
            key={`next-${distance}-${idx}`}
            className={`flex w-full flex-col ${alignClass} ${line ? "lyric-fade-context" : ""}`}
            style={makeContextStyle(distance)}
          >
            <p className="min-h-[1.2em] tracking-tight">{text}</p>
          </div>
        );
      })}
    </div>
  );
});
