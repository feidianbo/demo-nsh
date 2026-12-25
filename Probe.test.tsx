// Temporary: prints what each page shows, to find keys shown instead of text.
import { test, open } from "nsh/test";

for (const locale of [undefined, "en-US", "zh-Hans-CN", "ja-JP"]) {
  test(`probe ${locale ?? "default"}`, async () => {
    const app = await open(".", locale ? { locale } : {});
    const pages: Record<string, string[]> = { start: app.texts() };
    for (const name of ["Discover", "发现", "見つける", "Dialog", "对话框", "ダイアログ", "Settings", "设置", "設定"]) {
      if (app.shows(name)) {
        await app.press(name);
        pages[name] = app.texts();
      }
    }
    console.log(`PROBE ${locale ?? "default"} ` + JSON.stringify(pages));
  });
}
