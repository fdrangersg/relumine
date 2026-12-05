# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 项目状态

处于第一阶段（单机战斗原型）的起步：

- 已落地：cargo workspace、`crates/sim`（定点数、带种子随机数、JSON 数据加载与校验、一个可走位和跳跃的玩家、快照、事件、状态哈希、回放测试）、`crates/sim-ffi`（C ABI 与测试）、`data/game.json`。
- 已落地：Unity 工程 `client/`（2D URP 模板）、C# 绑定（`client/Assets/Scripts/Native/`）、最小薄壳（`client/Assets/Scripts/Game/`：固定步长驱动、键盘与手柄输入、占位方块显示）、Unity 侧的绑定测试和薄壳冒烟测试。
- 尚未开始：攻击与受击判定、怪物与 AI、正式美术与音频、`proto/`、`docs/`、服务端。

下文未落地的部分是已确定的规划；标注"待定"的部分落地后要回来更新。

## 项目定位

一款原创的横版卷轴清版动作 RPG（2D 精灵，带纵深移动，房间制副本），目标平台 macOS。个人项目，非商用。

内容边界（硬约束）：

- 只借鉴类型和机制（浮空、倒地、抓取、霸体、硬直、连招取消、技能树、装备强化、疲劳值、房间制副本、评分与翻牌）。
- 世界观、游戏名、职业、技能名、怪物、NPC、地图、剧情、UI 外观、音乐音效全部原创。不沿用任何现有游戏的名称、角色、关卡或美术风格。
- 不使用任何现有商业游戏的客户端资源、拆包素材、泄露的服务端或数据文件，也不为其写解析器或导入工具。
- 美术和音频只用自制素材、占位素材或授权明确的素材（CC0 等），来源记在 `docs/ASSETS.md`。
- 游戏名称暂定《溯光》（英文 Relumine）；仓库目录名只是工作代号，不出现在游戏内。代码里的标识符、包名、窗口标题用 `relumine`。

## 技术栈

- 战斗核心：Rust，编成原生动态库供 Unity 调用，同一个 crate 将来被服务端直接引用。
- 客户端：Unity 6（具体补丁版本以 `client/ProjectSettings/ProjectVersion.txt` 为准）。C# 只做薄壳：渲染、输入采集、UI、音频。
- 服务端：Rust（tokio + axum + sqlx + PostgreSQL），第三阶段才开始。
- 协议：Protobuf，定义放 `proto/`，两端各自生成代码。

## 目录规划

```
Cargo.toml        cargo workspace 根
crates/
  sim/            战斗核心：纯逻辑，无 IO、无线程、无系统时钟
  sim-ffi/        cdylib，把 sim 包成 C ABI 给 Unity 用
  server-*/       服务端各 crate（第三阶段）
client/           Unity 工程
data/             技能、怪物、装备、动画帧、房间等数据表（JSON）
proto/            .proto 定义
docs/             设计文档与素材来源记录
```

## 架构

### 核心原则：玩法状态只存在于 `sim`

所有玩法规则只写在 `crates/sim` 里，只写一遍：实体状态机、攻击框/受击框判定、硬直、浮空、伤害结算、技能冷却、AI、掉落随机。Unity 侧不保存、不推算、不修改任何玩法状态；需要新的玩法行为时改 Rust，不要在 C# 里补逻辑。

`sim` 必须是确定性的：相同的初始数据、随机种子和输入序列，产生逐帧相同的状态。因此：

- 固定逻辑帧 60 tick/s，由调用方驱动 `step`，`sim` 内部不读时钟。
- 随机数只用 `sim` 内带种子的生成器。
- 不依赖 `HashMap` 的遍历顺序；实体按稳定 ID 顺序处理。
- 位置和速度用定点数类型（从第一天起，不留浮点再迁移）。
- 不依赖 Unity、不做文件或网络 IO；数据由调用方以字节传入。

确定性是后续回放测试、服务端校验和组队帧同步的共同前提。

已落地的具体约定：

- 定点数是 `sim::Fx`（Q16.16，底层 `i32`）。所有运算饱和而不是回绕，debug 与 release 结果一致；release 配置也开着 `overflow-checks`。`sim` 里禁止浮点运算（crate 级 `deny(clippy::float_arithmetic)`）和 `unsafe`。
- 随机数是 `sim::Rng`（SplitMix64），状态哈希用自带的 FNV-1a，不用 `std` 的默认哈希器（跨 Rust 版本不保证稳定）。
- 数据表里的数值一律是整数：距离和坐标用世界单位（参考分辨率下 1 单位 = 1 像素），速度用单位/秒，加速度用单位/秒²，时长用帧。加载时一次性换算成每 tick 的定点数。JSON 开了 `deny_unknown_fields`，字段拼错会直接报错。
- Y 轴正方向是远离镜头（屏幕上方）。
- 目前整份数据是一个 JSON 文档（`data/game.json`，带 `format_version`）。表多起来之后怎么拆分和打包待定。

