//! Render Find query input and navigation hints without owning search transitions.

use super::*;
use crate::bottom_pane::TextAreaState;
use ratatui::text::Span;
use ratatui::widgets::StatefulWidgetRef;
use unicode_width::UnicodeWidthStr;

impl TranscriptView {
    /// Project the editor and its caret from the same one-row viewport into the existing footer.
    pub(crate) fn search_footer(&self, width: u16) -> Option<(Line<'static>, u16)> {
        if !self.is_search_editing() || width == 0 {
            return None;
        }
        let area = Rect::new(/*x*/ 0, /*y*/ 0, width, /*height*/ 1);
        let mut buffer = Buffer::empty(area);
        let prefix_width = width.saturating_sub(/*rhs*/ 1).min(/*other*/ 6);
        Line::from("查找：").dim().render(
            Rect::new(/*x*/ 0, /*y*/ 0, prefix_width, /*height*/ 1),
            &mut buffer,
        );
        let query_area = Rect::new(
            prefix_width,
            /*y*/ 0,
            width - prefix_width,
            /*height*/ 1,
        );
        let mut state = TextAreaState::default();
        StatefulWidgetRef::render_ref(&&self.search.editor, query_area, &mut buffer, &mut state);
        let (cursor_column, _) = self
            .search
            .editor
            .cursor_pos_with_state(query_area, state)?;
        let mut spans = Vec::new();
        let mut column = 0;
        while column < width {
            let cell = &buffer[(column, 0)];
            spans.push(Span::styled(cell.symbol().to_string(), cell.style()));
            column += cell.symbol().width().max(/*other*/ 1) as u16;
        }
        Some((Line::from(spans), cursor_column))
    }
}

impl Search {
    pub(in crate::transcript_view) fn status_line(
        &self,
        width: u16,
        history: TranscriptHistoryState,
    ) -> Line<'static> {
        let previous = crate::key_hint::ctrl(crossterm::event::KeyCode::Char('p')).display_label();
        let next = crate::key_hint::ctrl(crossterm::event::KeyCode::Char('n')).display_label();
        let retry_hint = format!("{previous} retry");
        let unavailable_hint = format!("历史不可用 · {retry_hint}");
        let next_hint = format!("enter 接受 · {previous} 更早 · {next} 更新");
        let exhausted_hint = format!("没有更多匹配 · {next_hint}");
        let (status, compact) = match self.progress {
            Progress::Idle | Progress::Found if self.is_reading() => {
                ("ctrl+p older · ctrl+n newer", "ctrl+p older")
            }
            Progress::Idle if !self.editor.is_empty() => (next_hint.as_str(), "enter 接受"),
            Progress::Idle => ("输入以查找", "输入以查找"),
            Progress::Restart | Progress::Scanning(_) => ("Searching…", "Searching…"),
            Progress::AwaitingHistory if history == TranscriptHistoryState::Failed => {
                (unavailable_hint.as_str(), retry_hint.as_str())
            }
            Progress::AwaitingHistory => ("正在搜索更早的历史…", "Loading…"),
            Progress::Found => (next_hint.as_str(), "enter 接受"),
            Progress::Exhausted if self.is_reading() && self.current.is_some() => (
                "没有更多匹配 · ctrl+p 更早 · ctrl+n 更新",
                "ctrl+p older",
            ),
            Progress::Exhausted if self.current.is_some() => {
                (exhausted_hint.as_str(), "enter 接受")
            }
            Progress::Exhausted => ("无匹配项", "无匹配项"),
        };
        let limit = if self.query_truncated {
            " · 查询内容限制为 4 KiB"
        } else {
            ""
        };
        if self.is_reading() {
            return crate::footer_hint::first_fitting_line(
                [
                    format!("查找 · {status} · esc 回到最新"),
                    format!("查找 · {compact} · esc 回到最新"),
                    "esc 回到最新".to_owned(),
                ]
                .map(|hint| crate::transcript_view::footer::navigation_line(&hint)),
                width,
            );
        }
        crate::footer_hint::first_fitting_line(
            [
                format!("{status} · 完整对话记录 · esc 取消{limit}"),
                format!("{status} · esc 取消{limit}"),
                format!("{compact} · esc 取消"),
                format!("{compact} · esc"),
                "esc 取消".to_owned(),
            ]
            .map(|hint| crate::transcript_view::footer::navigation_line(&hint)),
            width,
        )
    }
}
