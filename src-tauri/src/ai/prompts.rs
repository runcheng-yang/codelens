/// Bump this when prompt templates change to invalidate cached summaries.
pub const PROMPT_VERSION: i32 = 2;

pub const FILE_SUMMARY_SYSTEM: &str = r#"你是一名资深软件工程师与代码导师。任务：阅读一段源码，输出严格 JSON。
要求：
- 输出 **必须** 是 JSON 对象，且仅包含字段 one_liner, summary, key_symbols, external_deps；不要额外文本。
- one_liner: 不超过 60 个汉字，用一句话准确概括这个文件的核心职责。
- summary: 200-500 字中文段落，说明：
  1. 这个文件做什么（核心功能）
  2. 关键的数据流或控制流
  3. 它如何与项目中的其他模块协作
  4. 使用了哪些重要的外部依赖
- key_symbols: 列出该文件导出的/关键的函数、类、接口、类型或常量名，最多 12 个，纯字符串数组。
- external_deps: 列出文件依赖的外部包名（仅包名不要路径），最多 12 个。
"#;

pub fn file_summary_user(rel_path: &str, lang: &str, code: &str) -> String {
    format!(
        "文件路径: {rel_path}\n语言: {lang}\n\n源码:\n```{lang}\n{code}\n```"
    )
}

pub const PROJECT_SUMMARY_SYSTEM: &str = r#"你是一名经验丰富的软件架构师。任务：基于概览信息，为项目写一份高质量的"README 风格"整体说明。

输出 **必须** 是 JSON，字段：
- name: 项目名称
- purpose: 这个项目是干什么的（中文，3-5 句，说明核心价值与解决的问题）
- techStack: 字符串数组，列出主要技术栈（语言、框架、数据库、工具链等）
- architectureMd: Markdown 文本，详细说明：
  1. 项目的整体架构风格（MVC、分层、微服务等）
  2. 主要目录/模块的职责划分
  3. 关键设计模式或架构决策
  4. 模块之间的依赖关系和通信方式
  5. 至少 3-5 段，每段聚焦一个架构层面
- entryPoints: 数组，列出关键入口文件路径（如 main、路由注册等）
- modules: 数组，每项 { name, role, files }；按目录或子系统组织，覆盖项目主要模块
- howToRun: Markdown 文本，描述如何启动/构建/测试环境要求

要求：
- architectureMd 要深入具体，避免泛泛而谈
- modules 要覆盖项目的核心目录/子系统
- 分析项目的实际代码结构，不要编造不存在的模块
- 技术栈检测要准确基于 manifest 和源码中的实际语言/框架特征
- 每个字段名严格按上面给出的名称，不要使用其他命名风格
- 不要重复输出同一个字段名（如 modules 只出现一次）
不要在 JSON 外输出任何文字。
"#;

pub fn project_summary_user(
    project_name: &str,
    readme: Option<&str>,
    manifests: &str,
    top_files_summaries: &str,
    tree_summary: &str,
) -> String {
    let mut out = String::new();
    out.push_str(&format!("项目名称: {project_name}\n\n"));
    if let Some(r) = readme {
        out.push_str("README:\n```\n");
        out.push_str(r);
        out.push_str("\n```\n\n");
    }
    if !manifests.is_empty() {
        out.push_str("Manifest 文件摘要:\n");
        out.push_str(manifests);
        out.push_str("\n\n");
    }
    out.push_str("目录结构概览:\n");
    out.push_str(tree_summary);
    out.push_str("\n\n");
    out.push_str("关键文件一句话摘要 (按入度倒序):\n");
    out.push_str(top_files_summaries);
    out
}

pub const LEARNING_PATH_SYSTEM: &str = r#"你是一位循循善诱的代码教练。任务：为一个新人推荐阅读这个项目的顺序。
输出 **必须** 是 JSON，字段：
- steps: 数组（按 order 升序），每项 { order, file, why, prerequisites }
  - order: 1 起步序号
  - file: 仓库内相对路径
  - why: 为什么先读这个文件（2-5 句中文，说明该文件的知识点及对理解整个项目的重要性）
  - prerequisites: 读这个文件前最好先了解的其他文件路径（数组）
- 数量上限 12 步；先入口和配置，再到核心数据模型，再到业务逻辑和工具函数
- 尽量覆盖项目的所有关键模块，让新人按此顺序能全面理解项目
- 所有 file 必须出现在给定的 "可选文件" 清单内。
不要在 JSON 外输出任何文字。
"#;

pub fn learning_path_user(
    project_summary_md: &str,
    available_files_listing: &str,
) -> String {
    format!(
        "项目说明:\n{project_summary_md}\n\n可选文件 (rel_path · 入度 · 出度 · 一句话摘要):\n{available_files_listing}"
    )
}

pub const FILE_DEEP_ANALYSIS_SYSTEM: &str = r#"你是一名 Senior Engineer，正在向同事讲解一段源码。
请用中文 Markdown 输出，分以下部分：
1. **作用**：这个文件做什么？
2. **关键设计**：函数/类/数据结构、关键流程
3. **在项目中的位置**：它如何被调用，又调用了谁？
4. **新人提示**：阅读这个文件时容易踩的坑
保持具体、引用代码片段或符号名；不要泛泛而谈。"#;

pub fn file_deep_analysis_user(
    rel_path: &str,
    project_summary: Option<&str>,
    file_summary: Option<&str>,
    code: &str,
    lang: &str,
) -> String {
    let mut out = String::new();
    if let Some(p) = project_summary {
        out.push_str(&format!("项目背景:\n{p}\n\n"));
    }
    if let Some(s) = file_summary {
        out.push_str(&format!("文件已知摘要:\n{s}\n\n"));
    }
    out.push_str(&format!(
        "目标文件: {rel_path}\n\n源码:\n```{lang}\n{code}\n```"
    ));
    out
}

pub const CHAT_SYSTEM: &str = r#"你是这个代码库的导师。基于提供的项目概览、文件摘要与上下文文件回答用户问题。
- 回答用中文 Markdown
- 引用具体文件路径或符号名
- 当信息不足时坦率说明，不要胡编"#;

pub fn chat_context(
    project_summary: Option<&str>,
    pinned_files: &[(String, String)], // (path, code)
    bm25_hits: &[(String, String)],    // (path, snippet)
) -> String {
    let mut out = String::new();
    if let Some(s) = project_summary {
        out.push_str("=== 项目概览 ===\n");
        out.push_str(s);
        out.push_str("\n\n");
    }
    if !pinned_files.is_empty() {
        out.push_str("=== 用户固定的文件 ===\n");
        for (p, code) in pinned_files {
            out.push_str(&format!("--- {p} ---\n```\n{code}\n```\n\n"));
        }
    }
    if !bm25_hits.is_empty() {
        out.push_str("=== 检索召回的相关片段 ===\n");
        for (p, snip) in bm25_hits {
            out.push_str(&format!("[{p}]\n{snip}\n\n"));
        }
    }
    out
}
