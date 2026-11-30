// Screenshots of what is shared in a call (REQUIREMENTS section 3c): new slides kept by
// themselves, one taken by hand from the window, the menu and the keys, shown among the lines and
// large, deleted with Undo; the Settings section in both skins.
//   cargo build -p muesli-sim && node --test apps/sim/tests/*.test.mjs
import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { eventually, startSim } from "./sim.mjs";

const shots = async (sim) => (await sim.view("main")).reader?.screenshots ?? [];

describe("screenshots", () => {
  test("new slides are kept by themselves and shown among the lines", async () => {
    const sim = await startSim({ scenario: "shared-slides" });
    try {
      await eventually(async () => (await shots(sim)).length === 2, "two slides");
      const page = await sim.open("main");
      await page.getByTestId("shot").first().waitFor();
      assert.equal(await page.getByTestId("shot").count(), 2);
      // The pictures load (served like the app's muesli-shot: protocol, allowed by its CSP).
      await eventually(async () => page.getByTestId("shot").first().locator("img").evaluate((img) => img.complete && img.naturalWidth > 0), "image loaded");
      await page.getByTestId("live-badge").getByText("2 screenshots").waitFor();
      // Only Teams' meeting window is captured, not the whole screen.
      assert.ok((await sim.state()).teams.includes("meeting"));

      // A click shows it large; Delete hides it at once with Undo, Undo brings it back.
      await page.getByTestId("shot").first().locator("button").click();
      await page.getByTestId("shot-viewer").waitFor();
      await page.getByTestId("delete-shot").click();
      await eventually(async () => (await page.getByTestId("shot").count()) === 1, "hidden");
      await page.getByTestId("toast").getByText("Screenshot moved to the Trash").waitFor();
      await page.getByTestId("undo").click();
      await eventually(async () => (await page.getByTestId("shot").count()) === 2, "back");

      // Right-click: Delete Screenshot.
      await page.getByTestId("shot").last().click({ button: "right" });
      await page.getByTestId("context-delete-shot").click();
      await eventually(async () => (await page.getByTestId("shot").count()) === 1, "deleted from the menu");
    } finally {
      await sim.stop();
    }
  });

  for (const skin of ["mac", "windows"]) {
    test(`${skin}: by hand from the camera button, the menu and the keys`, async () => {
      const sim = await startSim({ scenario: "call-in-progress", skin });
      try {
        const page = await sim.open("main");
        await page.getByTestId("stop").waitFor();
        assert.equal(await page.getByTestId("take-screenshot").count(), 0, "no camera while screenshots are off");
        assert.ok(!(await sim.state()).menu.items.some((i) => i.label === "Take Screenshot"));

        await sim.intent({ type: "setScreenshotMode", mode: "manual" });
        const camera = page.getByTestId("take-screenshot");
        await camera.waitFor();
        assert.equal(await camera.getAttribute("title"), `Take a screenshot (${skin === "mac" ? "⌥⇧⌘S" : "Ctrl+Alt+Shift+S"})`);
        await camera.click();
        await page.getByTestId("toast").getByText("Screenshot saved").waitFor();
        await page.getByTestId("toast").locator("img").waitFor();
        await eventually(async () => (await shots(sim)).length === 1, "one from the button");

        await sim.act({ do: "screen", show: "next" });
        await sim.intent({ type: "tray", id: "screenshot" });
        await eventually(async () => (await shots(sim)).length === 2, "one from the menu");
        assert.equal((await sim.state()).shortcut, "CommandOrControl+Alt+Shift+S");
        await sim.act({ do: "shortcut" });
        await eventually(async () => (await shots(sim)).length === 3, "one from the keys");
        assert.ok((await shots(sim)).every((s) => s.label.startsWith("Screenshot ")));
      } finally {
        await sim.stop();
      }
    });

    test(`${skin}: Settings has a switch, then every new slide and the keys, and the permission once`, async () => {
      const sim = await startSim({ scenario: "a-day-of-meetings", skin });
      try {
        const page = await sim.open("settings");
        const section = page.getByTestId("settings-screenshots");
        await section.getByText("Screenshots of shared screens").waitFor();
        assert.equal(await section.getByTestId("screenshots-on").isChecked(), false);
        assert.equal(await section.getByTestId("screenshots-automatic").count(), 0, "nothing more while off");
        assert.equal(await page.getByTestId("screenshot-keys").count(), 0, "no keys while off");
        await section.getByTestId("screenshots-on").check();
        await eventually(async () => (await sim.view("settings")).screenshots.mode === "manual", "on: by hand");
        await section.getByTestId("screenshots-automatic").check();
        await eventually(async () => (await sim.view("settings")).screenshots.mode === "automatic", "and every new slide");
        await page.getByTestId("screenshot-keys").waitFor();
        await page.getByTestId("screenshot-keys").selectOption({ label: skin === "mac" ? "⌥⇧⌘P" : "Ctrl+Alt+Shift+P" });
        await eventually(async () => (await sim.view("settings")).screenshots.shortcut === "CommandOrControl+Alt+Shift+P", "keys saved");
        if (skin === "mac") {
          await page.getByTestId("permission-screenRecording").first().waitFor();
          assert.equal(await page.getByTestId("permission-screenRecording").count(), 1, "once, under Permissions");
          assert.equal(await section.getByTestId("permission-screenRecording").count(), 0);
          assert.equal(await page.locator('.settings [data-testid="permission-screenRecording"] [data-testid="optional"]').count(), 0, "required while on");
        } else {
          await section.getByText("Windows needs no permission").waitFor();
          assert.equal(await page.getByTestId("permission-screenRecording").count(), 0);
        }
        // Off again keeps nothing on; on again starts by hand.
        await section.getByTestId("screenshots-on").uncheck();
        await eventually(async () => (await sim.view("settings")).screenshots.mode === "off", "off");
      } finally {
        await sim.stop();
      }
    });
  }
});
