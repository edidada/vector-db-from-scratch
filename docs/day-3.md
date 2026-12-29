# Day 3：邻近图搜索与 NSW 索引

## 目标

实现图遍历辅助函数、邻居剪枝以及单层 NSW（Navigable Small World）近邻图的构建与查询。

## 完成内容

### 1. 图搜索与剪枝（`vector-db-starter/core/src/graph.rs`）

- `search_layer(dataset, metric, query, adjacency, entry_points, ef, allowed_rows)`
  - 双堆结构：
    - 候选堆 `BinaryHeap<Reverse<Neighbor>>`：按 `(distance, row)` 最小者优先展开；
    - 结果堆 `TopK`：保留最接近的 `ef.max(1)` 个候选，堆顶为当前最差者。
  - 跳过越界 entry（`>= allowed_rows` / adjacency / dataset）、重复入口和非有限距离。
  - 弹出候选若比结果堆最差者更差则停止；相等时继续展开（严格停止边界）。
  - 邻居必须是 `allowed_rows` 内的有效行，未访问且距离有限才加入候选与结果。
  - 最终按公开 `(distance, row)` 顺序返回最多 `ef` 个结果。
- `prune_neighbors(dataset, metric, owner, neighbors, max_connections)`
  - 去重、去掉 owner 自身与越界行；
  - 按“到 owner 的距离升序、距离相同按行号升序”排序；
  - 截断到 `max_connections`，再按行号升序回写，保证确定性。
- 同时实现了 Day 4 使用的 `greedy_search` 基础（严格按 `(distance, row)` 改进，受 `allowed_rows` 限制）。

### 2. NSW 索引（`vector-db-starter/core/src/nsw.rs`）

- 配置校验：
  - 先验证数据集与度量（Cosine 零范数检查）；
  - 要求 `max_connections > 0`、`ef_construction >= max_connections`、`ef_search > 0`。
- 构建阶段：
  - 第一行作为初始入口点；
  - 后续每一行 `r` 调用 `search_layer(..., allowed_rows = r, ef = ef_construction)`，只在前 `r` 行构成的图中搜索；
  - 取最近的至多 `max_connections` 个候选，建立双向边；
  - 对每个受影响的老节点执行 `prune_neighbors`；
  - **双向边修复**：若剪枝丢弃了任意一条边（不只是新行反向边），同时删除对端的反向边，保持整张图严格对称、无重边、无自环且度数不超过上限；
  - 每轮将入口点更新为最新插入的行。
- 查询 `search_with_ef(query, k, ef_search)`：
  - 先校验查询（维度、有限性、度量）；
  - 拒绝 `ef_search == 0`；
  - 从当前入口点调用 `search_layer`，宽度为 `ef_search.max(k)`，最后截断到 `k` 个结果。

## 涉及文件

- `vector-db-starter/core/src/graph.rs`
- `vector-db-starter/core/src/nsw.rs`

## 验证

- `cargo xtask test-through day_06` 中 Day 3 测试通过：
  - `search_layer` 越界过滤、重复入口去重、等距前沿继续扩展、`ef` 收窄；
  - `prune_neighbors` 去重/截断/确定性排序；
  - NSW 非法配置、Cosine 零范数、重复构建一致、图的双向性/无自环/无重边/度数上限；
  - 查询校验、宽度下限 `ef_search.max(k)`、连通样本上 `ef_search = 64` 的结果与 `FlatIndex` 完全一致。
- DataFusion SQLLogicTest `vector.03-nsw.slt` 通过，计划 leaf 为 `VectorIndexScanExec: index=nsw ...` 并返回预期 5 行。