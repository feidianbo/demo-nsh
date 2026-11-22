// The app's behaviour, checked headless. By default an app opens as a phone
// (`Os::Ios`, `Idiom::Phone`), so the first tests drive the bottom tab bar;
// the last opens the same root as a desktop and drives the sidebar.

import { test, open, expect } from "nsh/test";

test("phone: the bottom tab bar switches pages", async () => {
  const app = await open(".");

  // Home is the tab the app starts on.
  expect(app.texts()).toContain("Home");
  expect(app.texts()).toContain("One Rust UI that fits a phone and a desktop.");

  // Discover replaces the page with its selectable list.
  await app.press("Discover");
  expect(app.texts()).toContain("Tap a row — the list is a native scroller.");
  expect(app.texts()).toContain("Native backends");

  // Settings replaces it with the appearance control.
  await app.press("Settings");
  expect(app.texts()).toContain("Appearance");
});

test("phone: the counter reacts to taps", async () => {
  const app = await open(".");

  expect(app.texts()).toContain("0");
  await app.press("Tap");
  expect(app.texts()).toContain("1");
  await app.press("Tap");
  expect(app.texts()).toContain("2");

  await app.press("Reset");
  expect(app.texts()).toContain("0");
});

test("phone: choosing a row highlights it", async () => {
  const app = await open(".");

  await app.press("Discover");
  await app.press("Platform idioms");
  // The check mark ("✓") only appears on the row that is selected.
  expect(app.texts()).toContain("✓");
});

test("desktop: a sidebar and a header replace the tab bar", async () => {
  const app = await open(".", { platform: "macos" });

  // The sidebar names the app; the layout note reads as a desktop.
  expect(app.texts()).toContain("NSH Demo");
  expect(app.texts()).toContain("Desktop sidebar");

  // The same signals drive navigation from the sidebar.
  await app.press("Settings");
  expect(app.texts()).toContain("Appearance");
});