### FFI 边界（`sim-ffi` 与 Unity 之间）

接口保持粗粒度，每逻辑帧只跨几次边界，不做逐实体调用：

- 创建/销毁世界（传入数据表字节和随机种子）。
- `step`：传入本帧各玩家的输入指令。
- 读取快照：把所有实体的渲染所需状态（位置、朝向、动画 ID 与帧号、血量等）写进调用方提供的缓冲区。
- 取出事件：本帧产生的命中、死亡、掉落、音效特效触发等，供表现层消费。
- 重新加载数据表（用于不重启编辑器调参）。

约束：

- 只暴露 C ABI 的普通函数和 `#[repr(C)]` 的扁平结构；不跨边界传 Rust 所有权或回调。
- Rust panic 不得穿过边界：每个导出函数用 `catch_unwind` 包住并返回错误码。
- C# 侧的绑定集中在 `client/Assets/Scripts/Native/` 一处；快照和事件结构改动时两侧同步改，并带一个版本号在创建世界时校验。

已落地的具体约定（`crates/sim-ffi/src/lib.rs`）：

- 导出函数统一前缀 `relumine_`，全部返回 `RELUMINE_*` 状态码（0 为成功）；出错后用 `relumine_last_error` 取本线程的错误描述。
- 跨边界的结构 `PlayerInput`、`EntitySnapshot`、`Event` 定义在 `sim` 里并标了 `#[repr(C)]`。改它们的布局或含义、改导出函数签名或状态码，都要递增 `sim-ffi` 的 `ABI_VERSION`；`abi_struct_layouts` 测试会在布局变化时失败来提醒。
- 快照里的坐标是 `Fx` 的原始 `i32`，C# 侧除以 65536 得到浮点数用于显示。
- 快照和事件的缓冲区由调用方提供；容量不够时返回 `RELUMINE_ERR_BUFFER_TOO_SMALL` 并写回所需数量，事件不会丢。事件跨多个 tick 累积，取出后才清空。
- 调用中发生 panic 后该世界被标记为不可用，之后的调用都返回 `RELUMINE_ERR_PANIC`，只能销毁重建。

### Unity 薄壳

- 固定步长循环采集输入并调用 `step`，渲染帧在相邻两个快照之间插值。
- 表现层按快照驱动精灵、排序、镜头，按事件播放特效和音效；UI 只读快照。
- 精灵、音频等表现资源由数据表里的 ID 映射到 Unity 资源，映射表放客户端。

已落地的具体约定：

- `Relumine.Native` 程序集不引用 UnityEngine（`noEngineReferences`），只有 P/Invoke 声明、镜像结构和 `SimWorld` 封装。`SimWorld` 是 C# 侧调用原生库的唯一入口。
- 场景不手工连线：`GameBootstrap` 在进入 Play 时用代码创建 `Sim` 对象（挂 `SimRunner` 和 `WorldView`）。`Assets/Scenes/Prototype.unity` 只提供相机和全局 2D 光源。
- `SimRunner` 以 60 tick/s 驱动 `step`，保留最近两帧快照；`WorldView` 在两帧之间插值。一次点按可能落在两个 tick 之间，所以按下沿会被锁存到下一个 tick。
- 显示换算：100 个模拟单位 = 1 个 Unity 单位；高度 Z 画成屏幕上的额外 Y，绘制顺序由纵深 Y 决定。
- 数据表目前直接从仓库的 `data/game.json` 读取，只在编辑器里有效；打包进玩家构建的方式待定。Play 时按 F5 重新加载数据表。
- 原生库不进版本库：`client/Assets/Plugins/macOS/libsim_ffi.dylib` 被忽略，克隆后要先构建并拷贝进去，否则 Unity 侧会报 `DllNotFoundException`。
- 操作：方向键或 WASD 走位，空格或 C 跳跃；手柄用十字键或左摇杆加南键。
- 工程装了 `com.unity.pipeline` 包，供 Unity CLI（`unity` 命令）驱动打开着的编辑器。CLI 的编辑器控制命令要求编辑器开着 `client/`，这与下文的批处理测试互斥。

