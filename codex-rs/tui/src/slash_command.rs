use strum::IntoEnumIterator;
use strum_macros::AsRefStr;
use strum_macros::EnumIter;
use strum_macros::EnumString;
use strum_macros::IntoStaticStr;

/// Commands that can be invoked by starting a message with a leading slash.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, EnumString, EnumIter, AsRefStr, IntoStaticStr,
)]
#[strum(serialize_all = "kebab-case")]
pub enum SlashCommand {
    // DO NOT ALPHA-SORT! Enum order is presentation order in the popup, so
    // more frequently used commands should be listed first.
    Model,
    Presets,
    Daybreak,
    Ide,
    Permissions,
    Keymap,
    Vim,
    #[strum(serialize = "setup-default-sandbox")]
    ElevateSandbox,
    Experimental,
    #[strum(to_string = "approve")]
    AutoReview,
    Memories,
    Skills,
    Import,
    Hooks,
    Review,
    Rename,
    New,
    Archive,
    Delete,
    Resume,
    Fork,
    Worktree,
    App,
    Init,
    Compact,
    Config,
    Recap,
    Plan,
    Voice,
    Goal,
    Persistent,
    Agents,
    Dot,
    Side,
    Btw,
    Copy,
    Export,
    Raw,
    Tui,
    Diff,
    Mention,
    Status,
    Daemon,
    #[strum(to_string = "rc", serialize = "remote")]
    Rc,
    Warnings,
    Cd,
    #[strum(to_string = "pwd", serialize = "cwd")]
    Pwd,
    Usage,
    DebugConfig,
    Title,
    Statusline,
    Theme,
    #[strum(to_string = "pets", serialize = "pet")]
    Pets,
    Mcp,
    Apps,
    Plugins,
    Logout,
    Quit,
    Exit,
    Feedback,
    Rollout,
    Ps,
    #[strum(to_string = "stop", serialize = "clean")]
    Stop,
    Clear,
    TestApproval,
    #[strum(serialize = "subagents")]
    MultiAgents,
    // Debugging commands.
    #[strum(serialize = "debug-m-drop")]
    MemoryDrop,
    #[strum(serialize = "debug-m-update")]
    MemoryUpdate,
}

enum DuringTask {
    Run,
    Queue,
    Disable,
}

