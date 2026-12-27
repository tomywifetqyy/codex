use codex_feedback::CODEX_APP_DIRECTORY_CACHE_ATTACHMENT_FILENAME;
use codex_feedback::CODEX_APPS_TOOLS_CACHE_ATTACHMENT_FILENAME;
use codex_feedback::DOCTOR_REPORT_ATTACHMENT_FILENAME;
use codex_feedback::FEEDBACK_DIAGNOSTICS_ATTACHMENT_FILENAME;
use codex_feedback::FeedbackDiagnostics;
use codex_feedback::GUARDIAN_MESSAGE_BOARD_ATTACHMENT_FILENAME;
use codex_feedback::WINDOWS_SANDBOX_LOG_ATTACHMENT_FILENAME;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::widgets::Wrap;

use crate::app_event::AppEvent;
use crate::app_event::FeedbackCategory;
use crate::app_event::FeedbackConsent;
use crate::app_event::FeedbackShareTarget;
use crate::app_event_sender::AppEventSender;
use crate::history_cell;

use super::popup_consts::standard_popup_hint_line;

const BASE_CLI_BUG_ISSUE_URL: &str =
    "https://github.com/openai/codex/issues/new?template=3-cli.yml";
/// Internal routing link for employee feedback follow-ups. This must not be shown to external users.
const CODEX_FEEDBACK_INTERNAL_URL: &str = "http://go/codex-feedback-internal";

/// The target audience for feedback disclosure and follow-up instructions.
///
/// This controls displayed copy and links, not feedback upload behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FeedbackAudience {
    OpenAiEmployee,
    External,
}

pub(crate) fn should_show_feedback_connectivity_details(
    category: FeedbackCategory,
    diagnostics: &FeedbackDiagnostics,
) -> bool {
    category != FeedbackCategory::GoodResult && !diagnostics.is_empty()
}

pub(crate) fn feedback_classification(category: FeedbackCategory) -> &'static str {
    match category {
        FeedbackCategory::BadResult => "bad_result",
        FeedbackCategory::GoodResult => "good_result",
        FeedbackCategory::Bug => "bug",
        FeedbackCategory::SafetyCheck => "safety_check",
        FeedbackCategory::Other => "other",
    }
}

pub(crate) fn feedback_success_cell(
    category: FeedbackCategory,
    include_logs: bool,
    thread_id: &str,
    cloud_feedback_id: Option<&str>,
    feedback_audience: FeedbackAudience,
) -> history_cell::WebHyperlinkHistoryCell {
    let prefix = if include_logs {
        "• 反馈已上传。"
    } else {
        "• 反馈已记录（不含日志）。"
    };
    let issue_url = issue_url_for_category(category, thread_id, feedback_audience);
    let mut lines = vec![Line::from(match issue_url.as_ref() {
        Some(_) if feedback_audience == FeedbackAudience::OpenAiEmployee => {
            format!("{prefix} 你可以在 #codex-feedback 中分享：")
        }
        Some(_) => format!("{prefix} 请通过以下 URL 提交 issue："),
        None => format!("{prefix} 感谢你的反馈！"),
    })];
    match issue_url {
        Some(url) if feedback_audience == FeedbackAudience::OpenAiEmployee => {
            let feedback_id = cloud_feedback_id.unwrap_or(thread_id);
            lines.extend([
                "".into(),
                Line::from(vec![
                    "  ".into(),
                    url.fg(crate::style::accent_color()).underlined(),
                ]),
                "".into(),
                Line::from(vec![
                    "  Sentry 反馈 ID：".into(),
                    feedback_id.to_string().bold(),
                ]),
                Line::from(vec![
                    "  Sentry URL：".into(),
                    format!("https://go/codex-feedback/{feedback_id}")
                        .fg(crate::style::accent_color())
                        .underlined(),
                ]),
            ]);
        }
        Some(url) => {
            lines.extend([
                "".into(),
                Line::from(vec![
                    "  ".into(),
                    url.fg(crate::style::accent_color()).underlined(),
                ]),
                "".into(),
                Line::from(vec![
                    "  或在已有 issue 中提及你的会话 ID ".into(),
                    thread_id.to_string().bold(),
                    "。".into(),
                ]),
            ]);
        }
        None => {
            lines.extend([
                "".into(),
                Line::from(vec!["  会话 ID：".into(), thread_id.to_string().bold()]),
            ]);
        }
    }
    if let Some(id) = cloud_feedback_id
        && (feedback_audience == FeedbackAudience::External
            || category == FeedbackCategory::GoodResult)
    {
        lines.push(Line::from(vec![
            "  反馈 ID：".into(),
            id.to_string().bold(),
        ]));
    }
    history_cell::WebHyperlinkHistoryCell::new(lines)
}

