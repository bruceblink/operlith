# Operlith VNext 设计入口

唯一现行产品设计：[Operlith VNext 独立的人机共用本地开发者工作站](docs/10-vnext-product-design.md)。

设计目标是重新构建整个产品体验，包括工具的功能边界、工作流、信息架构、原生界面和性能。当前视觉参考为 [PR #127 单文件原型](docs/prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html)。用户选择沿用 GPUI Kit 和 GPUI，已实现独立的原生工作台首页预览。后续阶段的执行顺序见 [开发计划](docs/01-development-plan.md)，交互要求见 [UX-CONTRACT.md](UX-CONTRACT.md)。

旧的主题令牌、样式和原型不再作为 VNext 约束；当前发布版仍可使用，其历史设计和原型保存在 [清理前固定 Git 提交](https://github.com/bruceblink/operlith/tree/6468e6fc1b34e0cf7d1462fb40c7da7b7cff992c)。原有代码、数据、发布、安全与回归能力不因退役设计文档而删除。

## 已确定的品牌

名称：Operlith。图标：Facet，两个互补精密切面围合成 O，区分人类与 AI 能力而共享本地工作空间。软件图标源为 [SVG](scripts/icons/operlith.svg)，项目标志提供 [浅色](scripts/icons/operlith-mark-light.svg) 和 [深色](scripts/icons/operlith-mark-dark.svg) 两个版本。标志使用石墨青、翡翠青、温白。新版本使用 Operlith 安装标识、数据目录和凭据名称。旧版本和用户数据保持原状，程序不执行迁移。
