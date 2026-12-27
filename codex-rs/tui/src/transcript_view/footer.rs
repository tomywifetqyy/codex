//! Project transcript interactions and page-loading feedback into the existing footer.
//! The footer yields loading feedback to the temporary row at the top of the viewport.
//! Surface owners supply the latest shortcut because legacy pagers reserve Escape for editing.
//! Known navigation labels style keys separately from prose; transcript and query text stay untouched.

use super::*;
use crate::bottom_pane::TranscriptFocus;
use crate::bottom_pane::TranscriptFooter;
use crate::footer_hint::first_fitting_line;
use crate::key_hint::key_label_spans;
use crate::motion::MotionMode;
use crate::motion::shimmer_text;
use crate::style::accent_color;
use crossterm::event::KeyCode;
use unicode_width::UnicodeWidthStr;

impl TranscriptView {
    fn markdown_mark_hint(&self) -> Option<String> {
        let label = self.block_hint()?;
        let mark = self
            .disclosure
            .keymap
            .primary_hint(crate::keymap::KeymapContext::Pager, "mark_markdown")?;
        Some(format!("{} mark {label}", mark.display_label()))
    }

    pub(crate) fn footer_with_navigation(
        &self,
        width: u16,
        motion: MotionMode,
        latest_navigation: &str,
    ) -> Option<TranscriptFooter> {
        if let Some(mode) = &self.copy_mode {
            return Some(TranscriptFooter {
                text: vec![
                    Line::from(format!("Copy {}", mode.label.to_lowercase())).bold(),
                    navigation_line("↑/↓/j/k 选择 · g/G 首尾 · enter 复制 · esc 关闭"),
                ]
                .into(),
                cursor_column: None,
                focus: TranscriptFocus::Keyboard,
            });
        }
        // A mouse-down anchor owns the gesture, but has no text to copy yet. Compare
        // source positions so movement across wrapping or padding is not a selection.
        let has_selected_text = self.selection.as_ref().is_some_and(|selection| {
            (selection.start.key, selection.start.offset)
                != (selection.end.key, selection.end.offset)
        });
        if let Some((query, cursor)) = self.search_footer(width) {
            return Some(TranscriptFooter {
                text: vec![
                    query,
                    if has_selected_text {
                        selection_hint(width)
                    } else {
                        self.search.status_line(width, self.history)
                    },
                ]
                .into(),
                cursor_column: Some(cursor),
                focus: TranscriptFocus::Keyboard,
            });
        }
        if !self.select_mode.is_some_and(|mode| mode.yank.is_some())
            && let Some(footer) = self.dot_footer(width)
        {
            return Some(footer);
        }

        if let Some(mode) = self.select_mode {
            let hints = if self.is_yanking_history() {
                [
                    "正在加载更早的行以复制 · esc 取消",
                    "加载中… · esc 取消",
                    "esc 取消",
                    "esc",
                ]
                .map(str::to_owned)
            } else if mode.yank == Some(super::select_mode::PendingYank::Motion) {
                [
                    "y 复制行 · h/l/w/b/e/0/$ 复制文本 · j/k/g/G 复制行 · esc 取消",
                    "y 复制行 · w/b/e/0/$ 复制文本 · j/k 复制行 · esc 取消",
                    "y 复制行 · esc 取消",
                    "esc 取消",
                ]
                .map(str::to_owned)
            } else if let Some(hints) = self.block_mark_hints() {
                hints
            } else if let Some(mark) = self.table_mark() {
                let (full, short, minimal) =
                    if mark.kind == super::select_mode::table::TableMarkKind::Text {
                        (
                            "方向键/hjkl 在单元格内移动 · o 交换 · y 复制 · v/esc 清除",
                            "方向键移动 · y 复制 · esc 清除",
                            "y 复制 · esc 清除",
                        )
                    } else {
                        (
                            concat!(
                                "方向键/hjkl 扩展单元格 · tab 展开为表格",
                                " · v 标记文本 · o 交换 · y 复制 · esc 清除"
                            ),
                            "方向键 扩展选区 · v 标记文本 · y 复制",
                            "v 标记文本 · y 复制",
                        )
                    };
                [full, short, minimal, "esc 清除"].map(str::to_owned)
            } else if self.select_cursor_link().is_some() {
                let mark = self.markdown_mark_hint().filter(|mark| {
                    mark.width() + " · enter 打开链接".width() <= usize::from(width)
                });
                let (extra, compact) = match mark {
                    Some(mark) => (format!(" · {mark}"), format!("{mark} · enter 打开链接")),
                    None => (String::new(), "enter 打开链接 · q 关闭".to_owned()),
                };
                [
                    format!(
                        "方向键/hjkl 移动 · v 标记文本 · V 标记整行{extra} · / 查找 · enter 打开链接 · q 关闭"
                    ),
                    format!("方向键/hjkl 移动 · v 标记{extra} · enter 打开链接 · q 关闭"),
                    compact,
                    "enter 打开链接".to_owned(),
                ]
            } else if !has_selected_text && let Some(mark) = self.markdown_mark_hint() {
                [
                    format!(
                        "方向键/hjkl 移动 · v 标记文本 · V 标记整行 · {mark} · / 查找 · q 关闭"
                    ),
                    format!("方向键 移动 · {mark} · v 标记文本"),
                    format!("{mark} · q close"),
                    mark,
                ]
            } else if has_selected_text {
                let copy = crate::key_hint::ctrl(KeyCode::Char('c')).display_label();
                let lines = if self.can_yank_lines() {
                    " · Y 复制行"
                } else {
                    ""
                };
                [
                    format!(
                        "方向键/hjkl/w/b/e 移动 · home/end/0/$/g/G/⌃home/⌃end 行首行尾 · pgup/pgdn/⌃b/⌃f/⌃u/⌃d 翻页 · v/space/V 标记 · o 交换 · / 查找 · y/{copy} 复制{lines} · enter 复制并回到最新 · esc 清除 · q 关闭"
                    ),
                    format!(
                        "方向键/hjkl 移动 · o 交换 · y/{copy} 复制{lines} · enter 复制并回到最新 · esc 清除 · q 关闭"
                    ),
                    format!("y/{copy} 复制{lines} · enter 复制并回到最新 · esc 清除"),
                    format!("y copy{lines} · q close"),
                ]
            } else {
                let line = if self.can_yank_lines() { "Y/yy" } else { "yy" };
                [
                    format!(
                        "方向键/hjkl/w/b/e 移动 · home/end/0/$/g/G/⌃home/⌃end 行首行尾 · pgup/pgdn/⌃b/⌃f/⌃u/⌃d 翻页 · v/space/V/shift+方向键 标记 · {line} 复制整行 · / 查找 · n/N 下一个 · enter/q/esc 关闭"
                    ),
                    format!(
                        "方向键/hjkl/w/b/e 移动 · 0/$/g/G 行首行尾 · v/space/V 标记 · {line} 复制整行 · / 查找 · enter/q/esc 关闭"
                    ),
                    format!("方向键/hjkl 移动 · v/V 标记 · {line} 复制整行 · / 查找 · q 关闭"),
                    "v mark · enter/q close".to_owned(),
                ]
            };
            return Some(TranscriptFooter {
                text: first_fitting_line(
                    hints.iter().map(String::as_str).map(navigation_line),
                    width,
                )
                .into(),
                cursor_column: None,
                focus: TranscriptFocus::Keyboard,
            });
        }
        let pending = self.loading_in_footer() || self.history == TranscriptHistoryState::Failed;
        if has_selected_text {
            return Some(TranscriptFooter {
                text: if self.tail_visible && !pending {
                    selection_hint(width)
                } else {
                    first_fitting_line(
                        [
                            self.status_line_with_navigation(
                                &format!(
                                    "{} copy · enter copy & follow · esc clear",
                                    crate::key_hint::ctrl(KeyCode::Char('c')).display_label()
                                ),
                                motion,
                            ),
                            selection_hint(width),
                        ],
                        width,
                    )
                }
                .into(),
                cursor_column: None,
                focus: TranscriptFocus::NonModalSelection,
            });
        }
        if self.search.is_reading() && !pending && !self.is_activity_focused() {
            return Some(TranscriptFooter {
                text: self.search.status_line(width, self.history).into(),
                cursor_column: None,
                focus: TranscriptFocus::Passive,
            });
        }
        if self.is_activity_focused() && !pending {
            return self.disclosure_footer(width);
        }
        // Selection can pause following without hiding the current final row.
        let can_return =
            self.selection.is_none() && self.can_return_to_latest() && !self.tail_visible;
        (pending || self.unseen_activity || can_return).then(|| {
            let navigation = if self.can_return_to_latest() {
                latest_navigation
            } else {
                ""
            };
            let mut status = self.status_line_with_navigation(navigation, motion);
            // Loading must not resize the composer or move its caret. Shorten secondary text
            // before clipping either shortcut; failed loads prioritize their retry action.
            if status.width() > usize::from(width) {
                status = if self.loading_in_footer() {
                    let loading = if navigation.is_empty() {
                        if "↑ Loading…".width() <= usize::from(width) {
                            "Loading…"
                        } else {
                            "…"
                        }
                    } else if "↑ Loading… · ".width() + navigation.width() <= usize::from(width)
                    {
                        "Loading… · "
                    } else {
                        "… "
                    };
                    let mut spans = vec!["↑ ".fg(accent_color())];
                    spans.extend(shimmer_text(loading, motion));
                    spans.extend(navigation_line(navigation).spans);
                    Line::from(spans)
                } else if self.history == TranscriptHistoryState::Failed {
                    let mut spans = vec!["重试：".dim()];
                    spans.extend(key_label_spans(&JumpTarget::Beginning.hint_label()));
                    Line::from(spans)
                } else if navigation.is_empty() {
                    Line::from("新活动").dim()
                } else if self.unseen_activity {
                    let mut spans = vec!["New · ".dim()];
                    spans.extend(navigation_line(navigation).spans);
                    Line::from(spans)
                } else {
                    navigation_line(navigation)
                };
            }
            let retry = if self.history == TranscriptHistoryState::Failed {
                format!(
                    "{} retry",
                    crate::key_hint::ctrl(KeyCode::Home).display_label()
                )
            } else {
                navigation.to_owned()
            };
            TranscriptFooter {
                text: first_fitting_line(
                    [status, navigation_line(&retry), navigation_line(navigation)],
                    width,
                )
                .into(),
                cursor_column: None,
                focus: TranscriptFocus::Passive,
            }
        })
    }

