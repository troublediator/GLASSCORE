import { describe, expect, it } from "vitest";
import { appendSample } from "../src/lib/history";
import { mergeMediaSnapshot } from "../src/lib/mediaState";
import type { MediaSnapshot } from "../src/lib/types";

describe("appendSample", () => {
  it("drops a gap and keeps the newest window", () => {
    const kept = appendSample(
      [
        { sampledAtMs: 0, v: 1 },
        { sampledAtMs: 1000, v: 2 },
      ],
      { sampledAtMs: 8000, v: 3 },
    );
    expect(kept).toEqual([{ sampledAtMs: 8000, v: 3 }]);

    const windowed = [0, 1, 2].map((index) => ({ sampledAtMs: index * 1000, v: index }));
    const next = appendSample(windowed, { sampledAtMs: 3000, v: 3 }, 6000, 3);
    expect(next.map((sample) => sample.v)).toEqual([1, 2, 3]);
  });
});

describe("mergeMediaSnapshot", () => {
  it("keeps album art when a later poll omits it", () => {
    const current: MediaSnapshot = {
      sessions: [
        {
          id: "app\u001ftitle",
          app: "app",
          title: "title",
          artist: "",
          album: "",
          status: "playing",
          positionMs: 0,
          durationMs: 0,
          canPlay: true,
          canPause: true,
          canNext: false,
          canPrevious: false,
          canSeek: false,
          art: "data:image/png;base64,abc",
        },
      ],
      currentId: "app\u001ftitle",
      detail: "",
    };
    const next = mergeMediaSnapshot(current, {
      ...current,
      sessions: [{ ...current.sessions[0], art: null, positionMs: 1000 }],
    });
    expect(next.sessions[0]?.art).toBe("data:image/png;base64,abc");
    expect(next.sessions[0]?.positionMs).toBe(1000);
  });
});
