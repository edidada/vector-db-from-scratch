# Day 2：召回率与 IVFFlat 索引

## 目标

实现 top-k 召回率指标以及 IVF-Flat（倒排文件 + 精确向量扫描）索引的训练与查询。

## 完成内容

### 1. Top-k 召回率（`vector-db-starter/core/src/search.rs`）

- 实现 `recall_at_k(expected, actual, k)`：
  - 只统计前 `k` 个结果；
  - `expected` / `actual` 均按行号去重，重复返回不会抬高召回率；
  - 返回 `命中行数 / 唯一期望行数`；
  - 期望集合为空时返回 `1.0`。

### 2. IVFFlat 索引（`vector-db-starter/core/src/ivf.rs`）

- 配置校验：`1 <= probes <= partitions <= 行数`，且 `iterations > 0`；不符返回 `InvalidConfig`。
- 数据集校验：先调用 `dataset.validate_for_metric(metric)`，Cosine 零范数行返回 `ZeroNorm`。
- 训练阶段：
  - 使用 `DeterministicRng` + Fisher-Yates 洗牌选择初始质心，保证同 seed 可复现；
  - 迭代执行 k-means：按 `Metric::distance` 将行分配到最近质心；
  - 非空簇用 `f64` 累加计算均值；
  - Cosine 质心归一化；若均值为零范数，则回退为该簇中一个已分配的数据行；
  - 空簇从距离其最近质心最远的数据行中重新播种，保持配置的分区数；
  - 训练结束后按最终质心重建每个倒排列表，保证每一行恰好进入一个列表。
- 查询阶段 `search_with_probes(query, k, probes)`：
  - 先校验查询（维度、有限性、Cosine 范数）；
  - 再校验 `1 <= probes <= partitions`；
  - 按质心距离升序（共享 `(distance, row)` 顺序）选择最近的 `probes` 个列表；
  - 用 `TopK` 堆扫描所选列表中的原始向量，返回全局最近的 `k` 个结果；
  - 当 `probes == partitions` 时与 `FlatIndex` 结果完全一致。

## 涉及文件

- `vector-db-starter/core/src/search.rs`
- `vector-db-starter/core/src/ivf.rs`

## 验证

- `cargo xtask test-through day_06` 中 Day 2 的全部测试通过：
  - `recall_reports_result_overlap`（含重复返回、空期望、截断到 `k`）；
  - IVFFlat 非法配置与 Cosine 零范数校验；
  - 同 seed 重建结果一致；
  - Cosine 零均值簇恢复；
  - 全分区扫描与 `FlatIndex` 完全一致、查询校验与非法 probes 校验。
- DataFusion SQLLogicTest `vector.02-ivfflat.slt` 通过，计划中出现 `VectorIndexScanExec: index=ivf_flat ...`，查询结果与预期一致。