    pub(crate) fn status_line_with_navigation(
        &self,
        navigation: &str,
        motion: MotionMode,
    ) -> Line<'static> {
        if self.loading_in_footer() {
            let mut spans = vec!["↑ ".fg(accent_color())];
            spans.extend(shimmer_text(history_scroll::LOADING_MESSAGE, motion));
            if self.unseen_activity {
                spans.push(" · 新活动".dim());
            }
            if !navigation.is_empty() {
                spans.push(" · ".dim());
                spans.extend(navigation_line(navigation).spans);
            }
            return Line::from(spans);
        }
        if self.selection.is_some() && self.history == TranscriptHistoryState::Failed {
            let mut spans = navigation_line(navigation).spans;
            spans.push(" · Retry: ".dim());
            spans.extend(key_label_spans(&JumpTarget::Beginning.hint_label()));
            return Line::from(spans);
        }
        let history = match self.history {
            TranscriptHistoryState::Failed => {
                let mut spans = vec!["重试历史：".dim()];
                spans.extend(key_label_spans(&JumpTarget::Beginning.hint_label()));
                spans.push(".  ".dim());
                spans
            }
            TranscriptHistoryState::Partial => vec!["有更早的消息可用。  ".dim()],
            TranscriptHistoryState::LoadingOlder
            | TranscriptHistoryState::LoadingBeginning
            | TranscriptHistoryState::Complete
            | TranscriptHistoryState::Idle => Vec::new(),
        };
        let activity = if self.unseen_activity {
            if history.is_empty() && navigation.is_empty() {
                "新活动"
            } else {
                "新活动 · "
            }
        } else {
            ""
        };
        let mut spans = vec![activity.dim()];
        spans.extend(history);
        spans.extend(navigation_line(navigation).spans);
        Line::from(spans)
    }

    pub(crate) fn loading_in_footer(&self) -> bool {
        self.is_loading_history()
            && self.loading_area.is_empty()
            && (!self.waiting_for_older_page() || self.area.height <= 1)
    }

    pub(crate) fn is_loading_history(&self) -> bool {
        matches!(
            self.history,
            TranscriptHistoryState::LoadingOlder | TranscriptHistoryState::LoadingBeginning
        )
    }
}

