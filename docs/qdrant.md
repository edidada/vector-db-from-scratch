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

## 7. 国内外工业界应用案例

> 说明：Qdrant 官方客户案例以欧美企业为主，国内公开的“具名企业 + Qdrant 生产环境”案例相对较少，下面区分“生产应用”“生态采用”和“选型/性能验证”，避免把验证或评估案例误写成生产落地。

### 7.1 国外生产应用案例

| 企业/机构 | 行业 | 场景与 Qdrant 用法 | 公开效果 |
|---|---|---|---|
| HubSpot | 企业软件 / CRM | 自建向量服务 VaaS 统一承载语义检索，使用 named vectors、混合检索、多阶段查询和量化；支撑 200 亿+ 向量 | 新集群启动从数小时缩短到数分钟，支持按召回质量与成本调节量化和磁盘存储 |
| Flipkart | 电商 | 信任与安全团队构建多租户相似度服务：图片相似做欺诈检测、地址聚类、内部 RAG；Java gRPC SDK + Prometheus | 欺诈检测耗时从 9 小时降到 1 分钟以内 |
| OpenTable | 餐饮 / 在线预订 | Concierge AI 餐饮助手，基于 6 万+ 餐厅数据，使用稀疏向量、细粒度 payload 过滤（可过滤到单家餐厅）和 Qdrant Cloud | 全球多区域上线，满足延迟预算和元数据精确过滤需求 |
| Bazaarvoice | 电商 / 评论数据 | 十亿级商品评论向量，按客户/商品/类目做 payload 多租户隔离，结合量化与 VPC 内 Kubernetes 自托管 | 目标亚 100ms 查询、约 98% 最近邻召回，避免“先全库 ANN 再后过滤” |
| Dailymotion | 视频 / 媒体 | 4.2 亿+ 视频内容推荐，多语言句向量编码标题、标签和转写文本，结合正负样本查询与 payload 过滤 | 每天 1300 万+ 推荐请求，相似检索约 20ms，新视频处理从数小时降到分钟级 |
| Sprinklr | 客户体验 / SaaS | 统一客户体验平台的 RAG、FAQ 机器人和客服相似案例检索，看重集合级调优、量化和内存映射 | 官方案例称检索基础设施成本降低约 30% |
| GlassDollar | 金融 / 创新发现 | 从 Elasticsearch 迁移到 Qdrant，做企业创新匹配和高召回检索 | 基础设施成本降至原来的约 60%，用户收藏行为增长 3 倍 |
| Bayer / Kakao / Lucy | 医药、科技、金融 | Bayer 企业级搜索、Kakao 内部 AI 服务台、Lucy 280 万+ SEC/DART 监管文件混合检索与元数据过滤 | 官方客户页收录的行业级生产案例 |

### 7.2 国内应用与生态采用情况

| 企业/项目 | 类型 | 情况说明 |
|---|---|---|
| Dify（LangGenius） | 国内开源 AI 应用平台生态 | Dify 的 Docker Compose 和 Helm 企业部署均支持将 Qdrant 作为内置/可选向量库，说明 Qdrant 已进入国内主流 RAG 平台的默认技术选型范围 |
| SmartX（志凌海纳） | 国内超融合厂商性能验证 | 在 SMTX OS 超融合平台对 Qdrant v1.18.2 做百万到千万级向量测试，验证量化 + rescore 在 16GB 内存下承载千万级向量工作集约 31GB，保持 570+ QPS 和 0.93+ 召回率；属于基础设施适配验证，非终端业务生产案例 |
| 得物 | 国内电商选型评估 | 社区图搜和 AI 鉴别场景需要十亿级向量、90ms 内延迟；在 Milvus 与 Qdrant 间评估后，因业务快速扩缩容、DBA 的 Go 技术栈和国内社区支持选择 Milvus，同时认可 Qdrant 架构更简单、无需 etcd/Pulsar 等外部组件 |

**国内落地判断：** Qdrant 在国内更多出现在 RAG 平台默认集成、开发者自托管和基础设施厂商适配测试中；超大规模电商/搜索类核心业务目前公开案例仍以 Milvus 等国内生态更成熟的向量数据库为主。若团队追求轻量部署、混合检索和 payload 过滤，Qdrant 是优先候选；若需要十亿级以上、频繁弹性扩缩容和国内社区支持，则需重点评估 Milvus。

### 参考来源

- Qdrant Customers：https://qdrant.tech/customers/
- HubSpot 200 亿+ 向量实践：https://product.hubspot.com/blog/building-the-ai-retrieval-infrastructure-behind-20-billion-vectors-at-hubspot
- Flipkart Trust & Safety 案例：https://qdrant.tech/blog/case-study-flipkart/
- OpenTable Concierge 案例：https://qdrant.tech/blog/case-study-opentable/
- Bazaarvoice 案例：https://qdrant.tech/blog/case-study-bazaarvoice/
- Sprinklr 案例：https://qdrant.tech/blog/case-study-sprinklr/
- GlassDollar 案例：https://qdrant.tech/blog/case-study-glassdollar/
- Dailymotion 推荐实践（二手整理）：https://www.woshipm.com/ai/6511487.html
- SmartX Qdrant 性能验证：https://www.smartx.com/blog/2026/08/smtxos-qdrant-test/
- 得物向量数据库落地实践：https://cloud.tencent.com/developer/article/2551970
- Dify Docker 向量库配置：https://github.com/langgenius/dify/blob/main/docker/README.md
- Dify 企业版内置 Qdrant 文档：https://enterprise-docs.dify.ai/zh/3.10.x/deploy/advanced-configuration/vector-database

## 8. 本仓库中的验证情况

本仓库在 GitHub Actions 的 `Embedding search demo` 工作流中使用 `qdrant/qdrant:v1.21.0` service container 跑过端到端验证：

- COCO val2017：5,000 张图片经 CLIP ViT-B/32 编码为 512 维向量，500 条 caption 查询，Qdrant `COSINE` 检索 Top-1 = 0.270、Top-5 = 0.510；
- 代码片段：5 段代码经 Qwen3-Embedding-0.6B 编码为 1024 维向量，Top-1/Top-5 均为 1.000；
- 解决了单批 5,000 点 JSON 超过 32MB 请求限制的问题，改为每批 256 点分批 upsert 后通过。

WSL 本机部署使用 Qdrant 1.21.0 musl 二进制，systemd user 服务管理，配置位于 `~/.config/qdrant/config.yaml`，数据位于 `~/.local/share/qdrant/`，REST 地址 `http://localhost:6333`。