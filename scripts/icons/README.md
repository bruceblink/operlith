# Operlith Facet 图标

[交互原型](../../docs/prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html)页眉中的双色 Facet 标志是图形和颜色的来源。

- `operlith-mark-dark.svg` 保留原型的两个切面和颜色，用于原生工作台页眉。
- `operlith-mark-light.svg` 提供浅色背景使用的切面颜色。
- `operlith.svg` 在原型的深青色背景上放置同一标志，用于 macOS、Linux 和 Windows 应用图标。
- `operlith.ico` 包含 Windows 使用的七种尺寸。

修改应用图标后，在 macOS 运行 `python3 scripts/icons/build-ico.py` 从 SVG 生成 ICO。运行 `python3 scripts/icons/check-icons.py` 检查图形、颜色和 ICO 尺寸。macOS 打包脚本从同一 SVG 生成 ICNS。