fn issue_url_for_category(
    category: FeedbackCategory,
    thread_id: &str,
    feedback_audience: FeedbackAudience,
) -> Option<String> {
    // Only certain categories provide a follow-up link. We intentionally keep
    // the external GitHub behavior identical while routing internal users to
    // the internal go link.
    match category {
        FeedbackCategory::Bug
        | FeedbackCategory::BadResult
        | FeedbackCategory::SafetyCheck
        | FeedbackCategory::Other => Some(match feedback_audience {
            FeedbackAudience::OpenAiEmployee => slack_feedback_url(thread_id),
            FeedbackAudience::External => {
                format!("{BASE_CLI_BUG_ISSUE_URL}&steps=Uploaded%20thread:%20{thread_id}")
            }
        }),
        FeedbackCategory::GoodResult => None,
    }
}

/// Build the internal follow-up URL.
///
/// We accept a `thread_id` so the call site stays symmetric with the external
/// path, but we currently point to a fixed channel without prefilling text.
fn slack_feedback_url(_thread_id: &str) -> String {
    CODEX_FEEDBACK_INTERNAL_URL.to_string()
}

// Build the selection popup params for feedback categories.
pub(crate) fn feedback_selection_params(
    share: Option<FeedbackShareTarget>,
) -> super::SelectionViewParams {
    super::SelectionViewParams {
        title: Some("这次体验如何？".to_string()),
        items: vec![
            make_feedback_item(
                share.clone(),
                "bug",
                "崩溃、报错、卡顿或界面/行为异常",
                FeedbackCategory::Bug,
            ),
            make_feedback_item(
                share.clone(),
                "结果不好",
                "输出偏离目标、不正确、不完整或没有帮助",
                FeedbackCategory::BadResult,
            ),
            make_feedback_item(
                share.clone(),
                "结果很好",
                "有帮助、正确、高质量或令人愉快的出色结果",
                FeedbackCategory::GoodResult,
            ),
            make_feedback_item(
                share.clone(),
                "安全检查",
                "正常使用被安全检查或拒绝策略误拦",
                FeedbackCategory::SafetyCheck,
            ),
            make_feedback_item(
                share,
                "other",
                "速度慢、功能建议、体验反馈或其他任何问题",
                FeedbackCategory::Other,
            ),
        ],
        ..super::SelectionViewParams::picker()
    }
}

fn make_feedback_item(
    share: Option<FeedbackShareTarget>,
    name: &str,
    description: &str,
    category: FeedbackCategory,
) -> super::SelectionItem {
    let action: super::SelectionAction = Box::new(move |sender: &AppEventSender| {
        sender.send(AppEvent::OpenFeedbackConsent {
            category,
            share: share.clone(),
        });
    });
    super::SelectionItem {
        name: name.to_string(),
        description: Some(description.to_string()),
        actions: vec![action],
        dismiss_on_select: true,
        ..Default::default()
    }
}

