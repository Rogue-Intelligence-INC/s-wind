# 外挂行业知识库 → S-wind 计算

S-wind 是**计算引擎**（精确有理数 EPR、穷举、Closure、evidence、门禁）。  
本目录是**外挂行业知识库**：把行业标准里的可计算量挂到引擎上，供模型 `bind` 后参与计算。

```
knowledge_base/**/*.json          ← 外挂（常量 / 公式 / 恒等式 / Not computed）
        │  Library::load + bind
        ▼
S-wind 计算驱动（examples/*_optimize.rs + pipeline）
        │  穷举 · data-check · rank · OPTIMUM
        ▼
evidence / 报告
```

改外挂里的有理数 → 计算结果变。  
缺 key、恒等式失败、常量未 bind → **算不下去**（fail-closed）。

客户标签、路由、交付文风属于产品壳（`src/product`），**不是**知识库本身。

## 多通道交付（Excel / 图纸 / 3D / AI）

代数结果 [`SolutionBundle`] 是唯一真相；`swind industry assemble … --dir out/` 或 `swind export drawings` 投影为兼容通道：

| 通道 | 文件 | 兼容 |
|------|------|------|
| envelope | `delivery.json` / `--out` | `swind.delivery.v1` |
| markdown | `industry.md` | 工程师备忘 |
| excel | `excel/*.csv` + `workbook.json` | Excel / Sheets（UTF-8 BOM CSV） |
| 图纸 | `drawings/plan.svg` + `plan.dxf` | 浏览器 / Inkscape / AutoCAD / LibreCAD |
| 3D | `scene_3d.json` + `scene_rank1.obj` + `scene_rank1.gltf` | Blender / MeshLab / FreeCAD / three.js |
| AI | `ai_context.json` | OpenAI Chat messages + tools + guardrails（禁止把 PENDING 说成 OK） |

规划包络（AABB 示意），**不是**盖章施工图。图纸见 [`EXPORT_DRAWINGS.md`](EXPORT_DRAWINGS.md)；按领域对接行业软件 / AI 见 [`EXPORT_INTERFACES.md`](EXPORT_INTERFACES.md)。

```bash
cargo run --bin swind -- industry assemble examples/industry_request_steam.json examples/industry_evidence_fixture.json --dir /tmp/swind_out
cargo run --bin swind -- export all --pack steam_electrification --dir target/swind_export
cargo run --bin swind -- export list-profiles
```
---

## 外挂在计算里做什么

| 步骤 | API / 约定 | 作用 |
|------|------------|------|
| 载入 | `Library::load("knowledge_base/…/x.json")` | 挂上外挂 |
| 取值 | `lib.bind("ID", "key")` / `bind_i` | 每个进模型的量必须来自外挂 |
| 自检 | 顶层 `identities` | 用 EPR 验库内代数关系（可带 `rel_tol`） |
| 范围 | `source` 含 `Not computed` | 标准存在但不进计算 → 自动 PENDING |
| 证明接入 | `lib.announce()` | 打印 `library-check`：唯一常量全量绑定；PENDING scope |
| 库检查 | `swind industry library check [path\|all]` | 不跑 optimiser：parse → bind 全部 key → 验 identities |

Pipeline 要求：stdout 出现对应 `library-check: <path>`；Not-computed id 必须有 PENDING 确认；禁止 OK 行点名 Not-computed id。

快速自检（仅外挂契约，不跑搜索）：

```bash
cargo run --bin swind -- industry library check all
cargo run --bin swind -- industry library check knowledge_base/engineering/steam_electrification.json
```

---

## JSON 契约（计算用）

```json
{
  "domain": "人类可读领域名",
  "identities": [
    {
      "name": "co2_vs_epa",
      "lhs": "GAS_BOILER.co2_kg_per_kwh",
      "rhs": "GAS_BOILER.epa_kg_per_mmbtu / GAS_BOILER.kwh_per_mmbtu",
      "rel_tol": "1/1000"
    }
  ],
  "formulas": [
    {
      "id": "GAS_BOILER",
      "name": "…",
      "latex": "\\dot F=\\dot Q/\\eta_b",
      "variables": { "eta_b": "…" },
      "values": {
        "efficiency": "41/50",
        "co2_kg_per_kwh": "181/1000"
      },
      "source": "出处；可核对条款"
    },
    {
      "id": "CSA_B51_ONTARIO",
      "name": "…",
      "latex": "\\text{CRN / registration}",
      "source": "… Not computed."
    }
  ]
}
```

规则：

