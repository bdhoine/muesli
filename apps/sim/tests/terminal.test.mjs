// Settings > Terminal (REQUIREMENTS T3 to T5): the Terminal control switch off by default, the
// install row and the shell snippets of the platform, in both skins.
//   cargo build -p muesli-sim && node --test apps/sim/tests/*.test.mjs
import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { eventually, startSim } from "./sim.mjs";

describe("terminal", () => {
  for (const skin of ["mac", "windows"]) {
    test(`${skin}: the section, the switch, the install row and the snippets`, async () => {
      const sim = await startSim({ scenario: "a-day-of-meetings", skin });
      try {
        const page = await sim.open("settings");
        await page.getByTestId("settings-terminal").waitFor();
        const headings = (await page.locator(".settings > h2").allTextContents()).map((t) => t.trim());
        assert.equal(headings[headings.indexOf("Languages") + 1], "Terminal", "after Languages");
        assert.equal(headings[headings.indexOf("Terminal") + 1], "Permissions", "before Permissions");

        // The switch is off by default and says who it lets in.
        const control = page.getByTestId("terminal-control");
        assert.equal(await control.isChecked(), false);
        await page.getByText("any program on this computer that can run muesli").waitFor();
        await control.click();
        await eventually(async () => (await sim.view("settings")).terminal.enabled === true, "switched on");
        assert.equal(await page.getByTestId("terminal-control").isChecked(), true);

        // Install, then Remove undoes it.
        await page.getByTestId("terminal-status").getByText("Not installed").waitFor();
        await page.getByTestId("terminal-install-button").click();
        await page.getByTestId("terminal-status").getByText("Installed", { exact: true }).waitFor();
        assert.equal(await page.getByTestId("terminal-install-button").count(), 0);
        await page.getByTestId("terminal-remove-button").click();
        await page.getByTestId("terminal-status").getByText("Not installed").waitFor();

        // The snippets: one shell at a time, picked by tabs. zsh, bash and fish everywhere,
        // PowerShell on Windows only.
        for (const shell of ["zsh", "bash", "fish"]) {
          await page.getByTestId(`shell-${shell}`).click();
          await page.getByTestId(`snippet-${shell}`).waitFor();
          assert.equal(await page.locator("[data-testid^=snippet-]").count(), 1, "one snippet at a time");
          const text = await page.getByTestId(`snippet-${shell}`).locator("pre").textContent();
          assert.ok(text.includes("muesli completions"), `${shell}: ${text}`);
          assert.ok(text.includes(skin === "mac" ? "/Applications/Muesli.app/Contents/Resources/cli/muesli" : "muesli.exe"), text);
        }
        assert.equal(await page.getByTestId("shell-powershell").count(), skin === "windows" ? 1 : 0);
        await page.getByTestId("shell-zsh").click();
        await page.getByTestId("snippet-zsh").getByRole("button", { name: "Copy" }).click();
        await page.getByTestId("snippet-zsh").getByRole("button", { name: "Copied" }).waitFor();
      } finally {
        await sim.stop();
      }
    });
  }
});
