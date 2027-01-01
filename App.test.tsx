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

test("phone: Home lists the test data", async () => {
  const app = await open(".");

  expect(app.texts()).toContain("Data list");
  expect(app.texts()).toContain("Name");
  expect(app.texts()).toContain("Amount");
  expect(app.texts()).toContain("A-1024");
  expect(app.texts()).toContain("1,280.00");
  expect(app.texts()).toContain("Refunded");
});

test("phone: a Home subsection opens and Back returns", async () => {
  const app = await open(".");

  // The counter's value lives in the app, not in a page.
  for (let i = 0; i < 5; i++) {
    await app.press("Tap");
  }
  expect(app.texts()).toContain("5");

  // A subsection replaces the Home page while the tab bar stays.
  await app.press("Page layout");
  await app.waitFor("A note on this section.");
  expect(app.shows("Data list")).toBe(false);
  expect(app.texts()).toContain("Home");

  // While a subsection is open the tab bar slides down out of sight: its
  // tabs are disabled and take no presses.
  const tabsHidden = app
    .accessibility()!
    .children.filter((c) => c.role === "tab");
  expect(tabsHidden.length).toBe(4);
  expect(tabsHidden.every((t) => t.disabled)).toBe(true);

  // A subsection's page lists test data long enough to scroll: the first
  // entries show at once, the last only after scrolling down.
  expect(app.texts()).toContain("Test data");
  expect(app.texts()).toContain("A-1024 · 1");
  expect(app.shows("A-1025 · 2")).toBe(true);
  await app.scroll("id:section-scroll", 600);
  expect(app.shows("A-1028 · 13")).toBe(true);
  // The list holds fifty rows, so scrolling further down still moves.
  expect(app.texts().filter((t) => t.includes("·")).length).toBe(50);
  await app.scroll("id:section-scroll", 4000);
  expect(app.shows("A-1025 · 50")).toBe(true);

  // Back returns to Home with its state kept.
  await app.press("Back");
  await app.waitFor("Data list");
  expect(app.texts()).toContain("5");
  expect(app.shows("A note on this section.")).toBe(false);

  // The tab bar slides back up: its tabs are enabled again.
  const tabsShown = app
    .accessibility()!
    .children.filter((c) => c.role === "tab");
  expect(tabsShown.length).toBe(4);
  expect(tabsShown.every((t) => !t.disabled)).toBe(true);
});

test("phone: choosing a row highlights it", async () => {
  const app = await open(".");

  await app.press("Discover");
  await app.press("Platform idioms");
  // The check mark ("✓") only appears on the row that is selected.
  expect(app.texts()).toContain("✓");
});

test("phone: the dialog page shows what each dialog closed with", async () => {
  const app = await open(".");

  await app.press("Dialog");
  expect(app.texts()).toContain("None yet");

  // A system alert: the test answers it as the user would.
  app.onDialog((dialog) => (dialog.title === "Discard changes?" ? "Discard" : null));
  await app.press("Alert");
  await app.waitFor("discard");

  // The app's own dialog: a card with its buttons, gone once one is pressed.
  await app.press("Open dialog");
  await app.waitFor("Publish the draft?");
  await app.press("Publish");
  await app.waitFor("publish");
  expect(app.shows("Publish the draft?")).toBe(false);
});

test("phone: the app shows in the device's language", async () => {
  // iOS names Simplified Chinese `zh-Hans-CN`: it falls back to `zh`.
  const app = await open(".", { locale: "zh-Hans-CN" });

  expect(app.texts()).toContain("首页");
  expect(app.texts()).toContain("一套 Rust 界面，同时适配手机和桌面。");

  await app.press("设置");
  expect(app.texts()).toContain("外观");
});

test("phone: Settings switches the language in place", async () => {
  const app = await open(".");

  await app.press("Settings");
  // Each language is named in itself, whatever the language shown.
  await app.press("日本語");
  await app.waitFor("言語");
  expect(app.texts()).toContain("設定");
  expect(app.texts()).toContain("ホーム");

  // Following the system again brings back the device's English.
  await app.press("システムに合わせる");
  await app.waitFor("Language");
  expect(app.texts()).toContain("Home");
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

test("desktop: a Home subsection opens and Back returns", async () => {
  const app = await open(".", { platform: "macos" });

  await app.press("Navigation");
  await app.waitFor("A note on this section.");
  expect(app.shows("Taps")).toBe(false);

  await app.press("Back");
  await app.waitFor("Taps");
  expect(app.shows("A note on this section.")).toBe(false);
});
