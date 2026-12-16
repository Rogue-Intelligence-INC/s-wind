# S-wind CS category (new — separate from industry & science subjects)

Computer Science **discrete decision packs**: exact EPR enumeration for systems planning.
**Not** a programming language runtime or IDE.

| Pack id | Title | Path |
|---|---|---|
| parallel_speedup | Parallel speedup (Amdahl / Gustafson) | `knowledge_base/cs/parallel_speedup.json` |
| queueing_littles | Queueing — Little's Law capacity | `knowledge_base/cs/queueing_littles.json` |
| roofline_capacity | Roofline attainable performance | `knowledge_base/cs/roofline_capacity.json` |
| quorum_replication | Quorum / replication factor | `knowledge_base/cs/quorum_replication.json` |
| shard_replica_layout | Shard × replica layout | `knowledge_base/cs/shard_replica_layout.json` |
| thread_pool_sizing | Thread / worker pool sizing | `knowledge_base/cs/thread_pool_sizing.json` |
| cache_tier_steps | Cache tier size steps | `knowledge_base/cs/cache_tier_steps.json` |
| bitrate_link_budget | Link bitrate planning markers | `knowledge_base/cs/bitrate_link_budget.json` |

Total CS compute packs: **8**

## Category split

| Category | Path | Role |
|---|---|---|
| Industry | `sectors/`, `engineering/` | Engineering standards / plant design |
| Science subjects | `subjects/` | Math/physics/… markers |
| **CS** | `cs/` | Systems / CS discrete decisions |

```bash
cargo run --bin swind -- cs list
cargo run --bin swind -- cs check
cargo run --example cs_parallel_speedup_optimize
```

## 还可以做什么（下一步机会）

| 方向 | 说明 | 优先级 |
|------|------|--------|
| 补齐 optimiser | queueing / quorum / roofline / shard / thread pool / cache 各写穷举驱动 | 高 |
| 编译器/flag 离散 | opt-level × LTO × codegen-units 枚举（构建配置，非证程序） | 中 |
| DB 索引选型 | 主键/二级/覆盖索引离散组合 + 代价模型有理数 | 中 |
| 一致哈希虚节点 | vnode 数量离散 vs 负载不平衡上界 | 中 |
| 重试/超时策略 | 指数退避参数有理网格 + SLO 门禁 | 中 |
| 编码率表 | Reed-Solomon k/n 离散；纠删码容量 | 中 |
| CI 资源档 | runner 规格 × 并行 job 数穷举 | 低 |
| 形式化证明桥 | 出口到 TLA+/Lean 为 **Not computed** 边界，只做参数空间 | 低 |
| 与 AI 配合 | 已有 `ai_context`；CS memo 禁止把 PENDING 说成「已证明正确」 | 已有 |

不做：通用语言运行时、IDE、任意程序验证、连续性能仿真主路径。
