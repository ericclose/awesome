# Awesome Project List

精选开源与实用工具清单，基于 [Zensical](https://zensical.org/) 与 Rust 生成器构建。

- **在线浏览（支持平台 / 分类 / 授权筛选、实时搜索与详情展开）**：<https://ericclose.github.io/awesome/>
- **唯一数据源（可直接在 GitHub 网页端编辑提交）**：[`data/projects.toml`](data/projects.toml)

## 如何新增或更新软件

直接在 GitHub 网页端编辑 [`data/projects.toml`](data/projects.toml) 并提交（或发起 Pull Request）即可，无需本地安装任何工具：

- PR 阶段会自动运行 Rust 校验（格式、重复名称/链接、必填字段）与 `zensical build --strict` 预构建检查。
- 合并到 `main` 分支后，GitHub Actions 会自动重新生成页面并部署至 <https://ericclose.github.io/awesome/>。

## 本地开发与预览

```bash
# 校验 data/projects.toml 并生成 docs/index.md
cargo run --release

# 启动 Zensical 本地热重载预览（http://localhost:8000/awesome/）
uvx zensical serve --open
```
