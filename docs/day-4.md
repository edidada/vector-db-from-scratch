# Day 4：HNSW 分层图索引

## 目标

在 NSW 的基础上实现 HNSW（Hierarchical Navigable Small World）分层图：贪心上下降、分层构建、分层查询。

## 完成内容

### 1. 单层贪心下降（`vector-db-starter/core/src/graph.rs`）

- `greedy_search(dataset, metric, query, adjacency, entry, allowed_rows)`：
  - 从 `entry` 开始计算当前距离；
  - 只考察 `allowed_rows` 内的邻居；
  - 按公开 `(distance, row)` 全序选择最优邻居，仅当严格更优时才移动（距离相等时较小行号胜出）；
  - 由于每次移动都严格改进全序，循环必然停止，返回最终单个交接行号。

### 2. HNSW 索引（`vector-db-starter/core/src/hnsw.rs`）

- 配置校验：
  - 先对数据集执行 `validate_for_metric`；
  - 拒绝 `max_connections == 0`、`ef_construction < max_connections`、`ef_search == 0`、`max_level == 0`。
- 分层与构建：
  - 使用确定性 `DeterministicRng` 逐行抛硬币生成层级：从 0 开始，只要 `coin_flip()` 为真且未超过 `max_level` 就加一；
  - 动态扩展 `layers`，每层为所有数据行保留邻接槽位，不在该层的行保持空表，保证嵌套成员关系；
  - 第 0 行直接作为所有所属层的初始节点并成为全局入口点；
  - 后续行 `r`：
    - 先在高于本行层级的上层从高到低做 `greedy_search(..., allowed_rows = r)`；
    - 再在共享层从高到低做 `search_layer(..., allowed_rows = r, ef = ef_construction)`；
    - 取最近的至多 `max_connections` 个候选，建立双向边；
    - 对每个受影响端点做 `prune_neighbors`，并同步删除所有被剪掉边的反向边，保持每层无重边、无自环、双向、度数受限；
    - 将下一层的入口更新为当前最近候选（若存在）；
  - 仅当新行层级高于旧 `top_level` 时，才把全局入口点更新为新行。
- 查询 `search_with_ef(query, k, ef_search)`：
  - 先校验查询（维度、有限性、度量）并拒绝 `ef_search == 0`；
  - 从全局入口点在 `top_level` 到第 1 层依次执行 `greedy_search`；
  - 将最终单行入口交给第 0 层 `search_layer`，宽度为 `ef_search.max(k)`；
  - 截断并返回最近的 `k` 个结果。

## 涉及文件

- `vector-db-starter/core/src/graph.rs`
- `vector-db-starter/core/src/hnsw.rs`

## 验证

- `cargo xtask test-through day_06` 中 Day 4 测试通过：
  - `greedy_search` 边界与等距行号决胜；
  - HNSW 非法预算、Cosine 零范数、同 seed 重提高度一致性；
  - 每层邻接表无重边、无自环、双向、度数不超过 `max_connections`、越层行邻接为空、邻居均在对应层内；
  - 查询校验、宽度下限、同层连接样本上与 `FlatIndex` 高宽度召回一致、上层贪心下降定位正确。
- DataFusion SQLLogicTest `vector.04-hnsw.slt` 通过，计划 leaf 为 `VectorIndexScanExec: index=hnsw ...` 并返回预期 5 行。