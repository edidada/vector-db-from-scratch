# Qdrant 特性说明

Qdrant 是一个用 **Rust** 编写的开源向量搜索引擎（Apache-2.0），定位是可生产使用的向量数据库，同时保持单二进制部署的轻量性。它提供 REST 与 gRPC 接口，核心围绕“向量 + payload 过滤 + 近似最近邻索引”构建。

## 1. 核心数据模型

- **Collection**：向量集合，类似关系库中的表，但 schema 更灵活。
- **Point**：由 `id`、一个或多个向量、可选 `payload`（JSON 元数据）组成。
- **Named vectors**：一个 point 可以同时拥有多个命名的稠密向量，例如 `image`、`text`、`title`，便于多模态或多字段检索。
- **Sparse vectors**：支持稀疏向量，可在同一套查询接口中做关键词/稀疏特征检索，并与稠密向量混合。
- **Multivectors**：一个 point 保存多个向量（如 ColBERT 风格的 token 级向量），配合 late interaction 做更细粒度的相似度计算。
- **Payload 索引**：可对 payload 字段建立索引，支持按数值、关键词、地理位置、布尔值等条件过滤，减少全量扫描。

## 2. 索引与检索能力

- **HNSW**：默认的近似最近邻索引，支持余弦、欧氏、点积等距离度量；支持可过滤 HNSW（filterable HNSW），在过滤条件存在时仍尽量沿图结构检索。
- **量化压缩**：支持标量量化（Scalar）、乘积量化（Product）和二进制量化（Binary），用于降低内存占用、提升大集合检索吞吐；支持将向量放在磁盘上（on-disk vectors）。
- **精确与近似检索**：既可做精确暴力检索用于对照，也可使用 HNSW 做近似检索。
- **Query API**：支持 `prefetch` 多路召回、结果融合（RRF、DBSF 等）、分组查询、范围查询、推荐/发现类查询、带 score 阈值与分页的检索。
- **混合检索**：可在一次查询中组合多个向量字段（稠密/稀疏）的召回结果并融合排序，适合“语义 + 关键词”场景。
- **过滤**：payload 条件可直接下推到检索过程，支持嵌套字段、数组、地理范围等条件组合。
- **Collection alias**：支持集合别名，便于蓝绿切换、版本迁移和零停机重建索引。

## 3. 存储与可靠性

- **单二进制**：核心服务是一个 Rust 可执行文件，默认监听 `6333`（HTTP REST）和 `6334`（gRPC）。
- **持久化**：使用 WAL + 存储引擎持久化数据，服务重启后可恢复集合与索引；支持磁盘存储路径、快照目录独立配置。
- **Snapshots**：集合级/全量快照，用于备份、迁移和恢复。
- **分布式模式**：支持分片（sharding）与副本（replication），通过内置共识机制维护集群元数据；不需要像部分向量数据库那样强制依赖外部 etcd、对象存储和消息队列。
- **水平扩展**：集合可配置分片数和副本数，支持多节点部署；单机模式与分布式模式使用同一套 API。

## 4. 部署与运维

- **部署形态**：预编译二进制、Docker 镜像、Kubernetes/Helm、Qdrant Cloud 均可。
- **跨平台二进制**：官方 Release 提供 Linux GNU 与 musl 构建；在 glibc 较旧的系统上可直接使用 musl 静态构建。
- **配置方式**：`config/config.yaml` 配合环境变量（`QDRANT__...`）覆盖配置。
- **接口与可观测性**：REST/gRPC API、健康检查、Prometheus 指标、日志；Docker 镜像自带 Web UI（裸二进制不包含 `static` 目录时 Web UI 不可用）。
- **安全**：支持 API Key、TLS；多租户可通过 collection、payload 过滤和分片隔离实现，RBAC 等能力在云服务/企业版中提供。
- **多租户模式**：支持单集合内按 payload 做租户隔离，也支持按 collection/shard 隔离，适合 SaaS 场景。

## 5. 生态与客户端

- 官方与社区客户端覆盖 Python（`qdrant-client`）、Rust、Go、Java、JavaScript/TypeScript、C# 等。
- 与 LangChain、LlamaIndex 等 RAG 生态集成较完整。
- 支持从原始向量直接写入，也支持通过 payload 保存原文、URL、标签等业务字段，实现“向量检索 + 元数据过滤 + 结果回表”。

## 6. 适用场景与边界

**适合：**

- RAG 知识库、语义搜索、图文/多模态检索；
- 推荐系统、相似商品/相似内容检索；
- 需要较强 payload 过滤和混合检索的在线服务；
- 单机或中小规模集群、希望部署运维简单的团队；
- 需要单二进制、低资源占用、快速启动的场景。

**不太适合或需要评估：**

- 百亿级向量、需要独立扩缩容存储/计算/查询组件的超大规模平台；
- 强依赖 GPU 索引加速的训练/推理一体化场景；
- 需要完整关系型 SQL、事务和多表 JOIN 的业务（Qdrant 不是关系数据库，定位是向量检索引擎）。

## 7. 本仓库中的验证情况

本仓库在 GitHub Actions 的 `Embedding search demo` 工作流中使用 `qdrant/qdrant:v1.21.0` service container 跑过端到端验证：

- COCO val2017：5,000 张图片经 CLIP ViT-B/32 编码为 512 维向量，500 条 caption 查询，Qdrant `COSINE` 检索 Top-1 = 0.270、Top-5 = 0.510；
- 代码片段：5 段代码经 Qwen3-Embedding-0.6B 编码为 1024 维向量，Top-1/Top-5 均为 1.000；
- 解决了单批 5,000 点 JSON 超过 32MB 请求限制的问题，改为每批 256 点分批 upsert 后通过。

WSL 本机部署使用 Qdrant 1.21.0 musl 二进制，systemd user 服务管理，配置位于 `~/.config/qdrant/config.yaml`，数据位于 `~/.local/share/qdrant/`，REST 地址 `http://localhost:6333`。