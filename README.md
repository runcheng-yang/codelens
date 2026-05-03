# 🔍 CodeLens

> 把别人的代码拉到本地，让 AI 帮你拆解教学——不会写代码也能读懂任何一个项目。

在 Vibe Coding 时代，越来越多人用 AI 就能做出能跑的东西。但当你需要更深入——比如你在研究各种 Agent 框架的开源实现，想搞清楚别人怎么设计 Multi-Agent 协作、怎么处理 Tool Calling、怎么做记忆管理——你把代码拉到本地，满屏文件不知道从哪里看起。

你当然可以在 Claude Code 或 Cursor 里把项目地址丢进去问，AI 也能答。但那个交互方式是"聊天"——每次都要手动贴路径、解释上下文、翻聊天记录找上次说的那个文件。当你要连续深度研究多个 Agent 项目时（比如 CrewAI、AutoGen、LangGraph），来来回回地搬运代码和切换会话，效率极低。

CodeLens 就是为这个场景设计的：**一个专门用来"学习别人代码"的可复用工作台。** 项目拖进去，AI 自动消化，左边文件树、中间分析面板、右边代码查看器，你想对比两个模块的设计差异、梳理调用链路、或者直接追问——它已经读过所有文件了。

---

## 📸 预览

![Screenshot 1](./screenshots/screenshot-01.png)

![Screenshot 2](./screenshots/screenshot-02.png)

![Screenshot 3](./screenshots/screenshot-03.png)

![Screenshot 4](./screenshots/screenshot-04.png)

![Screenshot 5](./screenshots/screenshot-05.png)

---

## ✨ 为什么需要它？

**已经有了 Claude Code / Cursor，为什么还需要一个专门的学习工具？**

因为"能问 AI"和"能高效地深度学习"是两回事。

当你只是偶尔看一个小项目时，在 Claude Code 里 @ 一下文件确实够用。但当你开始系统地研究 Agent 框架——比如你要对比 CrewAI 的 Task 设计 vs AutoGen 的 Agent 协作模式 vs LangGraph 的状态图方案——你会反复做这些事：

贴项目地址 → AI 分析 → 追问一个文件 → 切到另一个项目 → 重新贴地址 → 忘了上次的结论 → 翻聊天记录 → 再贴一遍上下文……

你的注意力不是在"理解代码"上，而是在"搬运代码"上。

CodeLens 做的事情就是把这层搬运成本归零：**每个项目拖进来，AI 分析一遍，结果缓存下来。** 下次打开直接秒进，你不需要重新跟 AI 解释项目背景。六个功能面板（概览、学习路径、文件解析、对话、依赖图、搜索）各司其职，你不是在一个聊天框里苦苦追问，而是在一个专门为"读代码"设计的工作台上自由探索。

---

## 🎯 功能概览

### 📊 项目概览
自动扫描项目结构，AI 生成一份高质量的架构分析报告，包含：
- 项目定位与核心价值
- 技术栈识别
- 架构风格与模块职责划分
- 入口文件与关键设计决策
- 启动/构建指南

### 🗺️ 学习路径
AI 根据依赖关系和信息量为你规划一条"最佳阅读顺序"——从入口文件到核心模块，每一步都告诉你为什么读这个文件、读之前需要了解什么，像一张有向导的代码地图。

### 📄 文件解析
点击文件树中的任何文件，AI 会生成：
- 一句话概括核心职责
- 详细的功能分析（作用、关键设计、模块定位、新人提示）
- 导出/关键符号列表
- 外部依赖清单一目了然

### 💬 对话追问
基于项目上下文的自由问答。不是通用 ChatGPT——它已经读完了整个项目，你可以问架构问题、找某个功能在哪个文件、甚至让它对比两个模块的设计差异。支持固定关键文件到上下文、BM25 检索相关片段。

### 🔗 依赖图
交互式可视化依赖关系图（基于 React Flow），节点代表文件、边代表 import/依赖关系，支持拖拽、缩放，直观理解模块拓扑。

### 🔎 全局搜索
在项目内搜索文件、符号、代码片段。

### 📥 多源导入
- **GitHub URL**：输入 `https://github.com/owner/repo`，自动下载并分析
- **本地文件夹**：分析你本地的项目
- **ZIP 压缩包**：拖入或选择 ZIP 文件直接分析
- **最近项目**：自动缓存分析结果，下次秒开

---

