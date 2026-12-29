# Git 分支说明

> 统计时间：2026-12-29；`main` 最新提交为 `78516e9`（2026-11-22，`Add a reproducible sampled SIFT1M benchmark (#66)`）。
> 本仓库 `origin` 指向 `edidada/vector-db-from-scratch`（由 `skyzh/vector-db-from-scratch` fork）。除 `main` 外，其余 6 个分支均为上游作者 Alex Chi Z（`skyzh`）的开发分支，在本地仅以远程跟踪分支 `origin/skyzh/*` 形式存在，没有本地分支。

## 总览

| 分支 | 状态 | 源分支（检出点） | 分支最新提交 | 领先 / 落后 main | 用途 |
| --- | --- | --- | --- | --- | --- |
| `main` | 默认主分支 | —（仓库主线） | `78516e9` 2026-11-22 | — | 整合所有已合并 PR，当前课程与代码的正式版本 |
| `skyzh/course-seo` | 未直接合并（已拆分并入） | `main` @ `882b024`（2025-01-19） | `66ecaf4` 2026-07-26 | 6 / 59 | 课程改版“总集”分支：路线重设计 + DataFusion 向量课程初版 + 站点 SEO |
| `skyzh/course-seo-main` | 已合并（PR #4） | `main` @ `882b024`（2025-01-19） | `f5dd9f3` 2026-07-27 | 1 / 59 | 从 `course-seo` 拆出的单提交干净分支，专门提交课程发现与分享优化 |
| `skyzh/datafusion-vector-extension` | 未直接合并（已拆分并入） | `main` @ `e314e52`（2026-07-28，#5） | `7ffece1` 2026-07-28 | 6 / 56 | DataFusion 向量检索扩展课程的按章节实现：exact / recall / SQL matching / IVFFlat / NSW / HNSW |
| `skyzh/rust-day-2-ivfflat` | 未直接合并（被后续 PR 取代） | `main` @ `979d9d3`（2026-07-29，#6） | `38b3147` 2026-07-29 | 3 / 55 | 早期按“天”组织的 Rust 课程：DataFusion 接入日 + IVFFlat 日 + starter/reference 拆分 |
| `skyzh/reframe-invariants` | 部分已合并、其余未合并 | `main` @ `a9e0837`（2026-08-01，#7） | `40c0da3` 2026-08-08 | 7 / 50 | 先做 HNSW / benchmark / IVF-PQ 章节与 Rust CI，后复用为“不变量改写为读者可理解的保证” |
| `skyzh/learner-prose-fixes` | 未直接合并（被 #30 等吸收） | `main` @ `f887064`（2026-08-07，#26） | `7cbc1f0` 2026-08-08 | 2 / 37 | 按 `skyzh` 的 learner-prose 反馈修改章节措辞、标题与不变量表述 |

> “领先 / 落后 main”指 `git rev-list --left-right --count main...origin/<branch>` 的分支独有提交数 / main 独有提交数。分支内容后续多以 squash 或重写后的新提交进入 main，因此“已合并”指补丁内容已进入 main，并不代表原提交是 main 的祖先。

## 分支详情

### `main`

- **定位**：仓库默认分支，也是唯一本地分支（跟踪 `origin/main`）。
- **现状**：截至 2026-12-29 位于 `78516e9`，已完成从 C++ 教程到 “Vector Database from Scratch” Rust 课程的改版，包含 `course/` 教程、`vector-db/`、`vector-db-starter/`、`vector-db-benchmark-support/` 等。
- **说明**：主线历史为线性 squash/rebase 风格，PR 以 `(#编号)` 形式出现在提交标题中。日常开发应基于 `main` 新开 `edidada/<分支>` 分支，不要直接改动 `main`。

### `skyzh/course-seo`

- **源分支**：`main` @ `882b024`（`updates on Rust version`，2025-01-19，旧教程时代的 main 顶端）。
- **最新提交**：`66ecaf4` `build: support mdbook 0.5`（2026-07-26）。
- **提交列表（6 个）**：
  1. `aa2bc19` `docs: redesign the Rust course roadmap`
  2. `9ec4b6c` `feat: add DataFusion vector search course`（实现 exact / IVFFlat / NSW / HNSW 的独立 Rust API，并通过 DataFusion sort pushdown 暴露 top-k SQL 查询）
  3. `1125182` `docs: present the selected course architecture`
  4. `d7f9ee0` `docs: optimize course discovery and sharing`
  5. `5318ff1` `ci: check sitemap freshness`
  6. `66ecaf4` `build: support mdbook 0.5`