/// Choose optional attachments before saving or sending the report.
pub(crate) fn feedback_consent_params(
    share: Option<FeedbackShareTarget>,
    category: FeedbackCategory,
    rollout_path: Option<std::path::PathBuf>,
    auto_review_rollout_filename: Option<String>,
    include_windows_sandbox_log: bool,
    can_save: bool,
    feedback_diagnostics: &FeedbackDiagnostics,
) -> super::SelectionViewParams {
    let action = |consent, share: Option<FeedbackShareTarget>| -> super::SelectionAction {
        Box::new(move |sender| {
            sender.send(AppEvent::OpenFeedbackNote {
                category,
                consent,
                share: share.clone(),
            });
        })
    };

    let disclosure = if can_save {
        "保存 ZIP 不会向 OpenAI 提交反馈。\n文件可能包含提示词、命令和工具输出："
    } else {
        "文件可能包含提示词、命令和工具输出："
    };
    let mut header_lines: Vec<Box<dyn crate::render::renderable::Renderable>> = vec![
        Line::from("包含日志和会话历史吗？".bold()).into(),
        Line::from("").into(),
        Paragraph::new(disclosure)
            .dim()
            .wrap(Wrap { trim: false })
            .into(),
        Line::from(vec!["  • ".into(), "codex-logs.log".into()]).into(),
        Line::from(vec!["  • ".into(), "client-logs.txt（如可用）".into()]).into(),
        Line::from(vec![
            "  • ".into(),
            DOCTOR_REPORT_ATTACHMENT_FILENAME.into(),
        ])
        .into(),
        Line::from(vec![
            "  • ".into(),
            format!("{CODEX_APPS_TOOLS_CACHE_ATTACHMENT_FILENAME}（如可用）").into(),
        ])
        .into(),
        Line::from(vec![
            "  • ".into(),
            format!("{CODEX_APP_DIRECTORY_CACHE_ATTACHMENT_FILENAME}（如可用）").into(),
        ])
        .into(),
        Line::from(vec![
            "  • ".into(),
            format!("{GUARDIAN_MESSAGE_BOARD_ATTACHMENT_FILENAME}（智能体树，如可用）")
                .into(),
        ])
        .into(),
    ];
    if include_windows_sandbox_log {
        header_lines.push(
            Line::from(vec![
                "  • ".into(),
                WINDOWS_SANDBOX_LOG_ATTACHMENT_FILENAME.into(),
            ])
            .into(),
        );
    }
    if let Some(path) = rollout_path.as_deref()
        && let Some(name) = path.file_name().map(|s| s.to_string_lossy().to_string())
    {
        header_lines.push(Line::from(vec!["  • ".into(), name.into()]).into());
    }
    if let Some(filename) = auto_review_rollout_filename {
        header_lines.push(Line::from(vec!["  • ".into(), filename.into()]).into());
    }
    if !feedback_diagnostics.is_empty() {
        header_lines.push(
            Line::from(vec![
                "  • ".into(),
                FEEDBACK_DIAGNOSTICS_ATTACHMENT_FILENAME.into(),
            ])
            .into(),
        );
    }
    if should_show_feedback_connectivity_details(category, feedback_diagnostics) {
        header_lines.push(Line::from("").into());
        header_lines.push(Line::from("连接诊断".bold()).into());
        for diagnostic in feedback_diagnostics.diagnostics() {
            header_lines
                .push(Line::from(vec!["  - ".into(), diagnostic.headline.clone().into()]).into());
            for detail in &diagnostic.details {
                header_lines.push(Line::from(vec!["    - ".dim(), detail.clone().into()]).into());
            }
        }
    }

    super::SelectionViewParams {
        footer_hint: Some(standard_popup_hint_line()),
        items: vec![
            super::SelectionItem {
                name: "是".to_string(),
                description: Some("在报告中包含会话日志和诊断".to_string()),
                actions: vec![action(FeedbackConsent::SessionLogs, share)],
                dismiss_on_select: true,
                ..Default::default()
            },
            super::SelectionItem {
                name: "No".to_string(),
                description: Some("仅保留你的备注和报告元数据".to_string()),
                actions: vec![action(FeedbackConsent::NoteOnly, /*share*/ None)],
                dismiss_on_select: true,
                ..Default::default()
            },
        ],
        header: Box::new(crate::render::renderable::ColumnRenderable::with(
            header_lines,
        )),
        ..super::SelectionViewParams::confirmation()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::renderable::Renderable;
    use codex_feedback::FeedbackDiagnostic;
    use pretty_assertions::assert_eq;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn render_renderable(renderable: &dyn Renderable, width: u16) -> String {
        let height = renderable.desired_height(width);
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        renderable.render(area, &mut buf);
        render_buffer(area, &buf)
    }

    fn render_buffer(area: Rect, buf: &Buffer) -> String {
        let mut lines: Vec<String> = (0..area.height)
            .map(|row| {
                let mut line = String::new();
                for col in 0..area.width {
                    let symbol = buf[(area.x + col, area.y + row)].symbol();
                    if symbol.is_empty() {
                        line.push(' ');
                    } else {
                        line.push_str(&crate::terminal_hyperlinks::strip_osc8(symbol));
                    }
                }
                line.trim_end().to_string()
            })
            .collect();

        while lines.first().is_some_and(|l| l.trim().is_empty()) {
            lines.remove(0);
        }
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        lines.join("\n")
    }

    fn render_cell(cell: &impl history_cell::HistoryCell, width: u16) -> String {
        cell.display_lines(width)
            .into_iter()
            .map(|line| {
                line.spans
                    .into_iter()
                    .map(|span| span.content.into_owned())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn feedback_upload_consent_lists_doctor_report() {
        let params = feedback_consent_params(
            /*share*/ None,
            FeedbackCategory::Bug,
            Some(std::path::PathBuf::from("rollout.jsonl")),
            Some("auto-review-rollout.jsonl".to_string()),
            /*include_windows_sandbox_log*/ false,
            /*can_save*/ true,
            &FeedbackDiagnostics::default(),
        );

        let rendered = render_renderable(params.header.as_ref(), /*width*/ 60);

        insta::assert_snapshot!("feedback_upload_consent_lists_doctor_report", rendered);
    }

    #[test]
    fn feedback_upload_consent_lists_windows_sandbox_log_when_included() {
        let params = feedback_consent_params(
            /*share*/ None,
            FeedbackCategory::Bug,
            Some(std::path::PathBuf::from("rollout.jsonl")),
            Some("auto-review-rollout.jsonl".to_string()),
            /*include_windows_sandbox_log*/ true,
            /*can_save*/ true,
            &FeedbackDiagnostics::default(),
        );

        let rendered = render_renderable(params.header.as_ref(), /*width*/ 60);

        insta::assert_snapshot!(
            "feedback_upload_consent_lists_windows_sandbox_log_when_included",
            rendered
        );
    }

    #[test]
    fn should_show_feedback_connectivity_details_only_for_non_good_result_with_diagnostics() {
        let diagnostics = FeedbackDiagnostics::new(vec![FeedbackDiagnostic {
            headline: "Proxy environment variables are set and may affect connectivity."
                .to_string(),
            details: vec!["HTTP_PROXY = http://proxy.example.com:8080".to_string()],
        }]);

        assert_eq!(
            should_show_feedback_connectivity_details(FeedbackCategory::Bug, &diagnostics),
            true
        );
        assert_eq!(
            should_show_feedback_connectivity_details(FeedbackCategory::GoodResult, &diagnostics),
            false
        );
        assert_eq!(
            should_show_feedback_connectivity_details(
                FeedbackCategory::BadResult,
                &FeedbackDiagnostics::default()
            ),
            false
        );
    }

    #[test]
    fn issue_url_available_for_bug_bad_result_safety_check_and_other() {
        let bug_url = issue_url_for_category(
            FeedbackCategory::Bug,
            "thread-1",
            FeedbackAudience::OpenAiEmployee,
        );
        let expected_slack_url = "http://go/codex-feedback-internal".to_string();
        assert_eq!(bug_url.as_deref(), Some(expected_slack_url.as_str()));

        let bad_result_url = issue_url_for_category(
            FeedbackCategory::BadResult,
            "thread-2",
            FeedbackAudience::OpenAiEmployee,
        );
        assert!(bad_result_url.is_some());

        let other_url = issue_url_for_category(
            FeedbackCategory::Other,
            "thread-3",
            FeedbackAudience::OpenAiEmployee,
        );
        assert!(other_url.is_some());

        let safety_check_url = issue_url_for_category(
            FeedbackCategory::SafetyCheck,
            "thread-4",
            FeedbackAudience::OpenAiEmployee,
        );
        assert!(safety_check_url.is_some());

        assert!(
            issue_url_for_category(
                FeedbackCategory::GoodResult,
                "t",
                FeedbackAudience::OpenAiEmployee
            )
            .is_none()
        );
        let bug_url_non_employee =
            issue_url_for_category(FeedbackCategory::Bug, "t", FeedbackAudience::External);
        let expected_external_url = "https://github.com/openai/codex/issues/new?template=3-cli.yml&steps=Uploaded%20thread:%20t";
        assert_eq!(bug_url_non_employee.as_deref(), Some(expected_external_url));
    }

    #[test]
    fn feedback_success_cell_matches_external_bug_copy() {
        let rendered = render_cell(
            &feedback_success_cell(
                FeedbackCategory::Bug,
                /*include_logs*/ true,
                "thread-1",
                /*cloud_feedback_id*/ None,
                FeedbackAudience::External,
            ),
            /*width*/ 120,
        );
        assert_eq!(
            rendered,
            "• Feedback uploaded. Please open an issue using the following URL:\n\n  https://github.com/openai/codex/issues/new?template=3-cli.yml&steps=Uploaded%20thread:%20thread-1\n\n  Or mention your thread ID thread-1 in an existing issue."
        );
    }

    #[test]
    fn feedback_success_cell_matches_employee_bug_copy() {
        let render = |cloud_feedback_id| {
            render_cell(
                &feedback_success_cell(
                    FeedbackCategory::Bug,
                    /*include_logs*/ true,
                    "thread-2",
                    cloud_feedback_id,
                    FeedbackAudience::OpenAiEmployee,
                ),
                /*width*/ 120,
            )
        };
        let rendered = render(/*cloud_feedback_id*/ None);
        insta::assert_snapshot!("feedback_success_employee", rendered);
        let rendered = render(Some("1234567890abcdef1234567890abcdef"));
        insta::assert_snapshot!("feedback_success_employee_cloud", rendered);
    }

    #[test]
    fn feedback_success_cell_matches_good_result_copy() {
        let rendered = render_cell(
            &feedback_success_cell(
                FeedbackCategory::GoodResult,
                /*include_logs*/ false,
                "thread-3",
                /*cloud_feedback_id*/ None,
                FeedbackAudience::External,
            ),
            /*width*/ 120,
        );
        assert_eq!(
            rendered,
            "• Feedback recorded (no logs). Thanks for the feedback!\n\n  Thread ID: thread-3"
        );
    }

    #[test]
    fn feedback_success_cell_uses_issue_links_for_remaining_categories() {
        for category in [
            FeedbackCategory::BadResult,
            FeedbackCategory::SafetyCheck,
            FeedbackCategory::Other,
        ] {
            let rendered = render_cell(
                &feedback_success_cell(
                    category,
                    /*include_logs*/ false,
                    "thread-4",
                    /*cloud_feedback_id*/ None,
                    FeedbackAudience::External,
                ),
                /*width*/ 120,
            );
            assert!(rendered.contains("Please open an issue using the following URL:"));
            assert!(rendered.contains("thread-4"));
        }
    }
}