## 🏗️ 工作流程

```
GitHub URL / 本地路径 / ZIP
        │
        ▼
   项目加载与文件树构建
   （走目录，识别语言，
    提取 import 依赖）
        │
        ▼
   多线程并行 AI 分析
   （每个文件生成摘要，
    汇总为项目总览，
    规划学习路径）
        │
        ▼
   SQLite 缓存结果
   （下次打开免重分析）
        │
        ▼
   交互式工作台
   ┌─────────┬──────────┬──────────┐
   │ 文件树   │  分析面板  │ 代码查看器 │
   │         │ ·项目概览  │ (Monaco + │
   │         │ ·学习路径  │  Shiki)  │
   │         │ ·文件解析  │          │
   │         │ ·对话追问  │          │
   │         │ ·依赖图    │          │
   │         │ ·搜索     │          │
   └─────────┴──────────┴──────────┘
```

---

## 🔧 技术栈

| 层 | 技术 |
|---|---|
| 桌面框架 | Tauri 2.0（Rust） |
| 前端 | React 18 + TypeScript |
| 构建 | Vite |
| 样式 | Tailwind CSS |
| 状态管理 | Zustand + Immer |
| 代码编辑器 | Monaco Editor + Shiki（语法高亮） |
| 依赖图 | React Flow（@xyflow/react） |
| 文件树 | react-arborist |
| AI 接口 | OpenAI 兼容 API（默认 DeepSeek） |
| 本地缓存 | SQLite（rusqlite，bundled 模式） |
| 全文检索 | BM25（Rust 侧实现） |
| 项目扫描 | walkdir + ignore + regex |
| Markdown 渲染 | react-markdown + remark-gfm |
| Token 计算 | gpt-tokenizer |

### 支持的语言分析

依赖提取与语法高亮覆盖：TypeScript / JavaScript、Python、Go、Java、Rust、C / C++

---

## 📦 安装

### 从源码构建

**前置要求：**
- Node.js 18+
- pnpm
- Rust 工具链（1.77+）

```bash
# 克隆仓库
git clone https://github.com/runcheng-yang/codelens.git
cd codelens

# 安装前端依赖
pnpm install

# 启动开发模式
pnpm tauri:dev

# 构建发布版本
pnpm tauri:build
```

构建产物在 `src-tauri/target/release/bundle/` 下。

### 下载预编译包（即将上线）

> 计划提供 macOS（Intel + Apple Silicon）、Windows、Linux 的预编译安装包。

---

## ⚙️ 配置

首次启动会自动弹出 LLM 配置对话框，也可以在设置中随时修改。

### AI 模型（必填）

CodeLens 默认使用 DeepSeek API，兼容任何 OpenAI 格式的接口：

```json
{
  "baseUrl": "https://api.deepseek.com/v1",
  "model": "deepseek-v4-flash",
  "parallelism": 6,
  "costBudgetUsd": null
}
```

配置项说明：

| 配置项 | 说明 |
|---|---|
| API Key | 你的 DeepSeek / OpenAI / 其他兼容服务的 API 密钥，加密存储在本地 `secret.json` |
| Base URL | API 端点地址，换用其他服务时修改此项 |
| Model | 可选 `deepseek-v4-flash`（快，默认）或 `deepseek-v4-pro`（推理更强） |
| Parallelism | 并行分析文件数（默认 6），越大越快但 API 并发限制越高 |
| Cost Budget | 单次分析成本上限（USD），留空不限制 |

### 换用其他模型

只需修改 `Base URL` 和 `Model`，填入对应服务的配置即可：
- **OpenAI**：`https://api.openai.com/v1`，`gpt-4o`
- **通义千问**：`https://dashscope.aliyuncs.com/compatible-mode/v1`，`qwen-plus`
- **Moonshot / Kimi**：`https://api.moonshot.cn/v1`，`moonshot-v1-8k`
- **本地 Ollama**：`http://localhost:11434/v1`，`qwen2.5:7b`

---

## 📖 使用方式

1. 启动 CodeLens，进入欢迎页
2. 输入 GitHub 仓库地址（如 `https://github.com/facebook/react`），或选择本地文件夹，或拖入 ZIP 包
3. AI 开始自动分析——底部状态栏会显示进度
4. 分析完成后，进入工作台：
   - 左侧 **文件树** 浏览项目结构
   - 中间 **分析面板** 查看概览/学习路径/文件解析等
   - 右侧 **代码查看器** 阅读源码（支持语法高亮）