- **为什么新增**：作为课程整体改版的原型/总集分支，一次性完成路线设计、课程内容、Rust 实现和文档站点优化（共改动 97 个文件，+5640 / −153，并将 `tutorial/` 重组为 `course/`）。
- **最终去向**：没有整支合并。站点优化部分被拆到 `skyzh/course-seo-main` 以 PR #4 合并；其余课程与代码内容经拆分、重写后由 PR #1（`Propose the short Rust and DataFusion course path`）、#8 等进入 main。该分支仅作历史参考，不应在其上继续开发。

### `skyzh/course-seo-main`

- **源分支**：`main` @ `882b024`（与 `skyzh/course-seo` 同一起点）。
- **最新提交**：`f5dd9f3` `docs: optimize course discovery and sharing`（2026-07-27）。
- **提交列表（1 个）**：仅 `f5dd9f3`，对应 `skyzh/course-seo` 中的同名提交 `d7f9ee0`；它不是直接 cherry-pick，而是基于 `882b024` 重新整理成可独立应用的单提交（补丁与 main 的 `cf8e002` 匹配）。
- **为什么新增**：`skyzh/course-seo` 包含 6 个混杂提交、体量过大不便评审，因此单独切出只含 SEO/课程发现优化的单提交分支向 main 提 PR。
- **最终去向**：**已合并**。`main` 上的 `cf8e002` `docs: optimize course discovery and sharing (#4)` 与 `f5dd9f3` 的 patch-id 一致（`git cherry` 标记为 `-`），主要改动包括：`tutorial/` 改名 `course/`、新增 `course/sitemap.sh` 与 `robots.txt`、更新 `README.md` 和 `.github/workflows/docs.yaml`、增加课程介绍与站点元数据。

### `skyzh/datafusion-vector-extension`

- **源分支**：`main` @ `e314e52`（`Restore the Rust preface and deprecate the C++ course (#5)`，2026-07-28）。
- **最新提交**：`7ffece1` `feat: add HNSW chapter`（2026-07-28）。
- **提交列表（6 个，按章节递进）**：
  1. `226a1ce` `feat: add exact search chapter`
  2. `ffcf6bc` `feat: add recall evaluation chapter`
  3. `ecbcb24` `feat: add SQL index matching chapter`
  4. `7c03a01` `feat: add IVFFlat chapter`
  5. `c055571` `feat: add NSW chapter`
  6. `7ffece1` `feat: add HNSW chapter`
- **为什么新增**：在 `#5` 恢复 Rust 前言并弃用 C++ 课程后，用于开发 “DataFusion 向量检索扩展” 这一版课程的 6 个章节实现（改动 41 个文件，+5834 / −50，涉及 `rust/vector-core`、`rust/vector-datafusion` 与 `course/src`）。
- **最终去向**：未整支合并。其内容被拆成更小的评审单元：DataFusion 接入与 IVFFlat 对应 PR #8（`6033230`，Chapters 1–2），NSW 对应 PR #12（`79b672c`，Chapter 3），HNSW 对应 PR #13（`2f920c1`，Chapter 4），并在后续提交中重写章节结构。

### `skyzh/rust-day-2-ivfflat`

- **源分支**：`main` @ `979d9d3`（`Validate the deprecated C++ course and SIFT1M capstone (#6)`，2026-07-29）。
- **最新提交**：`38b3147` `refactor: separate starter and reference Rust crates`（2026-07-29）。
- **提交列表（3 个）**：
  1. `9dc111f` `feat: add Rust DataFusion integration day`
  2. `89a9c11` `feat: add Rust IVFFlat day`
  3. `38b3147` `refactor: separate starter and reference Rust crates`
- **为什么新增**：按“Day 1 / Day 2”课程节奏开发 Rust 版 DataFusion 集成与 IVFFlat 课程，并在第三天重构出 starter / reference 两套 crate 目录（改动 52 个文件，+6749 / −129）。
- **最终去向**：未整支合并。“按天”的组织方式后来改为“按 Chapter”，DataFusion 集成与 IVFFlat 以 PR #8（`rust: publish DataFusion integration and IVFFlat as Chapters 1–2`）发布；本分支作为更早的迭代版本保留。

### `skyzh/reframe-invariants`

