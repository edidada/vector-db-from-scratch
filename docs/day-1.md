# Day 1：数据集校验与 DataFusion 向量检索入口

## 目标

完成课程第一天要求的数据校验、DataFusion 内存表构建以及向量索引挂载与 top-k 物理计划改写。

## 完成内容

### 1. 核心数据集与查询校验（`vector-db-starter/core/src/dataset.rs`）

- `Dataset::try_new`
  - 拒绝空数据集（`EmptyDataset`）和空向量（`EmptyVector`）。
  - 校验所有向量维度一致，否则返回 `DimensionMismatch`。
  - 校验每个分量有限（非 NaN/Inf），记录出错的向量序号和维度序号。
- `validate_for_metric`
  - Cosine 度量下拒绝零范数数据集行（`ZeroNorm { vector }`）。
- `validate_query`
  - 校验查询维度、有限性（错误中的 `vector` 记为数据集行数）以及 Cosine 零范数查询。

### 2. DataFusion 向量索引接入（`vector-db-starter/datafusion/src/lib.rs`）

- `vector_mem_table`
  - 通过 `Dataset::try_new` 校验 `VectorRow` 列表。
  - 构造 `id: UInt64`、`payload: Utf8`、`embedding: FixedSizeList<Float32>` 的 Arrow `Schema` 与 `RecordBatch`，并注册为 `MemTable`。
- `VectorIndexAttachment::try_new`
  - 解析表引用并从 `SessionContext` 的 `CatalogProviderList` / `SchemaProvider` 中确认传入的 `Arc<MemTable>` 确实是当前注册的同一实例。
  - 读取所有分区的 `RecordBatch`，生成扁平快照与每行位置映射 `RowLocation`，同时保留原始分区结构用于后续校验。
  - 校验向量列唯一存在、类型为 `FixedSizeList<Float32>`、宽度大于 0。
  - 逐行提取向量，拒绝 null 列表和 null 元素，错误信息包含行号。
  - 构建核心向量索引，保存 schema provider、catalog list、表名及 `Weak<dyn TableProvider>`。
- `match_vector_order`
  - 识别 DataFusion 物理排序函数：`array_distance` / `list_distance`（Euclidean）、`array_cosine_distance` / `list_cosine_distance`（Cosine）、`inner_product` / `dot_product`（Dot）。
  - 校验度量与索引一致、排序方向正确（欧氏/余弦升序，点积降序）、向量列名称与投影后字段一致、字面量能精确表示为所配置维度的有限 `f32`，Cosine 查询向量非零。
- `VectorIndexOptimizer::rewrite_sort`
  - 仅匹配带正整数 `fetch` 的单排序表达式 `SortExec`，且其输入必须是来源仍为当前已挂载 `MemTable` 的 `DataSourceExec`。
  - 将匹配的 top-k 计划改写为 `VectorIndexScanExec`。
  - `vector_search.ordered = false`（默认）时保留 `SortExec` 作为最终排序；`ordered = true` 时直接输出带排序属性的向量扫描。
  - 不匹配的查询（多列排序、带 Filter、其他表/列/度量等）保持原 exact 扫描路径。
- `VectorIndexScanExec::selected_rows`
  - 调用索引 `search(query, fetch)`，并检查每个返回 row id 都落在快照行映射范围内。
- `with_fetch`
  - 支持 DataFusion 设置 fetch 上限，保留现有扫描状态；`Some(0)` 返回 `None`。

### 3. 编译修复

- 使用 DataFusion 54 的 `ExecutionPlan::downcast_ref`，不再调用已不存在的 `as_any()`。
- 先将 `Arc<MemTable>` 显式向上转型为 `Arc<dyn TableProvider>`，再降级为 `Weak`。

## 涉及文件

- `vector-db-starter/core/src/dataset.rs`
- `vector-db-starter/datafusion/src/lib.rs`

## 验证

- GitHub Actions `Learner lab` 运行 `cargo fmt --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 与全部 learner tests。
- Day 1 核心校验测试与 DataFusion SQLLogicTest `vector.01-index-match.slt` 通过，包括：
  - 匹配计划显示 `SortExec` + `VectorIndexScanExec: index=flat ... ordered=false`；
  - `SET vector_search.ordered = true` 后仅保留 `VectorIndexScanExec ... ordered=true`；
  - 非目标列、带过滤条件等查询继续使用 exact `DataSourceExec` 路径。