fn selection_hint(width: u16) -> Line<'static> {
    first_fitting_line(
        [
            &format!(
                "{} copy · enter copy & follow · esc clear",
                crate::key_hint::ctrl(KeyCode::Char('c')).display_label()
            ),
            "enter 复制并跟随 · esc 清除",
            "enter 复制+↓ · esc",
            "esc 清除",
        ]
        .map(navigation_line),
        width,
    )
}

/// Style only the explicit key-label prefixes of trusted navigation hints.
///
/// Callers supply UI-authored hints, including runtime key chords followed by a known action.
/// Unknown segments remain dim prose; this must never be applied to transcript or query content.
pub(super) fn navigation_line(navigation: &str) -> Line<'static> {
    let mut spans = Vec::new();
    for (index, hint) in navigation.split(" · ").enumerate() {
        if index > 0 {
            spans.push(" · ".dim());
        }
        let action = [
            " copy & follow",
            " copy & latest",
            " 复制行",
            " 复制行",
            " 复制文本",
            " 打开链接",
            " 清除选择",
            " copy+↓",
            " 扩展单元格",
            " extend",
            " expand",
            " shrink",
            " 在单元格内移动",
            " move",
            " ends",
            " page",
            " mark",
            " find",
            " swap",
            " previous",
            " accept",
            " cancel",
            " older",
            " newer",
            " latest",
            " retry",
            " select",
            " copy",
            " clear",
            " next",
            " close",
        ]
        .into_iter()
        .find(|action| hint.ends_with(*action));
        if let Some(action) = action {
            spans.extend(key_label_spans(&hint[..hint.len() - action.len()]));
            spans.push(action.dim());
        } else if let Some(at) = hint.rfind(" mark ").or_else(|| hint.rfind(" 展开为 ")) {
            // The Markdown target can be several words (e.g. "list item").
            let (key, action) = hint.split_at(at);
            spans.extend(key_label_spans(key));
            spans.push(action.to_owned().dim());
        } else if hint == "esc" {
            spans.extend(key_label_spans(hint));
        } else {
            spans.push(hint.to_owned().dim());
        }
    }
    Line::from(spans)
}

#[cfg(test)]
#[path = "footer_tests.rs"]
mod tests;
