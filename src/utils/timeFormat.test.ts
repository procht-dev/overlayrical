import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { computeProgressRatio, formatCountdown, formatElapsed } from "./timeFormat.ts";

describe("formatElapsed & formatCountdown", () => {
  it("keeps elapsed + countdown consistent at sub-second timestamps", () => {
    // 3:00 track at 0:11.300 -> 0:11 and -2:49 (sum = 3:00, not 2:59)
    assert.equal(formatElapsed(11_300), "0:11");
    assert.equal(formatCountdown(11_300, 180_000), "-2:49");

    // Boundary points
    assert.equal(formatCountdown(0, 180_000), "-3:00");
    assert.equal(formatCountdown(180_000, 180_000), "-0:00");
    assert.equal(formatCountdown(195_000, 180_000), "-0:00");
  });

  it("formats hour-long tracks cleanly", () => {
    assert.equal(formatElapsed(3_661_000), "1:01:01");
    assert.equal(formatCountdown(61_900, 3_661_000), "-1:00:00");
  });

  it("clamps computeProgressRatio safely", () => {
    assert.equal(computeProgressRatio(50, 0), 0);
    assert.equal(computeProgressRatio(-10, 100), 0);
    assert.equal(computeProgressRatio(50, 100), 0.5);
    assert.equal(computeProgressRatio(150, 100), 1);
  });
});
