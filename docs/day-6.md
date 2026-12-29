# Day 6：召回基准与百分位统计

## 目标

完成最终基准示例 `vector-db-starter/core/examples/recall.rs` 中与索引构建、时延统计相关的最后几处 TODO，并打通全课程累计测试与 SIFT1M 基准入口。

## 完成内容

### 1. 基准索引构建封装（`vector-db-starter/core/examples/recall.rs`）

- `build_nsw(dataset, metric, config)`：调用 `NswIndex::try_new`。
- `build_hnsw(dataset, metric, config)`：调用 `HnswIndex::try_new`。
- `build_ivf_pq(dataset, metric, config)`：调用 `IvfPqIndex::try_new`。
- 封装后保留配置和索引类型校验（如 NSW `max_connections = 0`、HNSW `ef_search = 0`、IVF-PQ 非 Euclidean 或错误子量化器数均返回错误）。

### 2. 百分位统计

- `report_percentiles(sorted)`：
  - 使用 `vector_benchmark_support::percentile` 的最近秩（nearest-rank）算法；
  - 分别取 `p50 = percentile(sorted, 50)`、`p95 = percentile(sorted, 95)`、`p99 = percentile(sorted, 99)`；
  - 与 `summarize` 中的 `latencies.sort_unstable()` 配合，输出确定的 p50/p95/p99 时延指标。

### 3. 累计验证

- 运行 `cargo xtask test-through day_06` 覆盖全部 6 天测试。
- 基准支持模块的 SIFT1M 相关加载/统计逻辑、Day 6 示例自测以及最终完整 CI 流水线全部通过。

## 涉及文件

- `vector-db-starter/core/examples/recall.rs`

## 验证结果（GitHub Actions run 52537556205）

- `cargo fmt --all -- --check` 通过。
- `cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- `cargo xtask test-through day_06`：
  - benchmark support：18 passed；
  - core starter 单元测试：3 passed；
  - core `indexes` 集成测试：21 passed；
  - core `sift_smoke`：5 ignored（依赖外部数据集的冒烟测试保持默认忽略）；
  - core examples `recall` 测试：14 passed；
  - DataFusion starter 测试：9 passed；
  - DataFusion SQLLogicTest：5 passed（Flat / IVFFlat / NSW / HNSW / IVF-PQ）。