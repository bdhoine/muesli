// Live text follows pauses: the scenarios for a long monologue, a rapid back-and-forth and a
// silent stretch, through the real engine with the stand-in voice detector. And a call through
// the speakers, with the stand-in echo canceller.
//   cargo build -p muesli-sim && node --test apps/sim/tests/*.test.mjs
import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { eventually, startSim } from "./sim.mjs";

async function lines(sim) {
  const view = await sim.view("main");
  return view.reader?.lines ?? [];
}

describe("live text follows pauses", () => {
  test("rapid back-and-forth: each sentence, in turn, before anyone stops", async () => {
    const sim = await startSim({ scenario: "back-and-forth" });
    try {
      await eventually(async () => (await lines(sim)).length === 4, "four sentences");
      const got = await lines(sim);
      assert.deepEqual(
        got.map((l) => l.speaker),
        ["You", "Others", "You", "Others"],
      );
      assert.ok((await sim.view("main")).live, "still transcribing");
    } finally {
      await sim.stop();
    }
  });

  test("a long monologue comes in blocks of at most ten seconds, its first 30 s improved as it goes on", async () => {
    const sim = await startSim({ scenario: "long-monologue" });
    const seconds = (l) => Number(l.time.slice(0, 2)) * 60 + Number(l.time.slice(3));
    const improved = (l) => l.text.startsWith("Improved:");
    try {
      // The first chunk (up to 30 s) is complete once the next block cannot join it, so its text is
      // improved while the meeting goes on; the blocks after it are still live.
      await eventually(async () => {
        const got = await lines(sim);
        return got.length >= 2 && improved(got[0]) && seconds(got.at(-1)) >= 40;
      }, "the first 30 s improved, the live text up to 45 s");
      const got = await lines(sim);
      assert.ok(got.every((l) => l.speaker === "Others"));
      assert.equal(seconds(got[0]), 0);
      // Each live block starts where the one before was cut, at most ten seconds later.
      const live = got.filter((l) => !improved(l));
      assert.ok(live.length >= 2, JSON.stringify(got));
      for (let i = 1; i < live.length; i++) assert.ok(seconds(live[i]) - seconds(live[i - 1]) <= 10, `${live[i - 1].time} → ${live[i].time}`);
    } finally {
      await sim.stop();
    }
  });

  test("Pause releases the audio and shows where it paused; Resume goes on", async () => {
    const sim = await startSim({ scenario: "long-monologue" });
    try {
      const page = await sim.open("main");
      await page.getByTestId("pause").click();
      await page.getByTestId("resume").waitFor();
      await page.getByTestId("pause-line").getByText("Paused · nothing is heard until you resume").waitFor();
      await page.getByTestId("live-badge").getByText("Paused · live, read-only").waitFor();
      assert.equal((await sim.view("main")).live.status, "Paused");
      await page.getByTestId("resume").click();
      await page.getByTestId("pause").waitFor();
      await page.getByTestId("pause-line").getByText(/^Paused until /).waitFor();
    } finally {
      await sim.stop();
    }
  });

  test("a silent stretch: nothing for ten minutes, then the sentence at its own time", async () => {
    const sim = await startSim({ scenario: "silent-stretch" });
    try {
      // Ten minutes of audio go through the voice detector first: slow on a busy machine, so wait
      // for the result, not for a speed.
      await eventually(async () => (await lines(sim)).length === 1, "one sentence", 30000);
      const [line] = await lines(sim);
      assert.equal(line.speaker, "You");
      assert.equal(line.time, "09:59");
    } finally {
      await sim.stop();
    }
  });

  test("through the speakers: the others once, as Others, and your replies as You", async () => {
    const sim = await startSim({ scenario: "through-the-speakers" });
    try {
      await eventually(async () => (await lines(sim)).length === 3, "three sentences");
      // Give an echo the time it would need to show up as well.
      await new Promise((resolve) => setTimeout(resolve, 1500));
      const got = await lines(sim);
      assert.deepEqual(
        got.map((l) => l.speaker),
        ["Others", "You", "Others"],
      );
    } finally {
      await sim.stop();
    }
  });
});