- **源分支**：`main` @ `a9e0837`（`Test vector ordering session plans (#7)`，2026-08-01）。
- **最新提交**：`40c0da3` `Fix workspace section and schema heading per skyzh feedback`（2026-08-08）。
- **提交列表（7 个）**：
  1. `9d5df8e` `ci: enforce Rust formatting and clippy` — 已进入 main（`fc6914d`，PR #18）
  2. `0aef047` `feat: add Rust HNSW chapter` — 已进入 main（`2f920c1`，PR #13）
  3. `bfaf038` `feat: add Rust benchmark chapter` — 已进入 main（`8aba5aa`）
  4. `014844e` `feat: add optional Rust IVF-PQ chapter` — 已进入 main（`2f19cc7`）
  5. `a8627ed` `Reframe invariants as reader-facing guarantees: what must hold and what breaks`
  6. `06a6a5e` `Add schema boundary statement: fixed 3-column, single embedding index`
  7. `40c0da3` `Fix workspace section and schema heading per skyzh feedback`
- **为什么新增**：最初用于堆叠 HNSW / benchmark / IVF-PQ 章节并加 Rust 格式化与 clippy CI；2026-08-08 被复用为不变量（invariant）改写分支，把 I1–I6 这类规格式条款改成“必须保证什么、违反会坏什么、为什么重要”的读者视角表述，并补充 schema 边界说明。
- **最终去向**：**部分合并**。前 4 个提交的补丁均已在 main（`git cherry` 标记为 `-`）；后 3 个改写提交未以原样进入 main，相关改进由 #30（`cee49d5` `Establish data model and apply learner-prose fixes`）及后续章节重写合并。分支本身不建议继续使用。

### `skyzh/learner-prose-fixes`

- **源分支**：`main` @ `f887064`（`Clarify the IVF-PQ result contract (#26)`，2026-08-07）。
- **最新提交**：`7cbc1f0` `Complete invariant reframes for all remaining chapters`（2026-08-08）。
- **提交列表（2 个）**：
  1. `59067c6` `Apply skyzh's learner-prose feedback`（标题与措辞调整：`Choose Your Workspace` → `Where to Write Your Code`、`Define the Schema` → `Build This Course's Arrow Table`、`Restrict Search with IVFFlat` → `Narrow the Search with IVFFlat`，并把不变量改写为面向读者的保证）
  2. `7cbc1f0` `Complete invariant reframes for all remaining chapters`（补全 rust-03/04/05/07 及所有剩余章节的 I1–I7/8 改写，说明违反保证的后果）
- **为什么新增**：在 #26 之后基于较新的 main 拉出，只改 `course/src` 下 7 个 Markdown 文件（+125 / −59），按 `skyzh` 的 learner-prose 反馈做纯文档打磨，是 `reframe-invariants` 后 3 个提交的精简/续作版本。
- **最终去向**：未整支合并；其文档改动被 #30（`cee49d5`，2026-08-09）以及后续 #58–#64 的章节重写吸收（例如 #64 `Rewrite the IVF-PQ chapter for first-time learners`、#63 `Rewrite the HNSW chapter for first-time learners`）。

## 分支关系图（按分叉点简化）

```text
882b024 (main, 2025-01-19, updates on Rust version)
├── skyzh/course-seo              (6 commits, 未合并/已拆分)
├── skyzh/course-seo-main         (仅 1 个提交 f5dd9f3 → main cf8e002, PR #4 已合并)
└── cf8e002 (#4) → 5281c9e (#1) → e314e52 (#5)
    └── skyzh/datafusion-vector-extension   (6 commits, 未合并/已拆分 → PR #8/#12/#13)
        └── 979d9d3 (#6)
            └── skyzh/rust-day-2-ivfflat    (3 commits, 未合并 → 被 PR #8 取代)
                └── a9e0837 (#7)
                    └── skyzh/reframe-invariants   (7 commits: 4 已合并, 3 未合并)
                        └── … → f887064 (#26)
                            └── skyzh/learner-prose-fixes   (2 commits, 未合并 → 被 #30 等吸收)
                                └── … → 78516e9 (main, 2026-11-22, #66)
```

> 分支关系基于本地 `git merge-base main origin/<branch>`、`git log --graph --all` 与 `git cherry -v main origin/<branch>` 判定。所有 `skyzh/*` 分支的分叉点都落在 `main` 的历史提交上，因此“源分支”均记为 `main` 的对应提交。

## 使用备注

- 查看某分支相对 main 的独有提交：`git log --oneline main..origin/skyzh/<name>`
- 查看某分支相对其分叉点的改动：`git diff $(git merge-base main origin/skyzh/<name>) origin/skyzh/<name> --stat`
- `skyzh/*` 属于上游历史开发分支，当前均落后 main 几十个提交，**不要直接在其上开发**；新工作请从 `main` 检出新分支（如 `edidada/<name>`）。
- 如需在本地查看某个远程分支：`git switch --track origin/skyzh/<name>`（会创建同名本地分支，仅建议只读查看）。
