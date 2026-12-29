import { describe, expect, it } from "vitest";
import { appendSample, historyGapMs } from "../src/lib/history";
import { mergeMediaSnapshot, trackNeedingArt } from "../src/lib/mediaState";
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

describe("historyGapMs", () => {
  it("keeps history when the quiet interval exceeds six seconds", () => {
    const history = appendSample([{ sampledAtMs: 0 }], { sampledAtMs: 10_050 }, historyGapMs(10_000));
    expect(history).toHaveLength(2);
    expect(historyGapMs(2000)).toBe(6000);
  });
});

describe("trackNeedingArt", () => {
  const track = (id: string, art: string | null): MediaSnapshot => ({
    sessions: [
      {
        id, app: "app", title: id, artist: "", album: "", status: "playing", positionMs: 0, durationMs: 0,
        canPlay: true, canPause: true, canNext: false, canPrevious: false, canSeek: false, art,
      },
    ],
    currentId: id,
    detail: "",
  });

  it("asks for artwork only when the current track has none cached", () => {
    expect(trackNeedingArt(track("a", "art"), track("b", null))).toBe("b");
    expect(trackNeedingArt(null, track("b", null))).toBe("b");
    expect(trackNeedingArt(track("a", "art"), track("a", null))).toBeNull();
    expect(trackNeedingArt(null, { sessions: [], currentId: null, detail: "" })).toBeNull();
  });
});
