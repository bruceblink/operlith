# Operlith 交互原型

[打开当前原型](Operlith-V0.5-Interactive.html)可查看七个工作区。下载 HTML 后可直接用浏览器打开。原型不需要启动服务。

当前版本基于已确认的 V0.5 原件继续打磨，保留 Facet 标志、工作区和浅色、夜间、密度及 Focus 设置。原始文件可从 [V0.5 归档提交](https://github.com/bruceblink/operlith/blob/e703f87134803b26834d92805644434f6b610288/docs/prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html)查看。原件的 SHA-256 为 `5ce81114b9f8db398c5000e8caa0a50fb0663cb1c13e3b42fb8bd7e412def6c9`。

## 打磨内容

- 首页筛选后，资源列表、主操作和详情显示同一个资源。无匹配项时可清除筛选。
- 支持从搜索框按 Enter 打开匹配资源。键盘选择和页面跳转保留可见焦点。
- 调整工作区标题、导航和资源列表的层次，减少重复说明。
- 调整窄屏顶部布局、列表和详情入口，便于在较小屏幕上查看内容。

## 数据范围

所有资源、查询结果、连接状态和活动记录均为浏览器中的合成示例。操作不会访问真实数据库、文件、网络、凭据或系统资源。刷新页面会重置状态。原型不参与桌面程序的编译和打包。

## 本地复验

在仓库外的临时目录安装 Playwright。下面命令中的 `REPO_DIR` 请改为仓库的绝对路径。安装 Chromium 后执行检查，截图会写入临时目录。

```sh
REPO_DIR=/absolute/path/to/Operlith
TEST_DIR=$(mktemp -d)
cd "$TEST_DIR"
npm install --prefix . playwright@1.66.1
npx playwright install chromium
export NODE_PATH="$TEST_DIR/node_modules"
CHECK_DIR="$REPO_DIR/docs/prototypes/operlith-v0.5"
node "$CHECK_DIR/verify.cjs"
node "$CHECK_DIR/mobile-test.cjs"
node "$CHECK_DIR/reach.cjs"
node "$CHECK_DIR/contrast.cjs"
```

如使用已安装的 Chrome，可将 `OPERLITH_CHROMIUM_PATH` 设为其可执行文件的绝对路径。

2026 年 12 月 26 日，在 macOS ARM64 使用 Playwright 1.66.1 和 Chrome 159.0.8154.113 复验。工作流脚本通过 109 项检查，其中包含搜索、键盘、进程筛选、前进后退和两种桌面尺寸下首页主操作的可见性断言。竖屏脚本通过 614 项检查，覆盖 140 个页面状态。控件命中通过 16 项检查。两种主题的 14 组指定颜色对比最低为 4.86:1。工作流和竖屏脚本均未记录 JavaScript 错误或 HTTP(S) 请求。

这些结果覆盖浏览器模拟。真实移动设备、屏幕阅读器和原生桌面体验仍需单独验收。
