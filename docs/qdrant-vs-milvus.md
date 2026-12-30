# Qdrant 与 Milvus 对标

Qdrant 和 Milvus 都是开源向量数据库，但设计取舍不同：Qdrant 强调**单二进制、低运维负担、过滤与混合检索体验**；Milvus 强调**云原生分离架构、超大规模横向扩展和丰富的索引/GPU 生态**。二者不是简单的替代关系，选型主要看规模、运维能力和部署环境。

## 1. 总体定位

| 维度 | Qdrant | Milvus |
|---|---|---|
| 核心语言 | Rust | Go + C++（向量内核 Knowhere / segcore 为 C++） |
| 架构风格 | 单二进制优先，内置分布式模式 | 云原生存算分离，组件化集群 |
| 部署门槛 | 低，一个可执行文件即可启动 | 集群较高，依赖外部协调/存储/日志组件；轻量场景可用 Lite/standalone |
| 典型规模 | 单机到中等规模集群 | 从千万级到百亿级向量集群 |
| 强项 | payload 过滤、混合检索、量化压缩、运维简单 | 大规模分片、GPU 索引、多租户与企业级治理 |
| 开源许可 | Apache-2.0 | Apache-2.0 |

## 2. 架构与部署对比

| 对比项 | Qdrant | Milvus |
|---|---|---|
| 最小运行单元 | 单个 `qdrant` 进程 | Milvus Lite（Python 嵌入，适合本地小规模）或 standalone 容器 |
| 生产集群依赖 | 基本无外部强依赖，节点间通过内置 Raft 维护元数据 | 标准集群依赖 etcd（元数据）、对象存储（MinIO/S3）、消息/日志组件（Kafka/Pulsar 等） |
| 扩缩容 | 按 collection 配置分片数与副本数 | 查询节点、数据节点、索引节点等独立扩缩容，存算分离 |
| 持久化 | WAL + 快照，本地磁盘即可 | 对象存储 + WAL + 快照，计算存储解耦 |
| 配置方式 | `config.yaml` + 环境变量 | 配置文件、环境变量、Helm Chart，参数较多 |
| 观测与管理 | REST/gRPC、Prometheus 指标、Web UI（Docker 镜像） | REST/gRPC、Prometheus、Attu、Milvus Cloud/企业版控制面 |
| 部署成本 | 低，适合开发机、边缘、单机生产 | 集群资源与运维成本高，适合平台团队统一运维 |

## 3. 数据模型与检索能力

| 对比项 | Qdrant | Milvus |
|---|---|---|
| 基本组织 | Collection → Point（id + 多命名向量 + JSON payload） | Collection → Partition/Partition Key → Entity（字段化 schema + 向量列） |
| Schema | 以 payload 为中心，灵活 | 强 schema，支持标量字段、动态字段、向量字段 |
| 多向量 | 支持 named vectors、sparse vectors、multivectors | 支持多向量字段、稀疏向量字段 |
| 主索引 | HNSW（可过滤 HNSW） | FLAT、IVF 系列、HNSW、PQ、DiskANN、GPU 索引等，选择更多 |
| 量化/压缩 | Scalar、Product、Binary 量化，支持向量落盘 | IVF_SQ8、IVF_PQ、Scalar/Binary 量化、DiskANN 磁盘索引等 |
| 元数据过滤 | payload 索引 + 过滤条件下推到 HNSW | 标量索引、分区裁剪、表达式过滤 |
| 混合检索 | Query API 支持 `prefetch` 多路召回 + RRF/DBSF 融合，稠密/稀疏组合 | 多路向量检索 + Reranker（RRF、加权、模型重排），支持 BM25 全文检索 |
| 特殊查询 | 分组、范围、推荐/发现、score 阈值 | 分区/分区键检索、范围检索、分组搜索、全文检索 |
| 事务边界 | 以单点写入/批量 upsert 为主，不是关系型事务库 | 以集合/分区为单位管理，提供可调一致性级别，同样不是关系型事务库 |

## 4. 性能与规模

- **中小规模、低延迟在线检索**：Qdrant 单进程内存与 CPU 开销较低，HNSW + payload 过滤路径短，部署和调优成本低；适合 RAG、语义搜索、推荐召回等在线服务。
- **超大规模、GPU、多租户平台**：Milvus 的存算分离和多种索引/GPU 支持更适合百亿级向量、批量离线构建和计算资源独立扩展；代价是组件多、参数多、运维复杂。
- **过滤选择性高的查询**：Qdrant 的 payload 索引与可过滤 HNSW 对高选择性过滤更友好；Milvus 可通过分区裁剪、标量索引和分区键优化，但需要合理设计 schema/partition。
- **量化与内存成本**：两者都支持量化和磁盘索引；Qdrant 的标量/乘积/二进制量化配置较轻量，Milvus 的 DiskANN 和 IVF 系列在大规模磁盘成本控制上更成熟。
- **性能结论不能脱离数据集与硬件**：召回率、过滤选择性、向量维度、并发和索引参数都会改变结果，应以真实数据和压测为准。

## 5. 生态与易用性

| 对比项 | Qdrant | Milvus |
|---|---|---|
| 官方客户端 | Python、Rust、Go、Java、JS/TS、C# 等 | Python（PyMilvus）、Java、Go、Node.js、Rust 等 |
| RAG 生态 | LangChain、LlamaIndex 等集成完善 | LangChain、LlamaIndex、Dify 等集成完善 |
| 本地开发 | 单二进制/容器快速启动，WSL 可直接部署 | Milvus Lite 适合本地原型；完整功能建议 Docker/集群 |
| 学习曲线 | 数据模型和 API 较简洁 | 概念和组件较多，需要理解分区、一致性、索引类型和部署拓扑 |

## 6. 选型建议

**优先选 Qdrant：**

- 团队规模小、希望快速上线，或只有单机/少量节点；
- 数据量在百万到数千万级，重视 payload 过滤、混合检索和低延迟；
- 需要嵌入到现有 Rust/Python 服务，或边缘/本地部署；
- 不想维护 etcd、对象存储、消息队列等一整套集群依赖。

**优先选 Milvus：**

- 数据量达到亿级/百亿级，需要存算分离和独立扩缩容；
- 需要 GPU 索引、DiskANN、丰富 IVF/PQ 索引组合；
- 企业级多租户、RBAC、统一数据平台，已有 Kubernetes/对象存储/消息队列基础设施；
- 团队有专门平台运维能力，能接受较高的部署复杂度。

**本仓库的落地方式：**

- 本仓库已用 Qdrant 1.21.0 完成 COCO 图片和代码向量的 GitHub Actions 端到端检索验证，并在 WSL 以 systemd 用户服务部署本机实例，适合作为教学与中小规模演示的外部向量库；
- 若后续需要验证大规模分片、GPU 索引或多租户平台能力，可保持检索接口抽象不变，将后端切换为 Milvus 集群做对比压测。