//! Catalog and accessors for keymap actions shown by `/keymap`.
//!
//! The catalog declaration generates both the UI-facing descriptors and the
//! matching root-config accessors. Each entry ties together the config path,
//! user-facing context label, stable action name, short description, and
//! optional feature gate used by the picker and action menu.
//!
//! Runtime lookups reuse the inventory owned by [`crate::keymap`]. A catalog
//! action must remain both writable in `TuiKeymap` and readable from the shared
//! runtime inventory.

use std::collections::BTreeSet;

use codex_config::types::KeybindingsSpec;
use codex_config::types::TuiKeymap;
use crossterm::event::KeyEvent;

use crate::keymap::RuntimeKeymap;
use crate::keymap::bindings_for_action;

#[derive(Clone, Copy, Debug)]
pub(super) struct KeymapActionDescriptor {
    /// Config context segment, such as `composer` in `tui.keymap.composer.submit`.
    pub(super) context: &'static str,
    /// Human-readable group label shown in the picker.
    pub(super) context_label: &'static str,
    /// Config action segment, such as `submit` in `tui.keymap.composer.submit`.
    pub(super) action: &'static str,
    /// Short user-facing explanation of what the action does.
    pub(super) description: &'static str,
    /// Feature required before the action appears in `/keymap`.
    required_feature: Option<KeymapActionFeature>,
}

#[derive(Clone, Copy, Debug)]
enum KeymapActionFeature {
    FastMode,
    MultiBackend,
    Workspace,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct KeymapActionFilter {
    pub(crate) fast_mode_enabled: bool,
    pub(crate) multi_backend_enabled: bool,
    pub(crate) workspace_enabled: bool,
}

impl KeymapActionDescriptor {
    pub(super) fn is_visible(self, filter: KeymapActionFilter) -> bool {
        match self.required_feature {
            None => true,
            Some(KeymapActionFeature::FastMode) => filter.fast_mode_enabled,
            Some(KeymapActionFeature::MultiBackend) => filter.multi_backend_enabled,
            Some(KeymapActionFeature::Workspace) => filter.workspace_enabled,
        }
    }
}

macro_rules! required_feature {
    () => {
        None
    };
    ($feature:ident) => {
        Some(KeymapActionFeature::$feature)
    };
}

macro_rules! define_keymap_actions {
    (
        $(
            $context:ident $context_label:literal {
                $(
                    $action:ident $( [$required_feature:ident] )? => $description:literal,
                )*
            }
        )*
    ) => {
        pub(super) const KEYMAP_ACTIONS: &[KeymapActionDescriptor] = &[
            $(
                $(
                    KeymapActionDescriptor {
                        context: stringify!($context),
                        context_label: $context_label,
                        action: stringify!($action),
                        description: $description,
                        required_feature: required_feature!($($required_feature)?),
                    },
                )*
            )*
        ];

        /// Return the mutable root-config binding slot for one catalog action.
        ///
        /// The returned `Option<KeybindingsSpec>` distinguishes three states that the
        /// editor must preserve: absent means use fallback/default resolution, `Some`
        /// with one or more keys is a custom binding, and `Some(Many([]))` is an
        /// explicit unbind.
        pub(super) fn binding_slot<'a>(
            keymap: &'a mut TuiKeymap,
            context: &str,
            action: &str,
        ) -> Option<&'a mut Option<KeybindingsSpec>> {
            match (context, action) {
                $(
                    $(
                        (stringify!($context), stringify!($action)) => {
                            Some(&mut keymap.$context.$action)
                        }
                    )*
                )*
                _ => None,
            }
        }
    };
}

