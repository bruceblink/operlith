# Operlith — 常用任务封装
# 默认 target 是 help，避免误触发耗时构建。

.PHONY: help \
        install-hooks \
        size-check log-check \
        db-test db-test-up db-test-seed db-test-run db-test-workspace \
        db-test-status db-test-down db-test-clean \
        _db-test-test _db-test-check _db-test-clippy _db-test-fmt \
        dmg dmg-x86 dmg-arm64 mac-package mac-package-test \
        linux-package linux-package-test \
        clean \
        deps-update lock-refresh

.DEFAULT_GOAL := help

# Cargo compile targets must activate MSVC on Windows; Linux and macOS
# continue to use the native Cargo command directly.
CARGO_COMPILE := cargo
ifeq ($(OS),Windows_NT)
CARGO_COMPILE := powershell -NoProfile -ExecutionPolicy Bypass -File scripts/windows/invoke-cargo-msvc.ps1
endif

help:
	@printf "\033[1mOperlith — 常用命令\033[0m\n\n"
	@printf "  \033[36m开发\033[0m\n"
	@printf "    cargo dev           运行 Debug 桌面应用（Windows/Linux/macOS 相同）\n"
	@printf "    cargo dev-release   运行 Release 桌面应用（Windows/Linux/macOS 相同）\n"
	@printf "    make install-hooks  启用提交前源码尺寸检查\n"
	@printf "\n  \033[36m检查\033[0m\n"
	@printf "    cargo check-all     cargo check --workspace --all-targets\n"
	@printf "    make size-check     检查 Rust 文件不超过 600 行（历史基线除外）\n"
	@printf "    make log-check      检查 tracing 操作与错误上下文\n"
	@printf "    cargo fmt-check     cargo fmt --all -- --check\n"
	@printf "    cargo clippy-all    cargo clippy --workspace --all-targets -- -D warnings\n"
	@printf "    cargo test-all      cargo test --workspace\n"
	@printf "\n  \033[36m四数据库集成测试（Docker）\033[0m\n"
	@printf "    make db-test        启动四库 → 重建大数据 → 四库测试与相关检查\n"
	@printf "    make db-test-up     仅启动四库并等待健康检查\n"
	@printf "    make db-test-seed   重建专用测试卷中的全部测试数据\n"
	@printf "    make db-test-run    复用现有数据运行四个数据库 crate 测试\n"
	@printf "    make db-test-workspace 复用现有数据运行全工作区测试\n"
	@printf "    make db-test-status 查看容器健康状态与本地端口\n"
	@printf "    make db-test-down   停止容器，保留数据卷与本地凭据\n"
	@printf "    make db-test-clean  删除专用容器、数据卷与本地凭据\n"
	@printf "\n  \033[36m打包（macOS）\033[0m\n"
	@printf "    make dmg            当前架构：svg → icns → cargo build → Operlith.app → Operlith.dmg\n"
	@printf "    make dmg-x86        交叉编译 Intel mac\n"
	@printf "    make dmg-arm64      交叉编译 Apple Silicon\n"
	@printf "    make mac-package    验证并生成 ARM64 正式 DMG；对外 Release 走 Actions\n"
	@printf "\n  \033[36mLinux x86_64\033[0m\n"
	@printf "    make linux-package  生成 deb、AppImage 与 SHA256SUMS；需在 Linux x86_64 运行\n"
	@printf "    make linux-package-test  测试 Linux 打包命名、版本与桌面元数据\n"
	@printf "\n  \033[36mWindows x64\033[0m\n"
	@printf "    build-windows.ps1   Windows MSVC 构建 debug / release（-Release），产物统一在 target/\n"
	@printf "    package-windows.ps1 Windows 原生打包；正式 Release 统一走 GitHub Actions\n"
	@printf "\n  \033[36m清理\033[0m\n"
	@printf "    make clean          cargo clean\n"
	@printf "\n  \033[36m依赖\033[0m\n"
	@printf "    make deps-update    cargo update\n"
	@printf "    make lock-refresh   删除 Cargo.lock 重新解析（git 依赖会拉最新 master）\n"

ifeq ($(OS),Windows_NT)
install-hooks:
	powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install-githooks.ps1
else
install-hooks:
	./scripts/install-githooks.sh
endif

ifeq ($(OS),Windows_NT)
size-check:
	powershell -NoProfile -ExecutionPolicy Bypass -File scripts/windows/check-source-size.ps1
else
size-check:
	./scripts/check-source-size.sh
endif

log-check:
	bash ./scripts/check-log-convention.sh

# === 四数据库集成测试 ===============================================
# 编排、凭据生成与数据构建均集中在 scripts/db-test，避免 Makefile 承载实现细节。
db-test:
	./scripts/db-test/db-test.sh all

db-test-up:
	./scripts/db-test/db-test.sh up

db-test-seed:
	./scripts/db-test/db-test.sh seed

db-test-run:
	./scripts/db-test/db-test.sh test

db-test-workspace:
	./scripts/db-test/db-test.sh workspace

db-test-status:
	./scripts/db-test/db-test.sh status

db-test-down:
	./scripts/db-test/db-test.sh down

db-test-clean:
	./scripts/db-test/db-test.sh clean

# 脚本内部复用的数据库范围检查；下划线 target 不作为日常入口展示。
_db-test-test:
	$(CARGO_COMPILE) test --locked \
		-p operlith-infra-mysql \
		-p operlith-infra-postgres \
		-p operlith-infra-redis \
		-p operlith-infra-mongodb

_db-test-check:
	$(CARGO_COMPILE) check --locked --all-targets \
		-p operlith-infra-mysql \
		-p operlith-infra-postgres \
		-p operlith-infra-redis \
		-p operlith-infra-mongodb

_db-test-clippy:
	$(CARGO_COMPILE) -DenyWarnings clippy --locked --all-targets \
		-p operlith-infra-mysql \
		-p operlith-infra-postgres \
		-p operlith-infra-redis \
		-p operlith-infra-mongodb

_db-test-fmt:
	$(CARGO_COMPILE) fmt \
		-p operlith-infra-mysql \
		-p operlith-infra-postgres \
		-p operlith-infra-redis \
		-p operlith-infra-mongodb \
		-- --check

# === 打包（macOS）====================================================
# build-dmg.sh 内部：svg→icns、cargo build、组装 .app、打 dmg 全流程。
# 交叉编译目标若未安装 rustup target，脚本会自动 rustup target add。
dmg:
	./scripts/build-dmg.sh

dmg-x86:
	./scripts/build-dmg.sh --target=x86_64

dmg-arm64:
	./scripts/build-dmg.sh --target=arm64

mac-package:
	./scripts/package-macos.sh

mac-package-test:
	./scripts/macos/package-tests.sh

# === 打包（Linux x86_64）============================================
linux-package:
	./scripts/package-linux.sh

linux-package-test:
	./scripts/linux/package-tests.sh

# === 清理 ============================================================
clean:
	cargo clean

# === 依赖 ============================================================
deps-update:
	cargo update

lock-refresh:
	rm -f Cargo.lock
	$(CARGO_COMPILE) check
