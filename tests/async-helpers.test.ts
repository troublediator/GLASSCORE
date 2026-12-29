import { describe, expect, it, vi } from "vitest";
import { createLatestQueue, keepPendingBrightness } from "../src/lib/latestQueue";
import { createSubscriptions } from "../src/lib/subscriptions";

describe("createLatestQueue", () => {
  it("sends one request at a time and only the newest waiting value", async () => {
    const sent: [string, number][] = [];
    let release = () => {};
    const queue = createLatestQueue<number>(async (key, value) => {
      sent.push([key, value]);
      if (sent.length === 1) await new Promise<void>((resolve) => (release = resolve));
    });
    const done = queue.push("a", 10);
    await Promise.resolve();
    void queue.push("a", 20);
    void queue.push("a", 30);
    expect(queue.has("a")).toBe(true);
    expect(sent).toEqual([["a", 10]]);
    release();
    await done;
    expect(sent).toEqual([["a", 10], ["a", 30]]);
    await queue.push("b", 5);
    expect(sent[2]).toEqual(["b", 5]);
  });
});

describe("createSubscriptions", () => {
  it("stops subscriptions that resolve after cleanup", async () => {
    const early = vi.fn();
    const late = vi.fn();
    const subs = createSubscriptions();
    await subs.add(Promise.resolve(early));
    const pending = subs.add(Promise.resolve(late));
    subs.close();
    await pending;
    expect(early).toHaveBeenCalledTimes(1);
    expect(late).toHaveBeenCalledTimes(1);
  });
});

describe("keepPendingBrightness", () => {
  it("does not snap a dragged slider back to an older result", () => {
    const monitor = { id: "m", name: "M", adapter: "", source: "DDC/CI", supported: true, percent: 20, min: 0, max: 100, detail: "" };
    const report = { monitors: [monitor], detail: "" };
    expect(keepPendingBrightness(report, () => 70).monitors[0]?.percent).toBe(70);
    expect(keepPendingBrightness(report, () => undefined).monitors[0]?.percent).toBe(20);
  });
});
