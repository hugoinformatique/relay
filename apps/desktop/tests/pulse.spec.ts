import { expect } from "@playwright/test";
import { setup, test, type Stage } from "./app";

test.use({ demo: true });

interface Pulse {
  mood: string;
  lines: { name: string; folder: string; mood: string }[];
}

test("la barre de menus suit le travail, la question puis la fin", async ({ page, stage }) => {
  // Le navigateur n'a pas de barre de menus : le pont rend ce que l'icône montrerait.
  const pulse = async ({ url }: Stage) =>
    (await (await page.request.get(`${url}/demo/pulse`)).json()) as Pulse;
  const mood = () => pulse(stage).then((now) => now.mood);
  await setup(page, stage, "done");
  expect(await mood()).toBe("idle");

  const nav = page.getByRole("navigation", { name: "Navigation" });
  await nav.getByRole("button", { name: "Nouvelle session dans facturation" }).click();
  await page.getByRole("menuitem", { name: "Claude Code" }).click();
  const field = page.getByRole("textbox", { name: "Message à Claude Code" });
  await field.fill("question");
  await field.press("Enter");
  await expect.poll(mood).toBe("asking");
  const [line] = (await pulse(stage)).lines;
  expect(line).toMatchObject({ folder: "facturation", mood: "asking" });

  await page.getByRole("button", { name: "Ne pas répondre" }).click();
  await expect.poll(mood).toBe("done");
  await field.fill("Que reste-t-il à faire sur la facture de ce mois ?");
  await field.press("Enter");
  await expect.poll(mood, { intervals: [80] }).toBe("working");
  await expect.poll(mood).toBe("done");
});
