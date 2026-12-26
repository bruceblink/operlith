# Ramag VNext 设计入口

唯一现行产品设计：[Ramag VNext 独立的人机共用本地开发者工作站](docs/10-vnext-product-design.md)。

设计目标是重新构建整个产品体验，包括工具的功能边界、工作流、信息架构、原生界面和性能；不是旧界面换色或延续旧蓝黑原型。用户已确认 V0.5 原型方向，后续按实现反馈逐项调整。V1 唯一生产框架为 GPUI Kit，默认 GPUI Fast；真实原生验收仍待完成。执行顺序只在 [开发计划](docs/01-development-plan.md) 维护，交互最低合同见 [UX-CONTRACT.md](UX-CONTRACT.md)。

旧的主题令牌、样式和原型不再作为 VNext 约束；当前发布版仍可使用，其历史设计和原型保存在 [清理前固定 Git 提交](https://github.com/bruceblink/ramag-platform/tree/6468e6fc1b34e0cf7d1462fb40c7da7b7cff992c)。原有代码、数据、发布、安全与回归能力不因退役设计文档而删除。
