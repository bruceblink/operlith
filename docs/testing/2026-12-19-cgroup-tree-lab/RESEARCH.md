# Rust/Linux cgroup v2 完整进程树回收研究

本文保留当时的研究结果。产品名称和路径已按当前命名调整。实际环境、命令和资源名称见[原始研究记录](https://github.com/bruceblink/operlith/blob/a4926430eedf30275c794cbb647743a28cdf158a/docs/testing/2026-12-19-cgroup-tree-lab/RESEARCH.md)。

日期：2026-12-19（北京时间）
状态：独立研究完成；固定受控树原生实验通过；生产集成及阶段验收未完成。

## 1. 来源与既有证据

- [PR #115](https://github.com/bruceblink/operlith/pull/115) 于 2026-12-18 15:08:35（北京时间）合并，合并提交为 `0d3a1cd8d63938ecf4f4bcbf314f23e6b28ce28f`。
- [验收评论](https://github.com/bruceblink/operlith/pull/115#issuecomment-7833144811)，核对候选 head `1322b34a2af82da82183cbd0fb10167c8206e6cc`、父提交 `019c328dc7172ec3a3a92d356580e71f31293a36`，受测树 `8717df7c1a848e08de8e50188ed77f80a58da910`。
- 评论记载活跃密封专项 5/5、atomic 18/18、254 单测及 4 集成通过，Desktop CI 50233849977 与上一 PR 后置 CI 50233315125 四门禁通过。验收评论是对前轮记录的回读，不是当次重新执行专项。此次独立研究也未复跑上游测试。已只读查看原 Sprite 中的 isolated.log，显示 atomic 18/18 及隔离组清理记录。
- PR 差异扩展固定活跃 Worker 的 lifeline 断开及撤销授权后 lifeline 断开，要求 CustodyUnavailable、无结果、原 pidfd 回收、cgroup.procs 空、无 retained owner、旧授权与新授权拒绝。健康保管情形仍允许明确的新授权恢复。PR 不证明生产 Launcher 或完整进程树回收，J1-A 与 PAP S4-B 保持开放。

研究假设：直接子进程退出或被回收后，后代仍可存活；如果后代处于嵌套 cgroup，父作用域的 cgroup.procs 即使为空，也不能断言整树为空。

## 2. 内核接口对比

### pidfd

pidfd_open 得到稳定的单进程引用。pidfd_send_signal 对该进程发送信号，不依据后来重新查找的数字 PID。poll 可观测退出状态；持有 pidfd 不赋予任意信号权限，也不包含后代信息。pidfd_open 自 Linux 5.3 起提供，P_PIDFD waitid 自 5.4 起支持。

本实验以直接子进程身份安全取得 pidfd，并在已核实成员关系的受控作用域内执行单进程终止反例。未测试 PID 复用、CLONE_PIDFD 或 pidfd poll 事件序列；生产环境宜采用原子创建的原始 pidfd。

### waitid

waitid(P_PIDFD, ..., WEXITED | WNOHANG | WNOWAIT) 查询可回收的退出状态，不消费退出记录。移除 WNOWAIT 才执行实际 wait。WNOHANG 返回成功但 si_pid 为零表示暂时没有退出事件。非子进程即使有 pidfd 也可能返回 ECHILD；重复 wait 在已回收后同样可能返回 ECHILD，必须结合先前成功记录解释。

实验检验 leader 的 CLD_EXITED/CLD_KILLED、具体 si_status、成功回收后的 ECHILD。专用 supervisor 设置 PR_SET_CHILD_SUBREAPER，收养孤儿，使用 waitpid(-1, WNOHANG) 回收其实际拥有的后代，直至 ECHILD。禁止将此全局 waitpid 方式直接复制进存在其他子进程的共享应用进程。

### cgroup.kill

在支持此接口的非根 domain cgroup 写入 1，内核向本组及后代 cgroup 中的进程发送 SIGKILL，处理并发 fork 和迁移竞争。该行为不是永久封闭准入或持续杀灭规则。写入成功不能代替等待；已逃逸到树外的进程不属于目标，D-state 等情形也可能导致排空延迟。threaded cgroup 不支持此操作。

### cgroup.events

populated 是递归存活进程占用状态。父组本地没有成员但子组有成员时仍为 1。可通过文件状态变更通知或有限轮询观察；读取失败、字段缺失、格式异常必须视为未知而非空。本实验采用 2ms 间隔轮询、4s 单次观测上限，未测试事件通知机制。

### cgroup.procs

是所读 cgroup 的直接进程成员列表（非递归），瞬时快照可能因迁移、PID 复用而变化；僵尸不在其中。适合诊断及辅助一致性核查，不应作为完整回收的唯一依据，也不建议将其枚举后按裸 PID 批量终止作为通用替代方案。

## 3. 实验边界及方法

本地会话 Linux 6.18.64 无 Rust 编译器且无 cgroup v2 挂载，未在该环境发起任何终止。
实际选择既有专用开发 Sprite。原始资源名称和环境配置见原始研究记录。
- Linux 6.12.119-fly，x86_64，非 root uid 1001。
- rustc 1.100.1，cargo 1.100.1，libc 0.2.191（锁文件固定）。
- cgroup v2 可读写，既有实验委派目录为空（populated 0），无子组。
- 在该委派目录内新建独占父作用域。使用现有 sudo 权限仅将专用 supervisor shell 迁入新父作用域；没有更改权限、控制器或服务。Rust supervisor 在非 root 身份下创建每个独立子作用域，始终在每个被终止的子树之外。
- 仅运行固定、有限生命周期的实验进程，所有子代先进入实验作用域才创建后代。无任意用户程序，无外部进程迁入。文件标记通过原子 rename 发布；限定 16 次 fork 尝试。未执行生产进程终止。
- 先验证域类型、cgroup v2 文件系统、专用作用域初始为空、kill 接口可写、根组与嵌套组成员与固定 fixture 匹配、leader 尚不可 wait。
- 先观测递归 populated 0，再确认根组及嵌套组 cgroup.procs 为空，实际等待 leader，再回收收养的子进程直至 ECHILD，最后自下而上删除作用域。

固定结构为 supervisor（实验父组之外的每个 kill scope）→ leader（每次新建的根作用域）→ branch（nested 子组）→ leaf（继承 nested）。branch 上的有限 fork 循环产生额外后代。

## 4. 确定性模型测试

Rust 模型不调用内核终止接口。5 个测试通过：
1. 枚举 64 个证据布尔组合，完整回收要求准入关闭、kill 成功、子树空、全部子进程回收、观测未失败。
2. 根成员空不能代替子树空。
3. populated 解析缺少字段、重复字段、非法值和额外字段拒绝。
4. 对单次 fork 相对关闭/kill 的三种抽象顺序进行验证。
5. 保管失效后不可重新授权，即使物理回收完成。

第四项把成功的递归 kill 当作模型输入。模型无法证明内核实现无竞争。重新授权是建议约束，实际授权流程尚未测试。

## 5. 原生实验结果

固定 5 轮 × 6 场景，合计 30 次，全部成功。

- nested（5/5）：验证 leader、branch、leaf 的实际嵌套成员关系；根组 kill 后全部回收。
- pidfd-only（5/5）：只向 leader 的 pidfd 发送 SIGKILL 并成功 waitid，根 cgroup.procs 空、nested 中仍有 2 个活进程、populated=1；再执行递归 kill 才成功排空。
- parent-exit（5/5）：leader 正常退出并成功 waitid，两个后代继续存活，根组空且 populated=1；再递归 kill 才回收。
- race-before-release（5/5）：branch 尚未开始 fork 扩展即取消，全部回收。
- race-after-fork（5/5）：等待第一个额外 fork 的标记才发起取消；每轮实际回收 4 个被收养后代（初始 2 个，额外 2 个），未出现残留。
- race-release（5/5）：释放 fork 循环后立即取消；每轮回收 2 个初始后代，没有观测到额外 fork。因此只能证明取消优先情况下的清理，不能声称实际观测到了同一个 fork 系统调用与 kill 的内核级重叠。

30/30 在终止前对非直接子进程 leaf 的 pidfd 执行 waitid 均返回 ECHILD。30 个 leader 和 70 个被收养后代实际回收（合计 100 个）；所有单次作用域删除成功，外部专用父作用域最终 populated 0 并删除成功。native_exit=0。已回收后重复 waitid 为 ECHILD；实际 leader 状态与场景匹配。

计时：从调用 kill_scope（包含本实验的成员安全检查）开始到确认根 populated=0 和两级组为空，30 次最小 2230 μs，中位数 2300.5 μs，最大 2448 μs。计时包含轮询间隔，不含之后的实际 wait 回收和作用域删除。并非纯内核系统调用时延，样本少，不作为生产性能门禁。

质量检查：5 个 Rust 单测、cargo fmt --check、严格 Clippy（-D warnings）、离线构建通过。首次严格 Clippy 发现未读赋值和手工范围检查问题，已修复并重新运行全部检查。源码四项 SHA-256 与 Sprite 最终构建日志一致；本地日志验证脚本检查 30 次完整记录、六种场景、成员数、回收和删除，全部通过。原始日志来自实际命令结果；本地转存时去掉传输控制字符，不是新实验。

## 6. 建议的 PAP 与工作站回收协议

禁止把 PID 列表或当前目录路径作为可重新授权的凭据。可信 supervisor 应持有原始 pidfd、专用 cgroup 的稳定身份、独占子进程回收权及准入状态。

状态机建议：
1. Running：仅允许通过可信 Launcher 进行准入。为启动使用 clone3(CLONE_INTO_CGROUP | CLONE_PIDFD) 等候选原子方案，避免用户有效载荷在隔离组外运行。此方案需要独立验证内核与权限支持。
2. ClosingAdmission：取消、撤销、保管失效等事件线性化关闭准入，阻断结果发布，等待或协调已经获得启动许可的操作，撤销外部迁移入口。
3. Killing：对绑定的专用非根域递归 kill。错误或不支持时进入 RecoveryBlocked，不以裸 PID sweep 降级。
4. Draining：在有限期限内持续观察 cgroup.events；读取错误、超时、重新 populated 均视为未知或未完成。必要时核对后代组 direct membership；不要将父组 cgroup.procs 空替代递归状态。
5. Reaping：以原始 pidfd 实际 wait 直接 child；由专用 reaper 回收其依法可 wait 的收养后代。结合成功 wait 的证据解释 ECHILD；不能仅凭 ECHILD 断言先前回收完成。
6. Recovered：只有准入关闭、kill 成功、递归无存活进程、全部预期 wait 权限内的后代回收、无观察失败时确认物理回收。再核查保管连续性、授权代次、输出状态，决定是否允许新授权。已经确认保管失效的实例不可重新授权；物理回收与授权恢复分离。
7. RecoveryBlocked：保留句柄、所属作用域及错误证据，不重新准入，不发布成功结果。通过受控可信恢复流程处理。

生产候选应使用目录 FD/稳定对象身份，避免路径替换、重复绑定等问题；本实验使用路径是因为 scope 新建、封闭且无外部干扰，不构成生产安全证明。需要将双流 EOF、结果发布检查及 operlith 已有 CustodyFence 放入协议联合验收，但本实验未修改或调用该生产实现。

## 7. 仍未完成的验证

- 不可信程序主动迁移、可信启动与准入竞争、独立托管者崩溃重启、PID namespace、原子 clone3 启动、pidfd 跨进程移交、目录 FD 路径替换防护。
- 真正的内核 fork/kill 同时发生：本次观测仅为受控顺序和释放竞争，未加内核 tracing；未来可在专用组内扩大样本并验证实际事件顺序。
- threaded cgroup、接口不可用、权限失败、D-state 排空超时、并发外部迁入、异常清理、EINTR 处理、部分失败的生产事务回滚。实验代码的错误清理是尽力而为，不是正式恢复协议。
- 未测试 pidfd poll 或 cgroup.events 通知机制，未验证实际 operlith/PAP 授权状态接入、完整生产任务族、内核版本兼容矩阵。
- 未修改任何远程 Git 仓库、生产权限或阶段门禁。J1-A 与 PAP S4-B 保持开放。

## 8. 复跑与证据

实验包包含固定 Cargo.lock、Rust 源码、README、实际 build/native/cleanup 日志、本地 preflight 日志、机械计算摘要和日志校验脚本。先运行 cargo test --locked --offline，再检查非 root 专用 cgroup 的实际委派，最后按 README 运行原生 CLI。没有专用域时只运行模型，不能用模型替代原生通过。

参考：
- [Linux kernel cgroup v2 文档](https://docs.kernel.org/admin-guide/cgroup-v2.html)
- [Linux pidfd_open(2)](https://man7.org/linux/man-pages/man2/pidfd_open.2.html)
- [Linux waitid(2)](https://man7.org/linux/man-pages/man2/waitid.2.html)
- [Linux PR_SET_CHILD_SUBREAPER(2const)](https://man7.org/linux/man-pages/man2/PR_SET_CHILD_SUBREAPER.2const.html)