1. **`values` 只放有理数**（`n` 或 `n/d`）。浮点叙述写在 `source`，不进决策算术。  
2. **进计算的量必须能 `bind`**；每个 `id.key` 在 `announce` 前至少 bind 一次。  
3. **库内关系写 `identities`**（如 `ID = OD - 2·t`），由引擎验，不要只靠示例里的近似打印。  
4. **算不了的标准写 `Not computed`**（注册、listing、AHJ）——外挂声明范围，引擎不假装算过。  
5. **禁止重复 `id.key`**。

参考实现：`engineering/steam_electrification.json`、`engineering/pipeline_cleaning.json`。

---

## 计算驱动（如何用外挂算）

外挂本身不跑搜索。驱动是 optimiser example（或等价嵌入代码）：

1. `load` 外挂 → 用 `bind` 构造参数 → `announce`  
2. 声明**有限**设计空间，穷举；`evaluated == declared`（Closure）  
3. 可行解全部 `evidence::rank`（有几条报几条）  
4. data-check 以 `: OK` / `: PENDING` 结尾  
5. 打印 `OPTIMUM`；可选 baseline / sensitivity（`SWIND_PARAMS`）

Pipeline 的 `"libraries": ["knowledge_base/…"]` 声明本次挂载哪些外挂，并核对 `library-check`。

---

## 目录

```
knowledge_base/
├── taxonomy.json           # 行业总表（与科目分开）
├── sectors/                # 行业 basic 外挂
├── subjects/               # 各科目科学库（与行业分开）
│   ├── taxonomy.json
│   ├── LIST.md
│   └── mathematics/ physics/ …
├── cs/                     # 【新类目】计算机科学离散决策包（与行业/科目分开）
│   ├── taxonomy.json
│   ├── LIST.md
│   └── *.json              # Amdahl / Little / Roofline / quorum …
├── engineering/            # 行业 compute 包
├── geophysics/ logistics/
├── physics/ …              # 旧参考条目（可与 subjects 并存）
└── README.md
```

**类目分开（总表见 `CATEGORIES.md`）：**

| 类目 | 路径 | 列表命令 |
|------|------|----------|
| 行业 | `sectors/` + `engineering/` | `swind industry packs` |
| 科目科学 | `subjects/` | `swind subjects list` |
| CS | `cs/` | `swind cs list` |
| OR / Data / Quality | `or/` `data/` `quality/` | `swind or\|data\|quality …` |
| Edu / Finance / Reliability | `edu/` `finance_ops/` `reliability/` | 对应 `list\|check` |
| Logistics / DOE / Climate | `logistics_net/` `design_doe/` `climate_acct/` | 对应 `list\|check` |

总表：`CATEGORIES.md`。

```bash
python tools/gen_category_index.py
cargo run --bin swind -- reliability check
cargo run --bin swind -- climate_acct check
```

### 成熟度

| 级别 | 位置 | 含义 |
|------|------|------|
| **basic** | `sectors/**` | 完整壳：DESIGN_SPACE、扇区单位/物理套件、经济假设、标准锚点、OK/PENDING/evidence 策略、AHJ/listing `Not computed` + identities；`library check` 可全量自检 |
| **compute** | `engineering/` 等 | 全量可 bind 行业表值 + identities + optimiser/pipeline |

维护：

```bash
python tools/expand_taxonomy.py   # 可选：追加行业行
python tools/gen_basic_kb.py      # 从 taxonomy 重生 sectors/**
python tools/analyze_kb.py        # 统计 + 跑 library check，写 ANALYSIS.json
```

领域演示库（无 `values` 的条目）可供论文/Blondle 引用；**参与 S-wind 行业计算的外挂必须带可 bind 的 `values`（或明确 Not computed）。**  
`swind industry library check all` **只检查**带 ≥1 个 `values` 的计算外挂；0-value 参考包会被跳过。

扩展基本行业库（联网维护 taxonomy 后重生成）：

```bash
python tools/gen_basic_kb.py
```

禁止在 basic 包里编造未核对的标准表数；表值只在升级为 compute 包时按版次核对写入。

---

## 新外挂最小清单

1. 定标准：哪些量进计算，哪些只 PENDING  
2. 写 JSON：`values` + `identities` + `Not computed`  
3. 写计算驱动：全量 `bind` → 穷举 → 全量 `rank`  
4. 挂 pipeline：`libraries` + optimiser example  
5. 跑通：`library-check` 全绑定、恒等式 OK、Closure、evidence 分割成立  

实现入口：`src/industry.rs`（`Library`）、`src/compliance.rs`（诚实门禁）、`src/evidence.rs`（结果协议）。
