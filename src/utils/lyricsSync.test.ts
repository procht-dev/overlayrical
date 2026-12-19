import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  computeEffectivePositionMs,
  computeNextLineDelayMs,
  findActiveLineIndex,
} from "./lyricsSync.ts";
import type { LyricLine, MediaState } from "../types/media.ts";

const SAMPLE_LINES: LyricLine[] = [
  { timeMs: 10_000, text: "Line one" },
  { timeMs: 20_000, text: "Line two" },
  { timeMs: 30_000, text: "Line three" },
  { timeMs: 45_000, text: "Line four" },
];

function makeMedia(overrides: Partial<MediaState> = {}): MediaState {
  return {
    track: {
      title: "Test",
      artist: "Artist",
      album: null,
      durationMs: 60_000,
      sourceApp: "Spotify.exe",
    },
    status: "playing",
    positionMs: 15_000,
    anchorTimestampMs: 1_000_000,
    provider: "windows-smtc",
    ...overrides,
  };
}

describe("findActiveLineIndex", () => {
  it("returns -1 for empty lines or before first timestamp", () => {
    assert.equal(findActiveLineIndex([], 15_000), -1);
    assert.equal(findActiveLineIndex(SAMPLE_LINES, 9_999), -1);
  });

  it("matches exact timestamps and intermediate positions", () => {
    assert.equal(findActiveLineIndex(SAMPLE_LINES, 10_000), 0);
    assert.equal(findActiveLineIndex(SAMPLE_LINES, 19_999), 0);
    assert.equal(findActiveLineIndex(SAMPLE_LINES, 20_000), 1);
    assert.equal(findActiveLineIndex(SAMPLE_LINES, 35_500), 2);
    assert.equal(findActiveLineIndex(SAMPLE_LINES, 59_000), 3);
  });
});

describe("computeEffectivePositionMs", () => {
  it("interpolates elapsed time while playing and applies positive/negative offsets", () => {
    const media = makeMedia();
    assert.equal(computeEffectivePositionMs(media, 1_002_500, 0), 17_500);
    assert.equal(computeEffectivePositionMs(media, 1_002_500, 500), 18_000);
    assert.equal(computeEffectivePositionMs(media, 1_002_500, -1_500), 16_000);
  });

  it("does not advance elapsed time while paused", () => {
    const media = makeMedia({ status: "paused" });
    assert.equal(computeEffectivePositionMs(media, 1_010_000, 0), 15_000);
  });

  it("clamps between 0 and durationMs", () => {
    const media = makeMedia({ positionMs: 58_000 });
    assert.equal(computeEffectivePositionMs(media, 1_005_000, 0), 60_000);
    assert.equal(computeEffectivePositionMs(makeMedia({ positionMs: 500 }), 1_000_000, -2_000), 0);
  });
});

describe("computeNextLineDelayMs", () => {
  it("returns null on final line or when next timestamp exceeds durationMs", () => {
    assert.equal(computeNextLineDelayMs(SAMPLE_LINES, 3, 50_000, 60_000), null);
    const trailingLines: LyricLine[] = [
      { timeMs: 10_000, text: "Line one" },
      { timeMs: 61_500, text: "Past duration" },
    ];
    assert.equal(computeNextLineDelayMs(trailingLines, 0, 60_000, 60_000), null);
  });

  it("clamps upcoming line delay between 16ms and 1000ms", () => {
    assert.equal(computeNextLineDelayMs(SAMPLE_LINES, 0, 15_000, 60_000), 1000);
    assert.equal(computeNextLineDelayMs(SAMPLE_LINES, 0, 19_800, 60_000), 206);
    assert.equal(computeNextLineDelayMs(SAMPLE_LINES, 0, 19_999, 60_000), 16);
  });
});