已知的工作流限制：Unity 编辑器加载原生库后不会卸载，重新构建 `sim-ffi` 后要重启编辑器才生效。所以调手感优先改 `data/` 并走"重新加载数据表"；需要改 Rust 的逻辑先用 `cargo test` 和回放测试验证，再进编辑器看效果。

### 战斗模型

- 坐标：X 为横向，Y 为纵深（地面上下走位），Z 为高度（跳跃和浮空）。命中判定在 X/Z 平面比对攻击框与受击框，再检查 Y 方向的纵深容差。渲染排序按 Y。
- 动画是精灵帧动画；每个动画帧携带自己的攻击框、受击框和可取消窗口，由 `data/` 定义。帧数据属于玩法数据，由 `sim` 解析；Unity 只拿动画 ID 和帧号去显示对应精灵。
- 打击感参数（顿帧、击退、浮空力、硬直时长）属于攻击数据，不写死在代码里。
- 加内容（新技能、新怪物、新房间）应当只改 `data/`，不改代码。

### 权威模型与服务端

- 第一、二阶段是纯单机，`sim` 跑在客户端进程里。
- 第三阶段的服务端负责账号、角色存档、背包、城镇同步和组队撮合。副本战斗仍在客户端跑；服务端可以引用同一个 `sim` crate，用客户端上报的输入序列和种子重放来校验结算，不需要另写一套战斗逻辑。
- 第四阶段的组队副本用帧同步：服务端只转发输入，各客户端跑同一份 `sim`。
- 城镇与聊天走 TCP 或 WebSocket；战斗输入转发走 KCP/UDP。

## 路线图

1. 单机战斗原型：一个角色、一个房间、三种怪物，把手感调好。
2. 单机内容闭环：城镇、副本选择、多房间副本与 Boss、掉落、背包与装备、技能树、本地存档。
3. Rust 服务端：登录、云存档、城镇多人同步、结算重放校验。
4. 组队副本：帧同步。

每一阶段做完能玩再进入下一阶段；不要提前搭后面阶段的结构。

## 测试策略

- 玩法判定的测试全部写在 `crates/sim`，用 `cargo test` 跑，不需要启动 Unity。
- 回放测试：固定种子加一段输入序列，断言若干帧后的状态哈希。改动玩法规则导致哈希变化时，确认是预期变化后再更新基准。基准在 `crates/sim/tests/replay.rs`。
- `sim` 的测试用 `crates/sim/tests/fixtures/` 下的固定数据，不用 `data/game.json`，这样调手感不会动到测试预期；`data/game.json` 只有一个"能加载"的测试。
- Unity 侧只测绑定和表现，不测玩法规则。

## 命令

Rust 工具链版本由 `rust-toolchain.toml` 固定，在仓库内直接用 `cargo` 即可。以下 Rust 命令已核实可用：

```bash
cargo build
cargo test                        # 全部测试（sim 与 sim-ffi）
cargo test -p sim                 # sim 全部测试
cargo test -p sim <test_name>     # 单个测试
cargo test -p sim --test replay   # 只跑回放测试
cargo test --release              # 确认 release 配置下结果一致
cargo clippy --all-targets -- -D warnings
cargo fmt --check

# 构建原生库，产物在 target/release/libsim_ffi.dylib（arm64）
cargo build -p sim-ffi --release
```

Unity 侧，以下命令已核实可用（从仓库根目录执行）：

```bash
# 把原生库放进 Unity 工程（克隆后必做；改了 Rust 之后重做，并重启 Unity 编辑器）
cargo build -p sim-ffi --release
cp target/release/libsim_ffi.dylib client/Assets/Plugins/macOS/

# Unity 侧测试（版本号以 client/ProjectSettings/ProjectVersion.txt 为准）
UNITY="/Applications/Unity/Hub/Editor/6000.6.12f1/Unity.app/Contents/MacOS/Unity"
"$UNITY" -batchmode -projectPath "$PWD/client" -runTests -testPlatform EditMode \
  -testResults "$PWD/client/test-results-edit.xml" -logFile -
"$UNITY" -batchmode -projectPath "$PWD/client" -runTests -testPlatform PlayMode \
  -testResults "$PWD/client/test-results-play.xml" -logFile -
```

批处理跑测试的注意事项：

- 不要加 `-quit`，`-runTests` 跑完会自己退出；退出码 0 是全部通过，2 是有测试失败。结果在 NUnit XML 里，编译错误在日志里搜 `error CS`。
- 同一个工程不能同时被两个 Unity 实例打开：编辑器开着 `client/` 时批处理会失败，先关掉编辑器。
- 批处理模式没有垂直同步，渲染帧远多于模拟 tick。PlayMode 测试里等待要按 tick 数或真实时间，不要按帧数。
