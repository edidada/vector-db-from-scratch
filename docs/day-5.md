# Day 5：IVF-PQ 残差乘积量化索引

## 目标

在 IVF 粗聚类基础上实现残差乘积量化（IVF-PQ / IVFADC）：训练共享码本、压缩每行编码、查表粗筛并用原始向量全精度重排。

## 完成内容

（`vector-db-starter/core/src/pq.rs`）

### 1. 构建校验

- 仅支持 `Metric::Euclidean`，其他度量返回 `InvalidConfig`。
- 校验 `subquantizers > 0` 且能整除向量维度。
- 校验 `1 <= probes <= partitions <= rows`、`iterations > 0`、`2 <= codebook_size <= min(256, rows)`、`rerank > 0`。

### 2. 粗聚类与残差

- 用确定性 RNG + Fisher-Yates 洗牌选择初始质心，按 `f64` 平方 L2 距离迭代 k-means。
- 空簇从距最近质心最远的数据行中回填。
- 最终质心保存为 `Vec<Vec<f32>>`；再次为每行分配最近列表并计算残差 `x - centroid`。
- 残差转为 `f32`，若溢出为非有限值，返回精确错误：
  `InvalidConfig("IVF-PQ training residuals must remain finite")`。

### 3. 每个子量化器训练码本

- 将每个残差切成 `subquantizers` 段等长连续切片，切片维度为 `dimension / subquantizers`。
- 每个子量化器使用独立的确定性种子（在主 seed 上叠加不同常量倍数），洗牌选择 `codebook_size` 个不同数据行作为初始码字。
- 迭代执行 1D 残差切片 k-means：
  - 以 `f64` 平方 L2 距离分配最近码字；
  - 对非空码字取该切片所有分配点的 `f64` 均值并转回 `f32`；
  - 空码字保持不变；
  - 分配不再变化或达到 `iterations` 后停止。
- 训练结束后，每个残差用每个子量化器的最近码字索引编码为 `u8`，写入对应 IVF 列表；每行恰好 `subquantizers` 字节。

### 4. 查询与重排 `search_with_probes`

1. 校验查询（维度、有限性），拒绝 `probes == 0` 或 `probes > partitions`、`rerank == 0`。
2. 用 `f64` 计算查询到所有粗质心的平方 L2 距离，按 `(distance, partition)` 排序，取前 `probes` 个列表。
3. 对每个探测列表：
   - 计算查询残差 `q - centroid`；
   - 为每个子量化器构建查询切片到码字的 `f64` 平方 L2 查找表；
   - 对列表中每行代码累加查表得分 `table[m][code[m]]`。
4. 汇总所有候选，按 `(score, row)` 排序，保留 `min(max(rerank, k), rows)` 个候选行。
5. 用原始全精度向量计算精确 `f64` 欧氏距离并转为 `f32`：
   - 仅有限且可表示为有限 `f32` 的距离进入结果集；
   - 不可表示的候选被跳过；
   - 若有效结果少于 `k.min(shortlist_len)`，返回精确错误：
     `InvalidConfig("IVF-PQ result distances must remain representable as finite f32")`。
6. 按公开 `Neighbor(distance, row)` 顺序排序并截断到 `k`。

### 5. 表示空间计数

保留并配合测试验证：
- `encoded_bytes()`：所有行 PQ 编码字节数；
- `codebook_bytes()`：所有码本的共享 `f32` 分量字节数；
- `full_precision_bytes()`：保留的原始向量分量字节数。

## 涉及文件

- `vector-db-starter/core/src/pq.rs`

## 验证

- `cargo xtask test-through day_06` 中 Day 5 测试通过：
  - 非欧度量与不可整除维度校验；
  - 同 seed 重建一致、列表之和等于行数、码字有限、字节计数与压缩比关系；
  - 大有限值训练残差溢出错误；
  - 大有限值查询排序保持、粗质心选择排序保持；
  - 不可表示重排距离的错误与忽略逻辑、公开 `(distance, row)` 排序；
  - `probes == partitions` 时与 `FlatIndex` 在 80 行数据上完全一致。
- DataFusion SQLLogicTest `vector.05-ivfpq.slt` 通过，计划 leaf 为 `VectorIndexScanExec: index=ivf_pq ...` 并返回预期 5 行。