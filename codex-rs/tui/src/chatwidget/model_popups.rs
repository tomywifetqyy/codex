//! Model, collaboration, and reasoning popups for `ChatWidget`.
//!
//! These surfaces are tightly related because changing one often redirects
//! into another, especially while Plan mode is active.

use super::session_model_selection::PickerScope;
use super::*;
use crate::bottom_pane::SelectionTab;
use crate::model_catalog::LUNA_RESERVE_MODEL;
use crate::update_versions::ServerVersionNoticeKind;
use crate::update_versions::server_version_notice_kind;
use std::path::Path;

const MODEL_RECENTS_LIMIT: usize = 10;
const MODEL_TAB_RECENTS_ID: &str = "recents";

fn model_group_prefix(model: &str) -> Option<&str> {
    model
        .split_once('/')
        .map(|(prefix, _)| prefix)
        .filter(|prefix| !prefix.is_empty())
}

fn short_model_display_name(display_name: &str) -> Option<String> {
    let (_, rest) = display_name.split_once(" · ")?;
    let trimmed = rest
        .trim()
        .trim_start_matches('【')
        .trim_end_matches('】')
        .trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn model_group_label(prefix: &str) -> String {
    match prefix {
        "auto" => "自动",
        "group" => "路由组",
        "dumate" => "百度搭子 DuMate",
        "minimax-code-global" => "MiniMax 国际",
        "minimax-code" => "MiniMax Code",
        "opencode-zen-free" => "OpenCode 免费",
        "trae-cn" => "Trae 国内",
        "workbuddy" => "WorkBuddy",
        "autoclaw-cn" => "AutoClaw",
        "gemini-web" => "Gemini",
        "quwork" => "QuWork",
        "raccoon" => "Raccoon",
        "loomy" => "Loomy",
        "agy-cli" => "Agy",
        "kiro" => "Kiro",
        "cursor" => "Cursor",
        "grok" => "Grok",
        other => other,
    }
    .to_string()
}

fn read_recent_model_ids(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    value
        .get("models")
        .and_then(|models| models.as_array())
        .map(|models| {
            models
                .iter()
                .filter_map(|model| model.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn record_recent_model_id(path: &Path, model: &str) {
    if model.is_empty() {
        return;
    }
    let mut recents = read_recent_model_ids(path);
    recents.retain(|existing| existing != model);
    recents.insert(0, model.to_string());
    recents.truncate(MODEL_RECENTS_LIMIT);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = serde_json::json!({ "models": recents });
    let _ = std::fs::write(path, body.to_string());
}

const ULTRA_REASONING_CONCURRENCY_WARNING_THRESHOLD: usize = 8;
pub(super) const MODEL_OPTIONS_VIEW_ID: &str = "model-options";
pub(super) const MODEL_LOADING_VIEW_ID: &str = "model-loading";
pub(super) const MODEL_SELECTION_VIEW_ID: &str = "model-selection";
pub(super) const ALL_MODELS_SELECTION_VIEW_ID: &str = "all-models-selection";

impl ChatWidget {
    /// Open a popup to choose a quick auto model. Selecting "All models"
    /// opens the full picker with every available preset.
    pub(crate) fn open_model_popup(&mut self) {
        if !self.is_session_configured() {
            self.add_info_message(
                "启动完成前无法选择模型。".to_string(),
                /*hint*/ None,
            );
            return;
        }

        if let Some(message) = self.model_picker_unavailable() {
            self.add_info_message(message, /*hint*/ None);
            return;
        }

        let presets: Vec<ModelPreset> = match self.model_catalog.try_list_models() {
            Ok(models) => models,
            Err(_) => {
                self.add_info_message(
                    "模型正在更新，请稍后再试 /model。".to_string(),
                    /*hint*/ None,
                );
                return;
            }
        };
        let request_id = uuid::Uuid::new_v4();
        self.model_popup_request_id = Some(request_id);
        if presets.is_empty() {
            self.bottom_pane.show_selection_view(SelectionViewParams {
                view_id: Some(MODEL_LOADING_VIEW_ID),
                title: Some("正在加载模型…".into()),
                ..SelectionViewParams::picker()
            });
        } else {
            self.open_model_popup_with_presets(presets);
        }
        // Show cached choices immediately and update any still-present picker when the reply arrives.
        self.app_event_tx.send(AppEvent::FetchModels { request_id });
    }

    pub(super) fn model_menu_header(&self, title: &str, subtitle: &str) -> Box<dyn Renderable> {
        let title = title.to_string();
        let subtitle = subtitle.to_string();
        let mut header = vec![Line::from(title.bold())];
        if !subtitle.is_empty() {
            header.push(Line::from(subtitle.dim()));
        }
        if let Some(selection) = &self.cloud_picker_selection {
            let effort = selection
                .effort
                .as_ref()
                .map_or_else(|| "server effort".to_string(), Self::reasoning_effort_label);
            header.push(
                format!("Accepted for future turns: {} · {effort}", selection.model)
                    .dim()
                    .into(),
            );
        }
        if let Some(warning) = self.model_menu_warning_line(CODEX_CLI_VERSION) {
            header.push(warning);
        }
        self.model_picker_header(header)
    }

    fn model_picker_header(&self, mut header: Vec<Line<'static>>) -> Box<dyn Renderable> {
        if self.provider_requires_session_selection() {
            if self.model_catalog.provider().is_none() {
                header.push("正在显示服务器的默认模型。".dim().into());
            }
            header.push("更改仅对此会话生效。".dim().into());
        }
        Box::new(Paragraph::new(header).wrap(Wrap { trim: false }))
    }

    pub(super) fn model_menu_warning_line(&self, client: &str) -> Option<Line<'static>> {
        if let Some(base_url) = self.custom_openai_base_url() {
            let warning = format!(
                "警告：OpenAI 基础 URL 已被覆盖为 {base_url}。模型选择可能不受支持或无法正常工作。"
            );
            return Some(Line::from(warning.red()));
        }

        let connection = self.remote_connection.as_ref()?;
        if !connection.is_local_daemon
            || !self.local_settings.tui.show_server_version_notice
            || self.restrict_model_picker_to_luna_reserve()
        {
            return None;
        }
        let server = connection.version.as_deref()?.strip_prefix('v')?;
        if server_version_notice_kind(client, server)? != ServerVersionNoticeKind::Older {
            return None;
        }
        let guidance = if connection.is_managed_daemon
            && self.config.features.enabled(Feature::DaemonUpdates)
        {
            " 如需更新，请查看 /daemon。"
        } else {
            ""
        };
        let notice =
            format!("较旧的服务器 v{server} 列出的模型可能少于 CLI v{client}。{guidance}");
        Some(notice.dim().into())
    }

    fn custom_openai_base_url(&self) -> Option<&str> {
        if !self.config.model_provider.is_openai() {
            return None;
        }

        let base_url = self.config.model_provider.base_url.as_ref()?;
        Self::custom_inference_endpoint(base_url)
    }

    pub(crate) fn custom_inference_endpoint(base_url: &str) -> Option<&str> {
        let trimmed = base_url.trim();
        if trimmed.is_empty() {
            return None;
        }

        let normalized = trimmed.trim_end_matches('/');
        if normalized == DEFAULT_OPENAI_BASE_URL {
            return None;
        }

        Some(trimmed)
    }

    pub(crate) fn open_model_popup_with_presets(&mut self, presets: Vec<ModelPreset>) {
        if self.restrict_model_picker_to_luna_reserve() {
            self.open_luna_reserve_model_popup(presets, MODEL_SELECTION_VIEW_ID);
            return;
        }
        let presets: Vec<ModelPreset> = presets
            .into_iter()
            .filter(|preset| preset.show_in_picker)
            .collect();

        let (current_model, _) = self.selected_model_and_effort();
        let current_label = presets
            .iter()
            .find(|preset| preset.model.as_str() == current_model)
            .map(|preset| preset.display_name.clone())
            .unwrap_or_else(|| self.model_display_name_for(&current_model).to_string());

        let (mut auto_presets, other_presets): (Vec<ModelPreset>, Vec<ModelPreset>) = presets
            .into_iter()
            .partition(|preset| Self::is_auto_model(&preset.model));

        if auto_presets.is_empty() {
            self.open_all_models_popup_with_view_id(other_presets, MODEL_SELECTION_VIEW_ID);
            return;
        }

        auto_presets.sort_by_key(|preset| Self::auto_model_order(&preset.model));
        let mut model_ids: Vec<String> = auto_presets
            .iter()
            .map(|preset| preset.model.clone())
            .collect();
        let mut items: Vec<SelectionItem> = auto_presets
            .into_iter()
            .map(|preset| {
                let description =
                    (!preset.description.is_empty()).then_some(preset.description.clone());
                let model = preset.model.clone();
                let requires_advanced_selection =
                    Self::is_advanced_reasoning_effort(&preset.default_reasoning_effort)
                        || preset
                            .supported_reasoning_efforts
                            .iter()
                            .any(|option| Self::is_advanced_reasoning_effort(&option.effort));
                let actions: Vec<SelectionAction> = if requires_advanced_selection {
                    let preset_for_action = preset.clone();
                    let scoped = self.scope_model_picker_event();
                    vec![Box::new(move |tx| {
                        tx.send(scoped(AppEvent::OpenReasoningPopup {
                            model: preset_for_action.clone(),
                        }));
                    })]
                } else {
                    self.model_selection_actions(
                        model.clone(),
                        Some(preset.default_reasoning_effort.clone()),
                    )
                };
                SelectionItem {
                    name: preset.display_name.clone(),
                    description,
                    is_current: model.as_str() == current_model,
                    secondary_action: if requires_advanced_selection {
                        None
                    } else {
                        self.session_model_shortcut(
                            model.clone(),
                            Some(preset.default_reasoning_effort),
                        )
                    },
                    actions,
                    dismiss_on_select: !requires_advanced_selection,
                    dismiss_parent_on_child_accept: requires_advanced_selection,
                    ..Default::default()
                }
            })
            .collect();

        if !other_presets.is_empty() {
            model_ids.push("所有模型".to_string());
            let scoped = self.scope_model_picker_event();
            let actions: Vec<SelectionAction> = vec![Box::new(move |tx| {
                tx.send(scoped(AppEvent::OpenAllModelsPopup));
            })];

            let is_current = !items.iter().any(|item| item.is_current);
            let description = Some(format!(
                "选择具体的模型和推理级别（当前：{current_label}）"
            ));

            items.push(SelectionItem {
                name: "所有模型".to_string(),
                description,
                is_current,
                actions,
                dismiss_on_select: true,
                ..Default::default()
            });
        }

        let header = self.model_menu_header(
            "选择模型",
            "选择一个快速自动模式，或浏览所有模型。",
        );
        self.show_model_selection_view(
            model_ids,
            SelectionViewParams {
                view_id: Some(MODEL_SELECTION_VIEW_ID),
                items,
                header,
                ..SelectionViewParams::picker()
            },
        );
    }

    pub(super) fn is_auto_model(model: &str) -> bool {
        model.starts_with("codex-auto-")
    }

    fn auto_model_order(model: &str) -> usize {
        match model {
            "codex-auto-fast" => 0,
            "codex-auto-balanced" => 1,
            "codex-auto-thorough" => 2,
            _ => 3,
        }
    }

    pub(crate) fn open_all_models_popup(&mut self) {
        if self.restrict_model_picker_to_luna_reserve() {
            self.open_luna_reserve_model_popup(
                self.model_catalog.try_list_models().unwrap_or_default(),
                ALL_MODELS_SELECTION_VIEW_ID,
            );
            return;
        }
        let presets = self
            .model_catalog
            .try_list_models()
            .unwrap_or_default()
            .into_iter()
            .filter(|preset| preset.show_in_picker && !Self::is_auto_model(&preset.model))
            .collect();
        self.open_all_models_popup_with_view_id(presets, ALL_MODELS_SELECTION_VIEW_ID);
    }

    fn open_all_models_popup_with_view_id(
        &mut self,
        presets: Vec<ModelPreset>,
        view_id: &'static str,
    ) {
        if presets.is_empty() {
            self.bottom_pane.dismiss_view_by_id(view_id);
            self.add_info_message(
                "目前没有更多可用的模型。".to_string(),
                /*hint*/ None,
            );
            return;
        }

        if presets.iter().any(|preset| preset.model.contains('/')) {
            self.open_grouped_models_popup_with_view_id(presets, view_id);
            return;
        }

        let (current_model, _) = self.selected_model_and_effort();
        let items: Vec<SelectionItem> = presets
            .iter()
            .cloned()
            .map(|preset| self.model_picker_item(preset, &current_model))
            .collect();
        let model_ids = presets.iter().map(|preset| preset.model.clone()).collect();

        let header = self.model_menu_header("选择模型与推理强度", "");
        self.show_model_selection_view(
            model_ids,
            SelectionViewParams {
                view_id: Some(view_id),
                items,
                header,
                ..SelectionViewParams::picker()
            },
        );
    }

    fn model_picker_item(&self, preset: ModelPreset, current_model: &str) -> SelectionItem {
        let description = (!preset.description.is_empty()).then_some(preset.description.clone());
        let is_current = preset.model == current_model;
        let direct_effort = match preset.supported_reasoning_efforts.as_slice() {
            [] => Some(preset.default_reasoning_effort.clone()),
            [option] => Some(option.effort.clone()),
            _ => None,
        }
        .filter(|effort| !Self::is_advanced_reasoning_effort(effort));
        let single_supported_effort = direct_effort.is_some();
        let preset_for_action = preset.clone();
        let scoped = self.scope_model_picker_event();
        let actions: Vec<SelectionAction> = vec![Box::new(move |tx| {
            tx.send(scoped(AppEvent::OpenReasoningPopup {
                model: preset_for_action.clone(),
            }));
        })];
        let display_name = if preset.model.contains('/') {
            short_model_display_name(&preset.display_name)
                .unwrap_or_else(|| preset.display_name.clone())
        } else {
            preset.display_name.clone()
        };
        SelectionItem {
            name: display_name,
            description,
            is_current,
            secondary_action: direct_effort.and_then(|effort| {
                self.session_model_shortcut(preset.model.clone(), Some(effort))
            }),
            actions,
            dismiss_on_select: single_supported_effort,
            dismiss_parent_on_child_accept: !single_supported_effort,
            ..Default::default()
        }
    }

    /// dsh-tui 风格的分组模型选择器：顶部按来源分页（最近使用固定在前），
    /// 每页列出该来源的模型。
    fn open_grouped_models_popup_with_view_id(
        &mut self,
        presets: Vec<ModelPreset>,
        view_id: &'static str,
    ) {
        let (current_model, _) = self.selected_model_and_effort();
        let recents_path = self
            .local_settings
            .codex_home
            .join("model-recents.json")
            .to_path_buf();
        let recent_ids: Vec<String> = read_recent_model_ids(&recents_path)
            .into_iter()
            .filter(|id| presets.iter().any(|preset| &preset.model == id))
            .collect();

        let mut grouped: Vec<(String, Vec<ModelPreset>)> = Vec::new();
        for preset in presets {
            let prefix = model_group_prefix(&preset.model)
                .unwrap_or("其他")
                .to_string();
            if let Some((_, group)) = grouped
                .iter_mut()
                .find(|(name, _)| name.as_str() == prefix.as_str())
            {
                group.push(preset);
            } else {
                grouped.push((prefix, vec![preset]));
            }
        }
        grouped.sort_by_key(|(prefix, _)| match prefix.as_str() {
            "auto" => 0,
            "group" => 1,
            _ => 2,
        });

        let mut tabs: Vec<SelectionTab> = Vec::new();
        let mut tab_models: Vec<(String, Vec<String>)> = Vec::new();

        if !recent_ids.is_empty() {
            let mut recent_presets = Vec::new();
            for id in &recent_ids {
                if let Some(preset) = grouped
                    .iter()
                    .flat_map(|(_, models)| models.iter())
                    .find(|preset| &preset.model == id)
                {
                    recent_presets.push(preset.clone());
                }
            }
            if !recent_presets.is_empty() {
                let models = recent_presets
                    .iter()
                    .map(|preset| preset.model.clone())
                    .collect::<Vec<_>>();
                let items = recent_presets
                    .into_iter()
                    .map(|preset| self.model_picker_item(preset, &current_model))
                    .collect::<Vec<_>>();
                tabs.push(SelectionTab {
                    id: MODEL_TAB_RECENTS_ID.to_string(),
                    label: "最近使用".to_string(),
                    header: Box::new(()),
                    items,
                });
                tab_models.push((MODEL_TAB_RECENTS_ID.to_string(), models));
            }
        }

        for (prefix, group_presets) in grouped {
            let tab_id = format!("group:{prefix}");
            let models = group_presets
                .iter()
                .map(|preset| preset.model.clone())
                .collect::<Vec<_>>();
            let items = group_presets
                .into_iter()
                .map(|preset| self.model_picker_item(preset, &current_model))
                .collect::<Vec<_>>();
            let label = format!("{} ({})", model_group_label(&prefix), items.len());
            tabs.push(SelectionTab {
                id: tab_id.clone(),
                label,
                header: Box::new(()),
                items,
            });
            tab_models.push((tab_id, models));
        }

        let existing_tab = self
            .bottom_pane
            .active_tab_id_for_active_view(view_id)
            .and_then(|tab_id| {
                tab_models
                    .iter()
                    .find(|(id, _)| id.as_str() == tab_id)
                    .map(|_| tab_id.to_string())
            });
        let existing_selected = self.bottom_pane.selected_index_for_present_view(view_id);
        let (initial_tab_id, initial_selected_idx) = if let Some(tab_id) = existing_tab {
            let index = tab_models
                .iter()
                .find(|(id, _)| id.as_str() == tab_id.as_str())
                .and_then(|(_, models)| {
                    existing_selected
                        .filter(|idx| *idx < models.len())
                        .or_else(|| (!models.is_empty()).then_some(0))
                })
                .unwrap_or(0);
            (tab_id, index)
        } else {
            let has_recents = tabs
                .first()
                .is_some_and(|tab| tab.id == MODEL_TAB_RECENTS_ID);
            let landing = if has_recents {
                Some(MODEL_TAB_RECENTS_ID.to_string())
            } else {
                tab_models
                    .iter()
                    .find(|(_, models)| models.iter().any(|model| model == &current_model))
                    .map(|(id, _)| id.clone())
            };
            let tab_id = landing.unwrap_or_else(|| tabs[0].id.clone());
            let index = tab_models
                .iter()
                .find(|(id, _)| id.as_str() == tab_id.as_str())
                .and_then(|(_, models)| models.iter().position(|model| model == &current_model))
                .unwrap_or(0);
            (tab_id, index)
        };

        let header = self.model_menu_header("模型", "按 ←/→ 切换分组，↑/↓ 选择模型，Enter 确认。");
        let params = SelectionViewParams {
            view_id: Some(view_id),
            header,
            tabs,
            initial_tab_id: Some(initial_tab_id),
            initial_selected_idx: Some(initial_selected_idx),
            ..SelectionViewParams::picker()
        };
        let is_present = self.bottom_pane.selected_index_for_present_view(view_id).is_some()
            || self
                .bottom_pane
                .active_tab_id_for_active_view(view_id)
                .is_some();
        if is_present {
            self.bottom_pane
                .replace_selection_view_if_present(view_id, params);
        } else {
            self.bottom_pane.show_selection_view(params);
        }
    }

    fn model_selection_actions(
        &self,
        model_for_action: String,
        effort_for_action: Option<ReasoningEffortConfig>,
    ) -> Vec<SelectionAction> {
        let scope = self.picker_scope(&model_for_action, effort_for_action.as_ref());
        if matches!(scope, PickerScope::Session) && model_for_action != LUNA_RESERVE_MODEL {
            return vec![self.select_session_model_action(model_for_action, effort_for_action)];
        }
        let warning = effort_for_action
            .as_ref()
            .and_then(|effort| self.ultra_reasoning_concurrency_warning(effort));
        let thread_id = self.thread_id();
        let sparkle_thread = self.sparkle_thread_for_picker_action(&model_for_action);
        let scoped = self.scope_model_picker_event();
        let recents_path = self
            .local_settings
            .codex_home
            .join("model-recents.json")
            .to_path_buf();
        vec![Box::new(move |tx| {
            record_recent_model_id(&recents_path, &model_for_action);
            if model_for_action == LUNA_RESERVE_MODEL {
                // Reserve is temporary: update the active task without persisting a model default.
                if let Some(thread_id) = thread_id {
                    tx.send(scoped(AppEvent::UpdateLunaReserveReasoning {
                        thread_id,
                        effort: effort_for_action.clone(),
                    }));
                }
            } else if effort_for_action == Some(ReasoningEffortConfig::Ultra) {
                tx.send(scoped(
                    AstraModelPickerAction::ApplyAdvancedReasoning {
                        effort: ReasoningEffortConfig::Ultra,
                    }
                    .into_picker_event(sparkle_thread, model_for_action.clone()),
                ));
            } else if matches!(scope, PickerScope::PlanPrompt) {
                tx.send(scoped(AppEvent::OpenPlanReasoningScopePrompt {
                    model: model_for_action.clone(),
                    effort: effort_for_action.clone(),
                }));
            } else {
                tx.send(scoped(
                    AstraModelPickerAction::ApplyModelSelection {
                        effort: effort_for_action.clone(),
                    }
                    .into_picker_event(sparkle_thread, model_for_action.clone()),
                ));
            }
            if let Some(warning) = warning.clone() {
                tx.send(scoped(AppEvent::InsertHistoryCell(Box::new(
                    history_cell::new_warning_event(warning),
                ))));
            }
        })]
    }

    pub(super) fn should_prompt_plan_mode_reasoning_scope(
        &self,
        selected_model: &str,
        selected_effort: Option<ReasoningEffortConfig>,
    ) -> bool {
        if !self.collaboration_modes_enabled()
            || selected_model == LUNA_RESERVE_MODEL
            || self.active_mode_kind() != ModeKind::Plan
            || selected_model != self.current_model()
        {
            return false;
        }

        // Prompt whenever the selection is not a true no-op for both:
        // 1) the active Plan-mode effective reasoning, and
        // 2) the stored global defaults that would be updated by the fallback path.
        selected_effort != self.effective_reasoning_effort()
            || selected_model != self.current_collaboration_mode.model()
            || selected_effort != self.current_collaboration_mode.reasoning_effort()
    }

    pub(crate) fn open_plan_reasoning_scope_prompt(
        &mut self,
        model: String,
        effort: Option<ReasoningEffortConfig>,
    ) {
        let reasoning_phrase = match effort.as_ref() {
            Some(ReasoningEffortConfig::None) => "无推理".to_string(),
            Some(selected_effort) => {
                format!(
                    "{} reasoning",
                    Self::reasoning_effort_sentence_label(selected_effort)
                )
            }
            None => "所选推理级别".to_string(),
        };
        let plan_only_description = format!("在计划模式下始终使用{reasoning_phrase}");
        let plan_reasoning_source = if let Some(plan_override) =
            self.config.plan_mode_reasoning_effort.as_ref()
        {
            format!(
                "user-chosen Plan override ({})",
                Self::reasoning_effort_sentence_label(plan_override)
            )
        } else if let Some(plan_mask) = collaboration_modes::plan_mask(self.model_catalog.as_ref())
        {
            match plan_mask
                .reasoning_effort
                .as_ref()
                .and_then(|effort| effort.as_ref())
            {
                Some(plan_effort) => format!(
                    "built-in Plan default ({})",
                    Self::reasoning_effort_sentence_label(plan_effort)
                ),
                None => "内置计划默认（无推理）".to_string(),
            }
        } else {
            "内置计划默认".to_string()
        };
        let all_modes_description = format!(
            "设置全局默认推理级别和计划模式覆盖项，替换当前的 {plan_reasoning_source}"
        );
        let subtitle = format!("选择{reasoning_phrase}的应用范围。");
        let warning = effort
            .as_ref()
            .and_then(|effort| self.ultra_reasoning_concurrency_warning(effort));
        let sparkle_thread = self.sparkle_thread_for_picker_action(&model);

        let scoped = self.scope_model_picker_event();
        let plan_only_actions: Vec<SelectionAction> = vec![Box::new({
            let model = model.clone();
            let effort = effort.clone();
            let warning = warning.clone();
            move |tx| {
                tx.send(scoped(
                    AstraModelPickerAction::UpdateModel
                        .into_picker_event(sparkle_thread, model.clone()),
                ));
                tx.send(scoped(AppEvent::UpdatePlanModeReasoningEffort(
                    effort.clone(),
                )));
                tx.send(scoped(AppEvent::PersistPlanModeReasoningEffort(
                    effort.clone(),
                )));
                if let Some(warning) = warning.clone() {
                    tx.send(scoped(AppEvent::InsertHistoryCell(Box::new(
                        history_cell::new_warning_event(warning),
                    ))));
                }
            }
        })];
        let scoped = self.scope_model_picker_event();
        let all_modes_actions: Vec<SelectionAction> = vec![Box::new(move |tx| {
            tx.send(scoped(
                AstraModelPickerAction::UpdateModel
                    .into_picker_event(sparkle_thread, model.clone()),
            ));
            tx.send(scoped(AppEvent::UpdateReasoningEffort(effort.clone())));
            tx.send(scoped(AppEvent::UpdatePlanModeReasoningEffort(
                effort.clone(),
            )));
            tx.send(scoped(AppEvent::PersistPlanModeReasoningEffort(
                effort.clone(),
            )));
            tx.send(scoped(AppEvent::PersistModelSelection {
                model: model.clone(),
                effort: effort.clone(),
            }));
            if let Some(warning) = warning.clone() {
                tx.send(scoped(AppEvent::InsertHistoryCell(Box::new(
                    history_cell::new_warning_event(warning),
                ))));
            }
        })];

        self.bottom_pane.show_selection_view(SelectionViewParams {
            view_id: Some(MODEL_OPTIONS_VIEW_ID),
            title: Some(PLAN_MODE_REASONING_SCOPE_TITLE.to_string()),
            subtitle: Some(subtitle),
            items: vec![
                SelectionItem {
                    name: PLAN_MODE_REASONING_SCOPE_PLAN_ONLY.to_string(),
                    description: Some(plan_only_description),
                    actions: plan_only_actions,
                    dismiss_on_select: true,
                    ..Default::default()
                },
                SelectionItem {
                    name: PLAN_MODE_REASONING_SCOPE_ALL_MODES.to_string(),
                    description: Some(all_modes_description),
                    actions: all_modes_actions,
                    dismiss_on_select: true,
                    ..Default::default()
                },
            ],
            ..SelectionViewParams::picker()
        });
        self.notify(Notification::PlanModePrompt {
            title: PLAN_MODE_REASONING_SCOPE_TITLE.to_string(),
        });
    }

    /// Open a popup to choose the standard reasoning effort for the given model.
    ///
    /// Max and Ultra require an explicit second step so expensive efforts cannot
    /// be selected accidentally while moving through the normal effort scale.
    pub(crate) fn open_reasoning_popup(&mut self, preset: ModelPreset) {
        let default_effort = preset.default_reasoning_effort.clone();
        let supported = &preset.supported_reasoning_efforts;
        let in_plan_mode =
            self.collaboration_modes_enabled() && self.active_mode_kind() == ModeKind::Plan;

        let warn_effort = if supported
            .iter()
            .any(|option| option.effort == ReasoningEffortConfig::XHigh)
        {
            Some(ReasoningEffortConfig::XHigh)
        } else if supported
            .iter()
            .any(|option| option.effort == ReasoningEffortConfig::High)
        {
            Some(ReasoningEffortConfig::High)
        } else {
            None
        };
        let warning_text = warn_effort.as_ref().map(|effort| {
            let effort_label = Self::reasoning_effort_label(effort);
            format!("⚠ {effort_label}推理强度可能会快速消耗 Plus 套餐额度")
        });
        let warn_for_model = preset.model.starts_with("gpt-5.1-codex")
            || preset.model.starts_with("gpt-5.1-codex-max")
            || preset.model.starts_with("gpt-5.2");

        let mut all_choices: Vec<ReasoningEffortConfig> = supported
            .iter()
            .map(|option| option.effort.clone())
            .collect();
        if all_choices.is_empty() {
            all_choices.push(default_effort.clone());
        }
        let (choices, advanced_choices): (Vec<_>, Vec<_>) = all_choices
            .into_iter()
            .partition(|effort| !Self::is_advanced_reasoning_effort(effort));

        if choices.len() == 1 && advanced_choices.is_empty() {
            for action in self.model_selection_actions(preset.model, choices.first().cloned()) {
                action(&self.app_event_tx);
            }
            return;
        }

        let default_choice = choices
            .contains(&default_effort)
            .then(|| default_effort.clone());

        let model_slug = preset.model.to_string();
        let model_label = preset.display_name.clone();
        let (current_model, current_effort) = self.selected_model_and_effort();
        let is_current_model = current_model == preset.model;
        let highlight_choice = if is_current_model {
            if in_plan_mode {
                self.config
                    .plan_mode_reasoning_effort
                    .clone()
                    .or(current_effort)
            } else {
                current_effort
            }
        } else {
            default_choice.clone().or_else(|| choices.first().cloned())
        };
        let selection_choice = highlight_choice.clone().or_else(|| default_choice.clone());
        let initial_selected_idx = choices
            .iter()
            .position(|choice| Some(choice) == selection_choice.as_ref());
        let mut items: Vec<SelectionItem> = Vec::new();
        for choice in choices.iter() {
            let effort = choice.clone();
            let mut effort_label = Self::reasoning_effort_label(&effort);
            if Some(choice) == default_choice.as_ref() {
                effort_label.push_str(" (default)");
            }

            let description = supported
                .iter()
                .find(|option| option.effort == effort)
                .map(|option| option.description.to_string())
                .filter(|text| !text.is_empty());

            let show_warning = warn_for_model && warn_effort.as_ref() == Some(&effort);
            let selected_description = if show_warning {
                warning_text.as_ref().map(|warning_message| {
                    description.as_ref().map_or_else(
                        || warning_message.clone(),
                        |d| format!("{d}\n{warning_message}"),
                    )
                })
            } else {
                None
            };

            let choice_effort = Some(effort);
            let actions = self.model_selection_actions(model_slug.clone(), choice_effort.clone());

            items.push(SelectionItem {
                name: effort_label,
                description,
                selected_description,
                is_current: is_current_model && Some(choice) == highlight_choice.as_ref(),
                secondary_action: self.session_model_shortcut(model_slug.clone(), choice_effort),
                actions,
                dismiss_on_select: true,
                ..Default::default()
            });
        }

        if !advanced_choices.is_empty() {
            let advanced_label = advanced_choices
                .iter()
                .map(Self::reasoning_effort_label)
                .collect::<Vec<_>>()
                .join(" and ");
            let verb = if advanced_choices.len() == 1 {
                "consumes"
            } else {
                "consume"
            };
            let preset_for_action = preset;
            let scoped = self.scope_model_picker_event();
            let actions: Vec<SelectionAction> = vec![Box::new(move |tx| {
                tx.send(scoped(AppEvent::OpenAdvancedReasoningPopup {
                    model: preset_for_action.clone(),
                }));
            })];
            items.push(SelectionItem {
                name: "更多推理选项…".to_string(),
                description: Some(format!("{advanced_label}会{verb}用量上限")),
                is_current: is_current_model
                    && highlight_choice
                        .as_ref()
                        .is_some_and(Self::is_advanced_reasoning_effort),
                actions,
                dismiss_parent_on_child_accept: true,
                ..Default::default()
            });
        }

        let header = self.model_picker_header(vec![Line::from(
            format!("为 {model_label} 选择推理级别").bold(),
        )]);

        self.bottom_pane.show_selection_view(SelectionViewParams {
            view_id: Some(MODEL_OPTIONS_VIEW_ID),
            header,
            items,
            initial_selected_idx,
            ..SelectionViewParams::picker()
        });
    }

    /// Open the explicit Max/Ultra effort picker for the given model.
    pub(crate) fn open_advanced_reasoning_popup(&mut self, preset: ModelPreset) {
        let mut choices = preset
            .supported_reasoning_efforts
            .iter()
            .map(|option| option.effort.clone())
            .filter(Self::is_advanced_reasoning_effort)
            .collect::<Vec<_>>();
        if choices.is_empty()
            && Self::is_advanced_reasoning_effort(&preset.default_reasoning_effort)
        {
            choices.push(preset.default_reasoning_effort.clone());
        }
        choices.sort_by_key(|effort| matches!(effort, ReasoningEffortConfig::Ultra));
        if choices.is_empty() {
            return;
        }

        let model_slug = preset.model.to_string();
        let (current_model, highlight_choice) = self.selected_model_and_effort();
        let is_current_model = current_model == preset.model;
        let mut items = Vec::new();
        for effort in choices {
            let description = match &effort {
                ReasoningEffortConfig::Max => {
                    "适合质量优先于速度的难题 · 用量更高"
                }
                ReasoningEffortConfig::Ultra => {
                    "适合使用多个智能体的高要求任务 · 用量最高"
                }
                _ => unreachable!("高级选项仅限“最大”和“超高”"),
            };
            let actions = self.model_selection_actions(model_slug.clone(), Some(effort.clone()));

            items.push(SelectionItem {
                name: Self::reasoning_effort_label(&effort),
                description: Some(description.to_string()),
                is_current: is_current_model && Some(&effort) == highlight_choice.as_ref(),
                secondary_action: self
                    .session_model_shortcut(model_slug.clone(), Some(effort.clone())),
                actions,
                dismiss_on_select: true,
                ..Default::default()
            });
        }

        let header = self.model_picker_header(vec![
            Line::from("高级推理".bold()),
            Line::from("⚠ 消耗用量上限更快".cyan()),
        ]);
        self.bottom_pane.show_selection_view(SelectionViewParams {
            view_id: Some(MODEL_OPTIONS_VIEW_ID),
            header,
            items,
            ..SelectionViewParams::picker()
        });
    }

    pub(super) fn is_advanced_reasoning_effort(effort: &ReasoningEffortConfig) -> bool {
        matches!(
            effort,
            ReasoningEffortConfig::Max | ReasoningEffortConfig::Ultra
        )
    }

    pub(super) fn reasoning_effort_label(effort: &ReasoningEffortConfig) -> String {
        match effort {
            ReasoningEffortConfig::None => "无".to_string(),
            ReasoningEffortConfig::Minimal => "最小".to_string(),
            ReasoningEffortConfig::Low => "低".to_string(),
            ReasoningEffortConfig::Medium => "中".to_string(),
            ReasoningEffortConfig::High => "高".to_string(),
            ReasoningEffortConfig::XHigh => "极高".to_string(),
            ReasoningEffortConfig::Max => "最大".to_string(),
            ReasoningEffortConfig::Ultra => "超高".to_string(),
            ReasoningEffortConfig::Persistent => "持续".to_string(),
            ReasoningEffortConfig::Custom(value) => value.clone(),
        }
    }

    pub(super) fn reasoning_effort_sentence_label(effort: &ReasoningEffortConfig) -> String {
        match effort {
            ReasoningEffortConfig::Custom(value) => value.clone(),
            effort => Self::reasoning_effort_label(effort).to_lowercase(),
        }
    }

    pub(super) fn ultra_reasoning_concurrency_warning(
        &self,
        effort: &ReasoningEffortConfig,
    ) -> Option<String> {
        if effort != &ReasoningEffortConfig::Ultra {
            return None;
        }

        let max_threads = self
            .config
            .multi_agent_v2
            .max_concurrent_threads_per_session;
        if max_threads < ULTRA_REASONING_CONCURRENCY_WARNING_THRESHOLD {
            return None;
        }

        let max_subagents = max_threads.saturating_sub(1);
        Some(format!(
            "超高推理可能会主动使用多个智能体。此会话配置为 \\\n             {max_threads} 个并发线程、最多 {max_subagents} 个子智能体，可能会 \\\n             快速增加用量。建议将 \\\n             features.multi_agent_v2.max_concurrent_threads_per_session 设为 8 以下。"
        ))
    }
}
