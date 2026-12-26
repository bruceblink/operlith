# Operlith V0.5 交互设计原型

这是 2026 年 12 月 26 日用户确认的 V0.5 视觉与工作流基线。后续在原生实现中迭代，不将原型当作产品实现。

- [可交互原型](Operlith-V0.5-Interactive.html)：下载后直接在浏览器中打开，不需启动服务。
- 保留 Facet 品牌、七个入口（Home、Develop、Data、Connect、Observe、Activity、Settings）、浅色和夜间模式、密度与 Focus 模式。
- 竖屏支持自适应导航、单列文件、完整数据记录、可折叠 Resources 和 Details，以及较大触摸目标。
- 数据和操作均为合成示例，不访问真实文件、Git、SQL、SSH、账号、凭据或系统资源。原型不参与桌面程序编译和打包。
- 原始 HTML 与已评审的 V0.5 交付文件及评审 ZIP 内对应文件字节完全一致，SHA-256 为 `5ce81114b9f8db398c5000e8caa0a50fb0663cb1c13e3b42fb8bd7e412def6c9`。

## 验证

2026 年 12 月 26 日，在 macOS ARM64 使用 Playwright 1.66.1、Chrome 159.0.8154.113 的无头浏览器重新执行原评审测试：

- 工作流回归：106/106。
- 竖屏响应式：614/614，五种尺寸、两套根字号、两种主题、七个工作区，共 140 个页面状态。
- Resources / Details 首个控件命中：16/16。
- 两种主题的 14 组指定颜色对比采样最低 4.86:1。
- 两个主要测试均无 JavaScript 错误或 HTTP(S) 请求。

上述为浏览器模拟证据，不代表真实 iPhone、Safari、原生桌面窗口、整站辅助技术或生产性能验收。此前 V0.5 桌面截图对照结果为七个工作区在排除底部版本标记后的像素差为零。

## 复验方法

在独立临时目录使用 Node.js 和 Playwright 1.66.1；已有 Chromium 或 Chrome 可设置绝对路径环境变量 `OPERLITH_CHROMIUM_PATH`，否则使用 Playwright 安装的 Chromium。测试会在运行目录生成截图，请在项目外运行。控件命中失败或指定颜色对比低于 4.5:1 时，对应脚本返回非零退出状态；对比断言基于未舍入数值：

```sh
PROTOTYPE_DIR=/absolute/path/to/operlith/docs/prototypes/operlith-v0.5
npm install --prefix . playwright@1.66.1
npx playwright install chromium
export NODE_PATH="$(pwd)/node_modules"
node "$PROTOTYPE_DIR/verify.cjs"
node "$PROTOTYPE_DIR/mobile-test.cjs"
node "$PROTOTYPE_DIR/reach.cjs"
node "$PROTOTYPE_DIR/contrast.cjs"
```

保留现有 GPUI Kit 1.0.0 与 GPUI 0.3.0 渲染路线；2026 年 12 月 26 日用户撤回 GPUI Fast 迁移决定。原型归档不改动 Cargo 依赖、默认入口、现有开发分支或用户数据。