impl SlashCommand {
    /// User-visible description shown in the popup.
    pub fn description(self) -> &'static str {
        match self {
            SlashCommand::Config => "配置 Codex 偏好设置",
            SlashCommand::Feedback => "向维护者发送日志或保存 ZIP",
            SlashCommand::New => "在对话中开始新聊天",
            SlashCommand::Init => "创建包含 Codex 指令的 AGENTS.md 文件",
            SlashCommand::Compact => "总结对话以避免触及上下文上限",
            SlashCommand::Recap => "立即总结当前对话",
            SlashCommand::Review => "审查我当前的改动并找出问题",
            SlashCommand::Rename => "重命名当前会话",
            SlashCommand::Resume => "恢复已保存的聊天",
            SlashCommand::Archive => "归档此会话",
            SlashCommand::Delete => "永久删除此会话",
            SlashCommand::Clear => "清屏并开始新聊天",
            SlashCommand::Fork => "分叉当前聊天",
            SlashCommand::Worktree => "在新的 worktree 中开始或继续对话",
            SlashCommand::App => "在桌面应用中继续此会话",
            SlashCommand::Quit | SlashCommand::Exit => "退出 Codex",
            SlashCommand::Copy => "复制上一条回复或其部分内容",
            SlashCommand::Export => "将对话导出为 Markdown",
            SlashCommand::Raw => "切换原始回滚模式，便于终端选择复制",
            SlashCommand::Tui => "选择下次启动的 TUI 模式",
            SlashCommand::Diff => "显示 git diff（包括未跟踪文件）",
            SlashCommand::Mention => "提及文件",
            SlashCommand::Skills => "使用技能提升 Codex 执行特定任务的能力",
            SlashCommand::Import => "从 Claude Code 导入设置、此项目和最近的聊天",
            SlashCommand::Hooks => "查看和管理生命周期钩子",
            SlashCommand::Daemon => "管理本地后台服务器",
            SlashCommand::Rc => "管理本地后台服务器的远程控制",
            SlashCommand::Warnings => "查看保留的警告和诊断详情",
            SlashCommand::Status => "显示当前会话配置和 token 用量",
            SlashCommand::Cd => "更改当前工作目录",
            SlashCommand::Pwd => "显示当前工作目录",
            SlashCommand::Usage if crate::analytics::member_usage_hidden() => {
                "使用一次用量上限重置"
            }
            SlashCommand::Usage => "查看 ChatGPT 账户分析",
            SlashCommand::DebugConfig => "显示配置层级和要求来源以便调试",
            SlashCommand::Title => "配置终端标题中显示的项",
            SlashCommand::Statusline => "配置状态栏中显示的项",
            SlashCommand::Theme => "选择语法高亮主题",
            SlashCommand::Pets => "选择或隐藏终端宠物",
            SlashCommand::Ps => "列出后台终端",
            SlashCommand::Stop => "停止所有后台终端",
            SlashCommand::MemoryDrop => "请勿使用",
            SlashCommand::MemoryUpdate => "请勿使用",
            SlashCommand::Model => "选择要使用的模型和推理强度",
            SlashCommand::Presets => "运行或保存可复用的提示词和斜杠命令",
            SlashCommand::Daybreak => "开启或关闭 Daybreak",
            SlashCommand::Ide => {
                "包含来自 IDE 的当前选区、已打开文件及其他上下文"
            }
            SlashCommand::Plan => "切换到计划模式",
            SlashCommand::Voice => "开始或停止语音；使用 /voice settings 选择声音",
            SlashCommand::Persistent => "启用持续模式",
            SlashCommand::Goal => "设置或查看长时任务的目标",
            SlashCommand::Dot => "打开你的 Dot 对话",
            SlashCommand::Agents => "打开智能体指挥中心",
            SlashCommand::MultiAgents => "在此会话的子智能体之间切换",
            SlashCommand::Side | SlashCommand::Btw => "开始侧边对话",
            SlashCommand::Permissions => "选择允许 Codex 执行的操作",
            SlashCommand::Keymap => "重新映射 TUI 快捷键",
            SlashCommand::Vim => "切换输入框的 Vim 模式",
            SlashCommand::ElevateSandbox => "设置提权智能体沙箱",
            SlashCommand::Experimental => "切换实验性功能",
            SlashCommand::AutoReview => "批准对最近一次自动审核拒绝的重试",
            SlashCommand::Memories => "配置记忆的使用和生成",
            SlashCommand::Mcp => {
                "list MCP tools; /mcp verbose or /mcp login <name> [--environment <id>]"
            }
            SlashCommand::Apps => "管理应用",
            SlashCommand::Plugins => "浏览插件",
            SlashCommand::Logout => "退出 Codex 登录",
            SlashCommand::Rollout => "打印 rollout 文件路径",
            SlashCommand::TestApproval => "测试审批请求",
        }
    }

    /// Command string without the leading '/'. Provided for compatibility with
    /// existing code that expects a method named `command()`.
    pub fn command(self) -> &'static str {
        self.into()
    }

    /// Whether this command supports inline args (for example `/review ...`).
    pub fn supports_inline_args(self) -> bool {
        matches!(
            self,
            SlashCommand::Review
                | SlashCommand::Model
                | SlashCommand::Permissions
                | SlashCommand::Title
                | SlashCommand::Statusline
                | SlashCommand::Rename
                | SlashCommand::New
                | SlashCommand::Clear
                | SlashCommand::Fork
                | SlashCommand::Plan
                | SlashCommand::Goal
                | SlashCommand::Voice
                | SlashCommand::Ide
                | SlashCommand::Keymap
                | SlashCommand::Mcp
                | SlashCommand::Export
                | SlashCommand::Raw
                | SlashCommand::Cd
                | SlashCommand::Pwd
                | SlashCommand::Usage
                | SlashCommand::Pets
                | SlashCommand::Side
                | SlashCommand::Btw
                | SlashCommand::Resume
                | SlashCommand::Rc
        )
    }

    /// Whether this command remains available inside an active side conversation.
    pub fn available_in_side_conversation(self) -> bool {
        matches!(
            self,
            SlashCommand::Copy
                | SlashCommand::Archive
                | SlashCommand::Dot
                | SlashCommand::Agents
                | SlashCommand::Export
                | SlashCommand::Raw
                | SlashCommand::Diff
                | SlashCommand::Mention
                | SlashCommand::Status
                | SlashCommand::Daemon
                | SlashCommand::Rc
                | SlashCommand::Warnings
                | SlashCommand::Pwd
                | SlashCommand::Usage
                | SlashCommand::Ide
                | SlashCommand::Rename
        )
    }

    /// Switching away from a running turn requires a resumable source thread.
    pub(crate) fn switches_session(self) -> bool {
        matches!(self, Self::New | Self::Resume | Self::Clear | Self::Fork)
    }

    /// These commands start a turn or change how the next turn runs.
    pub(crate) fn queues_during_task(self) -> bool {
        matches!(self.during_task(), DuringTask::Queue)
    }

    /// Whether dispatch needs thread state to validate this command before consuming its draft.
    /// The composer must defer busy-state rejection and draft clearing for these commands.
    pub(crate) fn requires_dispatch_validation(self) -> bool {
        self.switches_session() || self.queues_during_task()
    }

    /// Commands the TUI can handle locally while disconnected from its app server.
    pub(crate) fn available_when_disconnected(self) -> bool {
        matches!(
            self,
            Self::Warnings | Self::Config | Self::Rc | Self::Feedback | Self::Quit | Self::Exit
        )
    }

    /// Commands that do not require a writable current thread. The server must still be connected.
    pub(crate) fn available_when_thread_unavailable(self) -> bool {
        matches!(
            self,
            SlashCommand::New
                | SlashCommand::Clear
                | SlashCommand::Resume
                | SlashCommand::Dot
                | SlashCommand::Agents
                | SlashCommand::MultiAgents
                | SlashCommand::Quit
                | SlashCommand::Exit
                | SlashCommand::Status
                | SlashCommand::Rc
                | SlashCommand::Warnings
                | SlashCommand::DebugConfig
                | SlashCommand::Pwd
                | SlashCommand::Rollout
                | SlashCommand::Copy
                | SlashCommand::Raw
        )
    }

    /// Whether the command can be submitted while a task is in progress.
    pub fn available_during_task(self) -> bool {
        !matches!(self.during_task(), DuringTask::Disable)
    }

    fn during_task(self) -> DuringTask {
        match self {
            SlashCommand::Compact
            | SlashCommand::Review
            | SlashCommand::Plan
            | SlashCommand::Init => DuringTask::Queue,
            SlashCommand::Worktree
            | SlashCommand::ElevateSandbox
            | SlashCommand::Import
            | SlashCommand::Cd
            | SlashCommand::MemoryDrop
            | SlashCommand::MemoryUpdate => DuringTask::Disable,
            SlashCommand::Diff
            | SlashCommand::Archive
            | SlashCommand::Delete
            | SlashCommand::Logout
            | SlashCommand::Recap
            | SlashCommand::Export
            | SlashCommand::Clear
            | SlashCommand::Fork
            | SlashCommand::New
            | SlashCommand::Resume
            | SlashCommand::Model
            | SlashCommand::Presets
            | SlashCommand::Daybreak
            | SlashCommand::Permissions
            | SlashCommand::Keymap
            | SlashCommand::Vim
            | SlashCommand::Experimental
            | SlashCommand::Memories
            | SlashCommand::Copy
            | SlashCommand::Raw
            | SlashCommand::Tui
            | SlashCommand::Rename
            | SlashCommand::Mention
            | SlashCommand::Skills
            | SlashCommand::Hooks
            | SlashCommand::Status
            | SlashCommand::Daemon
            | SlashCommand::Rc
            | SlashCommand::Warnings
            | SlashCommand::Pwd
            | SlashCommand::Usage
            | SlashCommand::DebugConfig
            | SlashCommand::Ps
            | SlashCommand::Stop
            | SlashCommand::App
            | SlashCommand::Goal
            | SlashCommand::Persistent
            | SlashCommand::Voice
            | SlashCommand::Mcp
            | SlashCommand::Apps
            | SlashCommand::Plugins
            | SlashCommand::Title
            | SlashCommand::Statusline
            | SlashCommand::AutoReview
            | SlashCommand::Feedback
            | SlashCommand::Ide
            | SlashCommand::Quit
            | SlashCommand::Exit
            | SlashCommand::Side
            | SlashCommand::Btw
            | SlashCommand::Rollout
            | SlashCommand::TestApproval
            | SlashCommand::Dot
            | SlashCommand::Agents
            | SlashCommand::MultiAgents
            | SlashCommand::Config
            | SlashCommand::Theme
            | SlashCommand::Pets => DuringTask::Run,
        }
    }

    fn is_visible(self) -> bool {
        match self {
            SlashCommand::Copy => !cfg!(target_os = "android"),
            SlashCommand::App => cfg!(any(target_os = "macos", target_os = "windows")),
            SlashCommand::Voice => true,
            SlashCommand::Rollout | SlashCommand::TestApproval => cfg!(debug_assertions),
            _ => true,
        }
    }
}