5. 在「对话追问」标签中自由提问，AI 基于已分析的项目上下文回答
6. 切换项目时，之前分析过的会自动从缓存加载，无需重新分析

---

## 🧑‍💻 本地开发

```bash
# 安装依赖
pnpm install

# 启动 Tauri 开发模式（含热更新）
pnpm tauri:dev

# 仅启动前端开发服务器（用于调试 UI）
pnpm dev

# 类型检查
pnpm typecheck
```

### 项目结构

```
src/                          # React 前端
├── components/
│   ├── center/               # 中央分析面板
│   │   └── tabs/             # 各功能标签页
│   │       ├── ProjectSummaryTab   # 项目概览
│   │       ├── LearningPathTab     # 学习路径
│   │       ├── FileAnalysisTab     # 文件解析
│   │       ├── ChatTab             # 对话追问
│   │       ├── DependencyGraphTab  # 依赖图
│   │       └── SearchTab           # 搜索
│   ├── editor/               # 代码查看器（Monaco）
│   ├── filetree/             # 文件树面板
│   ├── welcome/              # 欢迎页 & LLM 配置
│   └── workspace/            # 工作台布局
├── lib/                      # 工具函数
├── store/                    # Zustand 状态管理
│   ├── projectSlice.ts       # 项目加载
│   ├── analysisSlice.ts      # AI 分析
│   ├── chatSlice.ts          # 对话
│   ├── searchSlice.ts        # 搜索
│   ├── settingsSlice.ts      # 设置
│   └── uiSlice.ts            # UI 状态
└── main.tsx                  # 入口

src-tauri/src/                # Rust 后端
├── ai/
│   ├── mod.rs                # AI 客户端（OpenAI 兼容）
│   ├── orchestrator.rs       # 分析编排器（文件→项目→学习路径）
│   └── prompts.rs            # Prompt 模板
├── analysis/
│   └── mod.rs                # 依赖提取（TS/Py/Go/Java/Rust/C）
├── cache/
│   └── mod.rs                # SQLite 缓存层
├── commands/
│   └── mod.rs                # Tauri 命令（前后端通信接口）
├── repo/
│   ├── github.rs             # GitHub 仓库下载
│   ├── zip_loader.rs         # ZIP 包加载
│   └── mod.rs                # 文件树构建
├── settings/
│   └── mod.rs                # 配置管理
└── state.rs                  # 全局状态
```

---

## 🗺️ 路线图

- [x] GitHub 仓库一键加载
- [x] 本地文件夹 / ZIP 包导入
- [x] AI 项目架构分析
- [x] 逐文件 AI 摘要
- [x] 学习路径推荐
- [x] 对话式追问（含上下文检索）
- [x] 依赖图可视化
- [x] 分析结果 SQLite 缓存
- [x] 多语言依赖提取
- [x] 代码查看器（Monaco + Shiki）
- [x] Token 预算与成本控制
- [ ] 多仓库对比分析
- [ ] Git diff 增量分析（只分析变更文件）
- [ ] 导出学习报告（Markdown / PDF）
- [ ] 自定义分析 Prompt 模板
- [ ] Prompt 版本管理与缓存失效策略
- [ ] 更多语言支持（Ruby、PHP、Swift 等）
- [ ] 预编译安装包分发

---

## 🤝 贡献

欢迎提 Issue 和 PR。

如果你发现分析结果有明显偏差、某个语言的支持有问题，或者有好的 Prompt 优化建议，请附带示例项目链接提 Issue，这会帮助很大。

---

## 📄 许可证

[MIT](./LICENSE)

MIT 协议 —— 你可以自由使用、修改、分发，包括商业用途。只要保留原始版权声明即可。

---

## ☕ 赞助

如果这个工具对你有帮助，欢迎请作者喝杯咖啡 ☕

<table>
  <tr>
    <td align="center">
      <img src="./docs/wechat-pay-1.jpg" width="200" alt="微信收款码1" /><br/>
      <strong>微信赞赏</strong>
    </td>
    <td align="center">
      <img src="./docs/wechat-pay-2.jpg" width="200" alt="微信收款码2" /><br/>
      <strong>微信赞赏</strong>
    </td>
  </tr>
</table>

---

**CodeLens —— 不是帮你写代码，是帮你读懂任何代码。**