define_keymap_actions! {
    global "全局" {
        change_host [MultiBackend] => "更改新对话的运行位置。",
        focus_main_composer [Workspace] => "聚焦主对话输入框。在指挥中心内，匹配的“智能体”绑定优先。",
        focus_sidebar_tabs [Workspace] => "打开侧边栏标签选择器。",
        focus_sidebar_content [Workspace] => "聚焦侧边对话，已聚焦时则隐藏。",
        hide_pane [Workspace] => "隐藏当前聚焦的侧边栏窗格。",
        hide_all_sidebars [Workspace] => "用组合键仅显示主对话。在指挥中心内，匹配的“智能体”绑定优先。",
        close_sidebar_tab [Workspace] => "关闭当前侧边栏标签。",
        sidebar_up [Workspace] => "切换到上一个侧边栏标签。",
        sidebar_down [Workspace] => "切换到下一个侧边栏标签。",
        focus_pane_left [Workspace] => "聚焦父对话。",
        focus_pane_right [Workspace] => "聚焦已打开的侧边对话。",
        minimize_pane_width [Workspace] => "将聚焦窗格宽度最小化。",
        maximize_pane_width [Workspace] => "将聚焦窗格宽度最大化。",
        equalize_pane_widths [Workspace] => "使可见窗格等宽。",
        resize_panes [Workspace] => "进入可见分隔条的键盘调整模式。",
        move_divider_left [Workspace] => "侧边窗格聚焦时向左移动分隔条。",
        move_divider_right [Workspace] => "侧边窗格聚焦时向右移动分隔条。",
        toggle_pane_zoom [Workspace] => "缩放或恢复聚焦窗格。",
        open_agents => "打开并聚焦指挥中心。在指挥中心内，匹配的“智能体”绑定优先。",
        back => "返回上一个主视图。",
        forward => "返回后再次进入下一个主视图。",
        open_transcript => "打开对话记录浮层。",
        find_transcript => "在完整对话记录中查找文本。",
        // Keep the new warnings action out of shared-config writes until older strict readers
        // accept it. Its built-in shortcuts remain available.
        focus_activity => "聚焦对话记录活动组，以展开或折叠其详情。",
        open_external_editor => "在外部编辑器中打开当前草稿。",
        copy => "复制上一条智能体回复到剪贴板。",
        clear_terminal => "清除终端界面。",
        toggle_vim_mode => "开启或关闭输入框 Vim 模式。",
        toggle_fast_mode [FastMode] => "开启或关闭快速模式。",
        toggle_raw_output => "切换原始回滚模式。",
        toggle_side_conversation => "在侧边对话与其父对话之间切换。",
        leader => "设置共享 leader 快捷键使用的前缀。",
    }
    chat "聊天" {
        interrupt_turn => "中断当前活跃回合。",
        decrease_reasoning_effort => "降低推理强度。",
        increase_reasoning_effort => "提高推理强度。",
        previous_permission_mode => "切换到上一个可用的权限模式。",
        next_permission_mode => "切换到下一个可用的权限模式。",
        edit_queued_message => "在问题间前进，然后编辑最后一条排队消息。",
        prompt_stack_back => "在问题间后退，回到输入框。",
        skip_question => "跳过当前聚焦的问题。",
        toggle_voice => "开始或停止语音对话。",
        open_presets => "运行或保存可复用的输入。",
        toggle_voice_mute => "静音或取消静音语音麦克风。",
        scroll_up => "Scroll up by one row.",
        scroll_down => "Scroll down by one row.",
    }
    composer "输入框" {
        submit => "提交当前输入框草稿。",
        queue => "任务运行时将草稿加入队列。",
        toggle_shortcuts => "显示或隐藏输入框快捷键浮层。",
        history_search_previous => "打开历史搜索或移到上一个匹配项。",
        history_search_next => "移到下一个历史搜索匹配项。",
        undo => "撤销上一次输入框编辑。",
        redo => "重做上一次输入框编辑。",
    }
    editor "编辑器" {
        insert_newline => "在编辑器中插入换行。",
        move_left => "光标左移。",
        move_right => "光标右移。",
        move_up => "光标上移。",
        move_down => "光标下移。",
        move_word_left => "移到上一个单词的开头。",
        move_word_right => "移到下一个单词的末尾。",
        move_line_start => "移到行首。",
        move_line_end => "Move to the end of the line.",
        delete_backward => "删除左侧一个字符。",
        delete_forward => "删除右侧一个字符。",
        delete_backward_word => "删除上一个单词。",
        delete_forward_word => "删除下一个单词。",
        kill_line_start => "删除光标到行首的内容。",
        kill_whole_line => "删除当前行。",
        kill_line_end => "删除光标到行尾的内容。",
        yank => "粘贴剪切缓冲区。",
    }
    vim_normal "Vim 普通模式" {
        enter_insert => "在光标处进入插入模式。",
        append_after_cursor => "在光标之后进入插入模式。",
        append_line_end => "在行尾进入插入模式。",
        insert_line_start => "在第一个非空白字符处进入插入模式。",
        open_line_below => "在下方新开一行并进入插入模式。",
        open_line_above => "在上方新开一行并进入插入模式。",
        enter_replace_mode => "进入替换模式并覆盖字符。",
        move_left => "在 Vim 普通模式下左移。",
        move_right => "在 Vim 普通模式下右移。",
        move_up => "在 Vim 普通模式下上移或调出更早的历史。",
        move_down => "在 Vim 普通模式下下移或调出更新的历史。",
        move_word_forward => "移到下一个单词的开头。",
        move_word_backward => "移到上一个单词的开头。",
        move_word_end => "移到当前或下一个单词的末尾。",
        move_line_start => "移到行首。",
        move_line_end => "Move to the end of the line.",
        find_forward => "在当前行查找下一个字符。",
        find_backward => "在当前行查找上一个字符。",
        till_forward => "Stop before the next character on the current line.",
        till_backward => "Stop after the previous character on the current line.",
        jump_top => "跳到缓冲区第一行。",
        jump_bottom => "跳到缓冲区最后一行。",
        delete_char => "删除光标下的字符。",
        replace_char => "替换光标下的字符。",
        toggle_case => "切换光标下字符的大小写并右移。",
        repeat_last_change => "重复上一次完整编辑。",
        substitute_char => "删除光标下的字符并进入插入模式。",
        delete_to_line_end => "删除光标到行尾的内容。",
        change_to_line_end => "修改光标到行尾的内容并进入插入模式。",
        yank_line => "复制整行。",
        paste_before => "粘贴到光标之前或当前行上方。",
        delete_char_backward => "删除光标前的字符。",
        substitute_line => "修改当前行并进入插入模式。",
        paste_after => "粘贴到光标之后。",
        start_delete_operator => "开始删除操作符并等待移动命令。",
        start_yank_operator => "开始复制操作符并等待移动命令。",
        start_change_operator => "开始修改操作符并等待移动命令或文本对象。",
        undo => "撤销上一次完整编辑。",
        redo => "重做上一次撤销的编辑。",
        cancel_operator => "取消待处理的 Vim 操作符。",
    }
    vim_search "Vim 搜索" {
        forward => "在当前缓冲区中向前搜索。",
        backward => "在当前缓冲区中向后搜索。",
        next => "重复已确认的搜索。",
        previous => "向相反方向重复搜索。",
    }
    vim_operator "Vim 操作符" {
        delete_line => "重复删除操作符以删除整行。",
        yank_line => "重复复制操作符以复制整行。",
        motion_left => "操作符移动：左。",
        motion_right => "操作符移动：右。",
        motion_up => "操作符移动：上。",
        motion_down => "操作符移动：下。",
        motion_word_forward => "操作符移动：下一个单词开头。",
        motion_word_backward => "操作符移动：上一个单词开头。",
        motion_word_end => "操作符移动：单词末尾。",
        motion_line_start => "操作符移动：行首。",
        motion_line_end => "操作符移动：行尾。",
        motion_find_forward => "操作符移动：当前行下一个字符。",
        motion_find_backward => "操作符移动：当前行上一个字符。",
        motion_till_forward => "Stop before the next character on the current line.",
        motion_till_backward => "Stop after the previous character on the current line.",
        motion_jump_top => "操作符移动：缓冲区第一行。",
        motion_jump_bottom => "操作符移动：缓冲区最后一行。",
        select_inner_text_object => "选择内部文本对象。",
        select_around_text_object => "选择一个包含边界的文本对象。",
        cancel => "取消待处理的操作符。",
    }
    vim_text_object "Vim 文本对象" {
        word => "选中当前单词。",
        big_word => "选中当前 WORD。",
        parentheses => "选中外围圆括号。",
        brackets => "选中外围方括号。",
        braces => "选中外围花括号。",
        double_quote => "选中外围双引号。",
        single_quote => "选中外围单引号。",
        backtick => "选中外围反引号。",
        cancel => "取消待处理的文本对象。",
    }
    pager "分页器" {
        scroll_up => "Scroll up by one row.",
        scroll_down => "Scroll down by one row.",
        page_up => "向上滚动一页。",
        page_down => "向下滚动一页。",
        half_page_up => "向上滚动半页。",
        half_page_down => "向下滚动半页。",
        jump_top => "跳到开头。",
        jump_bottom => "跳到末尾。",
        close => "关闭分页器浮层。",
        close_transcript => "关闭对话记录浮层。",
        find => "在对话记录分页器中查找文本。",
        mark_markdown => "在对话记录选择模式下标记 Markdown 块。",
    }
    list "列表" {
        move_up => "列表选择上移。",
        move_down => "列表选择下移。",
        move_left => "在列表选择器中向左横移。",
        move_right => "在列表选择器中向右横移。",
        page_up => "列表选择上移一页。",
        page_down => "列表选择下移一页。",
        jump_top => "跳到列表第一项。",
        jump_bottom => "跳到列表最后一项。",
        accept => "确认当前列表选择。",
        cancel => "取消并关闭选择视图。",
    }
    agents "智能体" {
        next_group => "选择下一组的第一个任务。",
        previous_group => "选择上一组的第一个任务。",
        resume => "打开会话恢复选择器。",
        search => "搜索可用的智能体任务。",
        new_task => "在选中的检出目录中打开新会话。",
        new_worktree => "基于项目默认分支在 worktree 中打开新会话。",
        fork => "分叉所选对话并打开新会话。",
        rename => "重命名所选任务。",
        stop => "停止所选运行中的任务。",
        archive => "归档所选任务及其子智能体。",
        delete => "永久删除所选任务及其子智能体。",
        hide => "隐藏所选任务，直到显式恢复。",
        toggle_grouping => "循环切换按项目、目录、状态或模型分组任务。",
    }
    approval "审批" {
        open_fullscreen => "全屏打开审批详情。",
        open_thread => "可用时打开审批来源会话。",
        approve => "批准主要选项。",
        approve_for_session => "可用时为本次会话批准。",
        approve_for_prefix => "可用时按 exec-policy 前缀批准。",
        deny => "可用时选择显式拒绝选项。",
        decline => "拒绝并提供修正指导。",
        cancel => "取消询问请求。",
    }
}