/// Return all built-in commands in a Vec paired with their command string.
pub fn built_in_slash_commands() -> Vec<(&'static str, SlashCommand)> {
    SlashCommand::iter()
        .filter(|command| command.is_visible())
        .map(|c| (c.command(), c))
        .collect()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use std::str::FromStr;

    use super::SlashCommand;

    #[test]
    fn stop_command_is_canonical_name() {
        assert_eq!(SlashCommand::Stop.command(), "stop");
    }

    #[test]
    fn clean_alias_parses_to_stop_command() {
        assert_eq!(SlashCommand::from_str("clean"), Ok(SlashCommand::Stop));
    }

    #[test]
    fn pet_alias_parses_to_pets_command() {
        assert_eq!(SlashCommand::Pets.command(), "pets");
        assert_eq!(SlashCommand::from_str("pet"), Ok(SlashCommand::Pets));
    }

    #[test]
    fn certain_commands_are_available_during_task() {
        assert!(SlashCommand::Goal.available_during_task());
        assert!(SlashCommand::Ide.available_during_task());
        assert!(SlashCommand::Title.available_during_task());
        assert!(SlashCommand::Statusline.available_during_task());
        assert!(SlashCommand::Raw.available_during_task());
        assert!(SlashCommand::Raw.available_in_side_conversation());
        assert!(SlashCommand::Raw.supports_inline_args());
        assert!(SlashCommand::App.available_during_task());
    }

    #[test]
    fn auto_review_command_is_approve() {
        assert_eq!(SlashCommand::AutoReview.command(), "approve");
        assert_eq!(
            SlashCommand::from_str("approve"),
            Ok(SlashCommand::AutoReview)
        );
    }
}
