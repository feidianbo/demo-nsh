# 发布说明模板

发布新版本时，`.github/workflows/rust.yml` 的 release 任务会用
`.github/scripts/release_notes.py` 渲染这个模板，生成 Release 的正文。
结构参照 Orca 的发行版说明：标题 → 简介和更新亮点 → 最近版本 → 更新内容（按类别分组）→ 完整变更记录。

脚本会填入下面这些占位符：

- `{{title}}`：标题，如 `demo-nsh 1.0.14`
- `{{intro}}`：一句话简介加更新亮点。默认由提交统计和 `locales/zh.yml` 的 `home.change_<版本号>` 生成，手写文件可覆盖
- `{{recent_releases}}`：最近几个版本的链接和摘要，来自 `src/lib.rs` 的 `CHANGES`
- `{{changes}}`：上一版本以来的全部提交，按新功能、问题修复和其他分组
- `{{full_changelog}}`：与上一版本的完整对比链接

## 手写某个版本的说明

想给某个版本写更有针对性的简介和亮点，新建 `.github/release-notes/v<版本号>.md`
（例如 `.github/release-notes/v1.0.14.md`）。它的内容会替换 `{{intro}}` 这一整段，其余部分仍由脚本自动生成。

## 写作建议

- 简介用一两句话说明这个版本整体改了什么。
- 亮点每条用 `- **标题。** 说明` 的格式，说清楚用户能感受到的变化。
- 修复类问题说明修了什么、影响谁。

---

# {{title}}

{{intro}}

{{recent_releases}}

{{changes}}

{{full_changelog}}