/// Convert a stable action identifier into a display label.
///
/// This is intentionally presentation-only: the returned string must never be
/// parsed back into an action name, because underscores and casing are part of
/// the stable config contract.
pub(crate) fn action_label(action: &str) -> String {
    if action == "change_host" {
        return "更改运行位置".to_string();
    }
    action
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            let Some(first) = chars.next() else {
                return String::new();
            };
            format!("{}{}", first.to_ascii_uppercase(), chars.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Format an action's active single-key and chord alternatives in config order.
///
/// Duplicate runtime variants that normalize to the same config spec are shown
/// once so compatibility defaults do not appear as separate user choices.
pub(super) fn format_action_binding_summary(
    runtime_keymap: &RuntimeKeymap,
    context: &str,
    action: &str,
) -> String {
    let specs = super::active_binding_specs(runtime_keymap, context, action).unwrap_or_else(|_| {
        bindings_for_action(runtime_keymap, context, action)
            .unwrap_or_default()
            .iter()
            .filter_map(|binding| super::binding_to_config_key_spec(*binding).ok())
            .collect()
    });
    let mut seen = BTreeSet::new();
    let specs = specs
        .into_iter()
        .filter(|spec| seen.insert(spec.clone()))
        .map(|spec| {
            let Some(completion) = spec.strip_prefix("leader ") else {
                return spec;
            };
            let resolved = runtime_keymap
                .chords
                .leader
                .iter()
                .filter_map(|prefix| super::binding_to_config_key_spec(*prefix).ok())
                .map(|prefix| format!("{prefix} {completion}"))
                .collect::<Vec<_>>();
            if resolved.is_empty() {
                format!("{spec} (inactive)")
            } else {
                format!("{spec} ({})", resolved.join(", "))
            }
        })
        .collect::<Vec<_>>();
    if specs.is_empty() {
        "unbound".to_string()
    } else {
        specs.join(", ")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum KeymapDebugBindingSource {
    Custom,
    CustomGlobal,
    Default,
}

impl KeymapDebugBindingSource {
    pub(super) const fn label(&self) -> &'static str {
        match self {
            Self::Custom => "自定义",
            Self::CustomGlobal => "自定义全局",
            Self::Default => "默认",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct KeymapDebugActionMatch {
    pub(super) context: &'static str,
    pub(super) action: &'static str,
    pub(super) label: String,
    pub(super) description: &'static str,
    pub(super) source: KeymapDebugBindingSource,
}

pub(super) fn matching_actions_for_key_event(
    runtime_keymap: &RuntimeKeymap,
    keymap_config: &TuiKeymap,
    event: KeyEvent,
) -> Vec<KeymapDebugActionMatch> {
    KEYMAP_ACTIONS
        .iter()
        .filter_map(|descriptor| {
            let bindings =
                bindings_for_action(runtime_keymap, descriptor.context, descriptor.action)?;
            bindings
                .iter()
                .any(|binding| binding.is_press(event))
                .then(|| KeymapDebugActionMatch {
                    context: descriptor.context,
                    action: descriptor.action,
                    label: action_label(descriptor.action),
                    description: descriptor.description,
                    source: debug_binding_source(keymap_config, descriptor),
                })
        })
        .collect()
}

fn debug_binding_source(
    keymap_config: &TuiKeymap,
    descriptor: &KeymapActionDescriptor,
) -> KeymapDebugBindingSource {
    let mut keymap_config = keymap_config.clone();
    let Some(slot) = binding_slot(&mut keymap_config, descriptor.context, descriptor.action) else {
        return KeymapDebugBindingSource::Default;
    };
    if slot.is_some() {
        return KeymapDebugBindingSource::Custom;
    }

    let Some(global_slot) = global_fallback_slot(&mut keymap_config, descriptor) else {
        return KeymapDebugBindingSource::Default;
    };
    if global_slot.is_some() {
        KeymapDebugBindingSource::CustomGlobal
    } else {
        KeymapDebugBindingSource::Default
    }
}

fn global_fallback_slot<'a>(
    keymap: &'a mut TuiKeymap,
    descriptor: &KeymapActionDescriptor,
) -> Option<&'a mut Option<KeybindingsSpec>> {
    if descriptor.context != "composer" {
        return None;
    }

    match descriptor.action {
        "submit" => Some(&mut keymap.global.submit),
        "queue" => Some(&mut keymap.global.queue),
        "toggle_shortcuts" => Some(&mut keymap.global.toggle_shortcuts),
        _ => None,
    }
}
