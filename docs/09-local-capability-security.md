# Ramag 本地能力安全合同与证据边界

状态：现行独立安全规范。研发顺序只在 [01-development-plan.md](01-development-plan.md) 维护。不依赖 PAP；外部客户端只有经本地授权的可选互操作。来源：[清理前完整历史技术记录](https://github.com/bruceblink/ramag-platform/blob/6468e6fc1b34e0cf7d1462fb40c7da7b7cff992c/docs/09-pap-desktop-worker-integration.md)。历史联合路线、PAP Phase 排期已经退役，实际安全证据不因此失效或扩大。

## 权限、资源、执行和结果

- 默认拒绝 AI 接入和出站；能力、具体资源 ID、资源代次、调用者、期限、效果、输出预算与取消均须显式绑定。重新配置、撤销或身份变化使旧授权失效。外部批准不得扩大本地许可；连接凭据只交给必要的本地执行器。结果、日志与审计不返回秘密，不执行结果中的外部指令。
- 本地独立安装、运行和退出。不允许 UI、CLI、IPC 或 MCP 绕过能力授权；不允许任意路径、任意命令、任意 SQL 或越权资源。数据出站独立授权。AI 读取与人类交互使用共享领域语义和独立会话/配额；危险写入需要明确对象、差异、审批及回读。真实数据库使用最小权限账号；SQL 关键词不构成安全边界。
- 先实现无 GUI 只读能力合成及真实隔离试验；唯一存储 owner、身份/ACL、崩溃恢复、真实数据回读证明后才使用正常用户存储。Unix peer credential、Windows 命名管道 ACL 与其他平台机制分别核验；禁止第二进程直接打开现有 Redb 会话或复制凭据。
- 生产执行须可信安装字节和版本锚定、实际封存/验证、原始句柄与唯一 owner、真实进程作用域和持续保管、闭集文件描述符。预算超限、授权拒绝、启动/取消/完成竞态、父进程/保管失效均须验证。只有实际 wait、完整受控后代退出、流关闭及资源核验后才能报告回收成功；未知状态失败关闭、保留归属、拒绝自动接管或恢复授权。
- 跨平台摘要源不等于跨平台受控 Worker。Linux、macOS、Windows 只能报告已验证的实际 ISA/OS/权限/机制；未支持机制保持关闭，不回退到不安全的普通路径执行。
- 可选受控桌面操作仅在结构化接口不足且独立安全合同通过后研究：用户接管、锁屏、撤销、窗口身份变化后停止输入，实际本机范围受限。不得用视觉自动化绕过权限。

## J1-A 确切证据与未验收条件

- [采样入口](../crates/ramag-infra-system/src/summary.rs)、Linux [受控调用原型](../crates/ramag-infra-system/src/summary/invocation.rs)：三平台 CPU/内存摘要源，Linux-only 执行路径。macOS 采样 [Desktop CI 51508238443](https://github.com/bruceblink/ramag-platform/actions/runs/51508238443) 四项成功。未验证三平台生产授权门面与取消回收。
- [Worker 镜像](../crates/ramag-infra-system/src/summary/worker_image.rs) 及 [固定真实样本测试](../crates/ramag-infra-system/src/summary/invocation/custodied/tests/atomic/real_sample.rs)：`3a61502a0062e8b10b8488ecba952992d5202db0` 真实 sealed fixture 与 `/proc/self/exe` 字节摘要一致，篡改与错误摘要被拒绝。Linux 专项 1/1、254 通过/82 忽略、进程边界 4/4，[Desktop CI 51563172631](https://github.com/bruceblink/ramag-platform/actions/runs/51563172631) 四项成功。不是对生产 Launcher、安装身份或信任根验收。
- [原始子进程夹具](../crates/ramag-infra-system/src/summary/invocation/fixture_child.rs)、[custodied 原型](../crates/ramag-infra-system/src/summary/invocation/custodied.rs) 和 [scope custody](../crates/ramag-infra-system/src/summary/scope_recovery/kernel/custody.rs)：固定直接 child、原 pidfd、闭集 FD、实际双流 EOF、成员拒绝、有限作用域/后代及故障恢复的实验。Sprite Linux 专项 5/5、atomic 19/19、库 254/81 ignored、边界 4/4，[CI 50607414490](https://github.com/bruceblink/ramag-platform/actions/runs/50607414490) 四项成功。瞬时成员集合、pidfd、EOF 或固定 fixture 不能证明生产持续隔离、任意后代树或所有真实取消。
- 更早故障矩阵、持久化中断、owner/guardian 故障和实际原始日志索引保存在 [旧完整证据](https://github.com/bruceblink/ramag-platform/blob/6468e6fc1b34e0cf7d1462fb40c7da7b7cff992c/docs/09-pap-desktop-worker-integration.md)；完整 cgroup 实验另见 [2026-12-19 实验](testing/2026-12-19-cgroup-tree-lab/RESEARCH.md)。

## 尚待冻结的设计决策

以下是候选条件，不是生产授权或已冻结合同：

1. 专用 Worker 签名清单与发布身份；不能用 Ramag App 或测试 harness 的摘要冒充 Worker 信任根。密钥保管/轮换/撤销、防回滚持久化、更新后的身份验证仍待定义。
2. 首期建议仅 Linux 固定受控能力，缺 sealed memfd/procfs/pidfd/隔离能力即拒绝，Windows/macOS 需另行验证。候选不等于已批准平台承诺。
3. 建议短生命周期唯一 custodian 独占实际 wait/reaper，guardian 观察与 fence；失效时 Unknown 并拒绝新授权。自动接管需独立决策，原身份和真正回收不能重建或推断。
4. 实际安装文件启动、原句柄移交、exec FD 清单、连续所有权、取消/完成竞态和完整后代/管道回收尚未通过生产路径验收。J1-A 保持开放；J1-B 与任何真实 AI 能力不得跳过这部分。

J2/J3 仍需定义并验证能力 Schema、身份验证、版本、资源作用域、限额、审计、审批、撤销、幂等及崩溃恢复。具体实现完成前不称为可用 AI 工具平台。
