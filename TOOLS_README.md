# S-wind 工具集

> 本文件已于 2026-12-17 按 ARCHITECTURE.md、pipelines/README.md 和 src/bin/swind.rs 更新。旧版列出的
> batch_optimizer、paper_generator 仍是 src/bin 下的历史二进制，但不是当前推荐流程；旧的 Linux 路径（/home/jouly/AI/Valhalla/s-wind-sim）已作废。

## 主入口：`swind`

`bash
cargo build --release --bin swind
swind help
`

| 命令 | 作用 |
|---|---|
| `swind explore <seq> [--mode fast\|verified\|loop\|full] [--kb path] [--save-pending]` | 序列探索。默认 loop；verified / loop / full 为分级路径；fast 为未分级快路径，结果不能作为结论。full：Fate 探索（Formula/Grade）→ Voyager 反推 Fate 公式 → Space；反推失败打印 WARNING。SDK：`swind_sdk.runner.explore` / `Client.explore` / Fate op `industry.swind.explore`。 |
| `swind fit <data.json> [--grid N] [--top K] [--out path]` | 单纯形网格上的穷举精确权重拟合（闭包可证）。 |
| `swind pipeline <manifest.json \| dir>` | 固定端到端流程：知识库 → 行业穷举优化器 → Fate verified/self-loop/full + Voyager 反推 → 拟合 → 审核队列 → 证据 → 报告（可选发布）。SDK：`runner.pipeline` / `Client.pipeline` / `industry.swind.pipeline`。见 pipelines/README.md。 |
| `swind industry ...` | 行业包目录、标准、知识库插件自检（`industry library check`）、路由与交付组装。 |
| `swind subjects / export / ai-host / evidence / ingest` | 见 `swind help`。 |
| `swind list / optimize / paper / batch` | 旧版项目目录命令，仍保留在 CLI 中，不是当前推荐流程。 |

## pipeline 输出

全部写入 manifest 的 `output_dir`（相对路径以仓库根目录为基准）。优化器通过环境变量 `SWIND_OUTPUT_DIR`
（或 `--out-dir` 参数）得到同一目录，用于写自己的 CSV/JSON。示例可执行文件在实际的 cargo target 目录下查找
（支持 `CARGO_TARGET_DIR`）。

## 研究脚本

`src/bin/` 下的其余二进制（如 fate_exhaustive_latex、swind_unified_model_v2 等）是历史研究实验，不是产品入口。
