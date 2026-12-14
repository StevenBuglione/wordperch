package wordperch.ui.screens.settings

import wordperch.study.providers.supports
import wordperch.study.providers.supportsDefault
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.produceState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import wordperch.client.AiReadEntry
import wordperch.client.AiConnection
import wordperch.client.AiConnections
import wordperch.client.ApiException
import wordperch.client.CredentialSlot
import wordperch.client.LibraryAccount
import wordperch.study.providers.PersonalAccounts
import wordperch.study.providers.Provider
import wordperch.client.CredentialStatus
import wordperch.client.DisplayDevice
import wordperch.client.FeedbackInput
import wordperch.client.PairingCandidate
import wordperch.client.AgentToken
import wordperch.client.AutomationChange
import wordperch.client.AutomationCreated
import wordperch.client.AutomationDelivery
import wordperch.client.AutomationInput
import wordperch.client.AutomationList
import wordperch.client.AutomationResult
import wordperch.client.AutomationTarget
import wordperch.client.ReaderPlugin
import wordperch.client.AgentTokenCreated
import wordperch.client.ReadingAppCreated
import wordperch.client.ReadingAppPassword
import wordperch.client.ReaderSignIn
import wordperch.client.oidcStartUrl
import wordperch.client.readerSignIn
import wordperch.ui.screens.setup.signInResultMessage
import wordperch.client.unlinkOidc
import wordperch.client.ReaderData
import wordperch.client.ShelfBook
import wordperch.client.WordPerchClient
import wordperch.study.*
import wordperch.study.providers.AccountSample
import wordperch.ui.kit.DraftPrompt
import wordperch.ui.kit.rememberDraftGuard
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpSwitch
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppBuild
import wordperch.ui.screens.AppVersion
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.hasChats
import wordperch.ui.screens.Failed
import wordperch.ui.screens.HomeRow
import wordperch.ui.screens.Load
import wordperch.ui.screens.Loaded
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.afterAMoment
import wordperch.ui.screens.presentOnChange
import wordperch.ui.screens.ToolbarButton
import wordperch.ui.screens.destinations
import wordperch.ui.screens.failure
import wordperch.ui.screens.moveTab
import wordperch.ui.screens.notebook.NotesConnection
import wordperch.ui.screens.notebook.Page
import wordperch.ui.screens.notebook.noteNotSaved
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.screens.reader.LayoutControl
import wordperch.ui.screens.reader.PageLayout
import wordperch.ui.screens.reader.ReaderTypefaces
import wordperch.ui.screens.reader.focusSpeeds
import wordperch.ui.screens.reader.listenRates
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.reader.pageThemes
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.setup.ReadingWay
import wordperch.ui.screens.shortTyping
import wordperch.ui.screens.sizeLabel
import wordperch.ui.screens.study.StudyMotion
import wordperch.ui.tokens.Mode
import kotlin.math.roundToInt
import wordperch.ui.screens.resources.language_device
import wordperch.ui.screens.resources.language_note
import wordperch.ui.screens.resources.language_title
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.decimal
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.admin_address
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.common_loading
import wordperch.ui.screens.resources.common_off
import wordperch.ui.screens.resources.common_on
import wordperch.ui.screens.resources.common_remove
import wordperch.ui.screens.resources.common_save
import wordperch.ui.screens.resources.common_saving
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.notes_accept
import wordperch.ui.screens.resources.options_account_sign_in
import wordperch.ui.screens.resources.options_ai_qr_description
import wordperch.ui.screens.resources.options_consent_not_now
import wordperch.ui.screens.resources.settings_accept_on_phone
import wordperch.ui.screens.resources.settings_account
import wordperch.ui.screens.resources.settings_account_model_changed
import wordperch.ui.screens.resources.settings_account_summary
import wordperch.ui.screens.resources.settings_account_unavailable
import wordperch.ui.screens.resources.settings_accounts_unavailable
import wordperch.ui.screens.resources.settings_activity_unavailable
import wordperch.ui.screens.resources.settings_add
import wordperch.ui.screens.resources.settings_add_agent
import wordperch.ui.screens.resources.settings_add_automation
import wordperch.ui.screens.resources.settings_add_automation_note
import wordperch.ui.screens.resources.settings_add_automation_title
import wordperch.ui.screens.resources.settings_add_finish
import wordperch.ui.screens.resources.settings_add_font
import wordperch.ui.screens.resources.settings_add_key
import wordperch.ui.screens.resources.settings_add_reading_app
import wordperch.ui.screens.resources.settings_add_your_key
import wordperch.ui.screens.resources.settings_added_it
import wordperch.ui.screens.resources.settings_adding
import wordperch.ui.screens.resources.settings_agent_default
import wordperch.ui.screens.resources.settings_agent_limit
import wordperch.ui.screens.resources.settings_agent_name_hint
import wordperch.ui.screens.resources.settings_agents
import wordperch.ui.screens.resources.settings_agents_empty
import wordperch.ui.screens.resources.settings_agents_group_note
import wordperch.ui.screens.resources.settings_agents_mcp_note
import wordperch.ui.screens.resources.settings_agents_note
import wordperch.ui.screens.resources.settings_ago_days
import wordperch.ui.screens.resources.settings_ago_hours
import wordperch.ui.screens.resources.settings_ago_minutes
import wordperch.ui.screens.resources.settings_ago_now
import wordperch.ui.screens.resources.settings_ago_yesterday
import wordperch.ui.screens.resources.settings_ai_accounts_note
import wordperch.ui.screens.resources.settings_ai_accounts_note_device
import wordperch.ui.screens.resources.settings_ai_accounts_note_tv
import wordperch.ui.screens.resources.settings_ai_log
import wordperch.ui.screens.resources.settings_ai_log_empty
import wordperch.ui.screens.resources.settings_ai_log_note
import wordperch.ui.screens.resources.settings_alerts
import wordperch.ui.screens.resources.settings_alerts_blocked
import wordperch.ui.screens.resources.settings_alerts_off_here
import wordperch.ui.screens.resources.settings_alerts_on_here
import wordperch.ui.screens.resources.settings_alerts_toggle
import wordperch.ui.screens.resources.settings_align_justified
import wordperch.ui.screens.resources.settings_align_left
import wordperch.ui.screens.resources.settings_alignment
import wordperch.ui.screens.resources.settings_all_libraries
import wordperch.ui.screens.resources.settings_all_libraries_note
import wordperch.ui.screens.resources.settings_allow_changes
import wordperch.ui.screens.resources.settings_allow_changes_new
import wordperch.ui.screens.resources.settings_allow_changes_note
import wordperch.ui.screens.resources.settings_allowed
import wordperch.ui.screens.resources.settings_always_available
import wordperch.ui.screens.resources.settings_ambient_colors
import wordperch.ui.screens.resources.settings_api_address
import wordperch.ui.screens.resources.settings_api_address_copied
import wordperch.ui.screens.resources.settings_api_address_note
import wordperch.ui.screens.resources.settings_api_address_select
import wordperch.ui.screens.resources.settings_api_key
import wordperch.ui.screens.resources.settings_api_key_added
import wordperch.ui.screens.resources.settings_api_key_can
import wordperch.ui.screens.resources.settings_api_key_copied
import wordperch.ui.screens.resources.settings_api_key_days_30
import wordperch.ui.screens.resources.settings_api_key_days_90
import wordperch.ui.screens.resources.settings_api_key_default_name
import wordperch.ui.screens.resources.settings_api_key_expired
import wordperch.ui.screens.resources.settings_api_key_for
import wordperch.ui.screens.resources.settings_api_key_libraries_note
import wordperch.ui.screens.resources.settings_api_key_limit
import wordperch.ui.screens.resources.settings_api_key_name_hint
import wordperch.ui.screens.resources.settings_api_key_no_expiry
import wordperch.ui.screens.resources.settings_api_key_no_libraries
import wordperch.ui.screens.resources.settings_api_key_no_scopes
import wordperch.ui.screens.resources.settings_api_key_once
import wordperch.ui.screens.resources.settings_api_key_revoked
import wordperch.ui.screens.resources.settings_api_key_select
import wordperch.ui.screens.resources.settings_api_key_year
import wordperch.ui.screens.resources.settings_api_keys
import wordperch.ui.screens.resources.settings_api_keys_empty
import wordperch.ui.screens.resources.settings_api_keys_note
import wordperch.ui.screens.resources.settings_app_theme
import wordperch.ui.screens.resources.settings_approve_computer
import wordperch.ui.screens.resources.settings_arrange_tabs
import wordperch.ui.screens.resources.settings_ask
import wordperch.ui.screens.resources.settings_ask_about_book
import wordperch.ui.screens.resources.settings_ask_about_book_note
import wordperch.ui.screens.resources.settings_ask_beside_resume
import wordperch.ui.screens.resources.settings_ask_history
import wordperch.ui.screens.resources.settings_ask_note
import wordperch.ui.screens.resources.settings_ask_shortcut
import wordperch.ui.screens.resources.settings_ask_spoilers_note
import wordperch.ui.screens.resources.settings_automation_bad_folder
import wordperch.ui.screens.resources.settings_automation_bad_other
import wordperch.ui.screens.resources.settings_automation_bad_url
import wordperch.ui.screens.resources.settings_automation_limit
import wordperch.ui.screens.resources.settings_automation_name_hint
import wordperch.ui.screens.resources.settings_automation_waiting
import wordperch.ui.screens.resources.settings_automations
import wordperch.ui.screens.resources.settings_automations_empty
import wordperch.ui.screens.resources.settings_automations_group_note
import wordperch.ui.screens.resources.settings_automations_note
import wordperch.ui.screens.resources.settings_available_tv
import wordperch.ui.screens.resources.settings_available_tv_note
import wordperch.ui.screens.resources.settings_back_to_explanation
import wordperch.ui.screens.resources.settings_before_stats
import wordperch.ui.screens.resources.settings_bold
import wordperch.ui.screens.resources.settings_bold_text
import wordperch.ui.screens.resources.settings_bold_text_note
import wordperch.ui.screens.resources.settings_books
import wordperch.ui.screens.resources.settings_books_a_year
import wordperch.ui.screens.resources.settings_books_note
import wordperch.ui.screens.resources.settings_books_this_year
import wordperch.ui.screens.resources.settings_books_title
import wordperch.ui.screens.resources.settings_brief
import wordperch.ui.screens.resources.settings_by_feature
import wordperch.ui.screens.resources.settings_by_feature_note
import wordperch.ui.screens.resources.settings_calendar
import wordperch.ui.screens.resources.settings_cancel_request
import wordperch.ui.screens.resources.settings_caption_approve
import wordperch.ui.screens.resources.settings_caption_cancelled
import wordperch.ui.screens.resources.settings_caption_check_code
import wordperch.ui.screens.resources.settings_caption_claimed
import wordperch.ui.screens.resources.settings_caption_completed
import wordperch.ui.screens.resources.settings_caption_declined
import wordperch.ui.screens.resources.settings_caption_offline
import wordperch.ui.screens.resources.settings_caption_other
import wordperch.ui.screens.resources.settings_caption_review
import wordperch.ui.screens.resources.settings_caption_sent
import wordperch.ui.screens.resources.settings_caption_simulate
import wordperch.ui.screens.resources.settings_caption_simulated
import wordperch.ui.screens.resources.settings_caption_waiting
import wordperch.ui.screens.resources.settings_catalog_address
import wordperch.ui.screens.resources.settings_catalog_address_note
import wordperch.ui.screens.resources.settings_change
import wordperch.ui.screens.resources.settings_change_finish
import wordperch.ui.screens.resources.settings_change_server_body
import wordperch.ui.screens.resources.settings_change_server_title
import wordperch.ui.screens.resources.settings_changed_elsewhere
import wordperch.ui.screens.resources.settings_changes_count
import wordperch.ui.screens.resources.settings_chatgpt_connected
import wordperch.ui.screens.resources.settings_chatgpt_connected_note
import wordperch.ui.screens.resources.settings_chatgpt_plan
import wordperch.ui.screens.resources.settings_chatgpt_plan_note
import wordperch.ui.screens.resources.settings_chatgpt_plan_unconfirmed
import wordperch.ui.screens.resources.settings_chatgpt_sample_note
import wordperch.ui.screens.resources.settings_check_again
import wordperch.ui.screens.resources.settings_check_connection
import wordperch.ui.screens.resources.settings_check_failed
import wordperch.ui.screens.resources.settings_check_failed_later
import wordperch.ui.screens.resources.settings_check_screens
import wordperch.ui.screens.resources.settings_check_screens_fixture
import wordperch.ui.screens.resources.settings_check_screens_highlight
import wordperch.ui.screens.resources.settings_check_screens_lab
import wordperch.ui.screens.resources.settings_check_screens_other
import wordperch.ui.screens.resources.settings_checking
import wordperch.ui.screens.resources.settings_checking_font
import wordperch.ui.screens.resources.settings_checking_tvs
import wordperch.ui.screens.resources.settings_choice_save_failed
import wordperch.ui.screens.resources.settings_choose_model
import wordperch.ui.screens.resources.settings_choose_model_each
import wordperch.ui.screens.resources.settings_clear
import wordperch.ui.screens.resources.settings_clear_ask_history
import wordperch.ui.screens.resources.settings_clear_ask_history_body
import wordperch.ui.screens.resources.settings_clear_ask_history_title
import wordperch.ui.screens.resources.settings_clear_note
import wordperch.ui.screens.resources.settings_compact_controls
import wordperch.ui.screens.resources.settings_compact_list
import wordperch.ui.screens.resources.settings_computer_name
import wordperch.ui.screens.resources.settings_computer_offline
import wordperch.ui.screens.resources.settings_confirm
import wordperch.ui.screens.resources.settings_connect
import wordperch.ui.screens.resources.settings_connect_tv
import wordperch.ui.screens.resources.settings_connected_to
import wordperch.ui.screens.resources.settings_connection
import wordperch.ui.screens.resources.settings_consent_limits
import wordperch.ui.screens.resources.settings_consent_none
import wordperch.ui.screens.resources.settings_consent_set_limit
import wordperch.ui.screens.resources.settings_consent_withdrawn
import wordperch.ui.screens.resources.settings_copied_address
import wordperch.ui.screens.resources.settings_copied_password
import wordperch.ui.screens.resources.settings_copied_token
import wordperch.ui.screens.resources.settings_copied_username
import wordperch.ui.screens.resources.settings_copy
import wordperch.ui.screens.resources.settings_cost_unknown
import wordperch.ui.screens.resources.settings_cost_unknown_note
import wordperch.ui.screens.resources.settings_counting_next
import wordperch.ui.screens.resources.settings_counting_since
import wordperch.ui.screens.resources.settings_credential_expired
import wordperch.ui.screens.resources.settings_credential_expired_note
import wordperch.ui.screens.resources.settings_credential_linked
import wordperch.ui.screens.resources.settings_credential_rejected
import wordperch.ui.screens.resources.settings_credential_relink
import wordperch.ui.screens.resources.settings_credential_summary
import wordperch.ui.screens.resources.settings_date
import wordperch.ui.screens.resources.settings_date_invalid
import wordperch.ui.screens.resources.settings_date_note
import wordperch.ui.screens.resources.settings_decline
import wordperch.ui.screens.resources.settings_declined_computer
import wordperch.ui.screens.resources.settings_default
import wordperch.ui.screens.resources.settings_default_model
import wordperch.ui.screens.resources.settings_delete
import wordperch.ui.screens.resources.settings_delete_automation
import wordperch.ui.screens.resources.settings_delete_automation_body
import wordperch.ui.screens.resources.settings_delete_named_title
import wordperch.ui.screens.resources.settings_delete_profile
import wordperch.ui.screens.resources.settings_delete_profile_body
import wordperch.ui.screens.resources.settings_delete_profile_note
import wordperch.ui.screens.resources.settings_delete_profile_title
import wordperch.ui.screens.resources.settings_demo_offline
import wordperch.ui.screens.resources.settings_demo_online
import wordperch.ui.screens.resources.settings_detail
import wordperch.ui.screens.resources.settings_detail_note
import wordperch.ui.screens.resources.settings_details
import wordperch.ui.screens.resources.settings_device_browser
import wordperch.ui.screens.resources.settings_device_phone
import wordperch.ui.screens.resources.settings_device_tablet
import wordperch.ui.screens.resources.settings_device_tv
import wordperch.ui.screens.resources.settings_discard_message
import wordperch.ui.screens.resources.settings_disconnect
import wordperch.ui.screens.resources.settings_disconnect_body
import wordperch.ui.screens.resources.settings_disconnect_computer_pending
import wordperch.ui.screens.resources.settings_disconnect_computer_title
import wordperch.ui.screens.resources.settings_disconnect_named
import wordperch.ui.screens.resources.settings_disconnect_title
import wordperch.ui.screens.resources.settings_disconnect_trial
import wordperch.ui.screens.resources.settings_disconnect_trial_plan
import wordperch.ui.screens.resources.settings_disconnect_unconfirmed
import wordperch.ui.screens.resources.settings_display
import wordperch.ui.screens.resources.settings_display_note
import wordperch.ui.screens.resources.settings_downloads
import wordperch.ui.screens.resources.settings_downloads_count
import wordperch.ui.screens.resources.settings_downloads_latest
import wordperch.ui.screens.resources.settings_downloads_none_note
import wordperch.ui.screens.resources.settings_downloads_note
import wordperch.ui.screens.resources.settings_downloads_removed
import wordperch.ui.screens.resources.settings_downloads_used
import wordperch.ui.screens.resources.settings_downloads_used_none
import wordperch.ui.screens.resources.settings_ended
import wordperch.ui.screens.resources.settings_enter_code
import wordperch.ui.screens.resources.settings_enter_code_note
import wordperch.ui.screens.resources.settings_entered_it
import wordperch.ui.screens.resources.settings_event_added
import wordperch.ui.screens.resources.settings_event_chapters
import wordperch.ui.screens.resources.settings_event_finished
import wordperch.ui.screens.resources.settings_event_quizzes
import wordperch.ui.screens.resources.settings_expires
import wordperch.ui.screens.resources.settings_explain_passage
import wordperch.ui.screens.resources.settings_explain_sample
import wordperch.ui.screens.resources.settings_explanation
import wordperch.ui.screens.resources.settings_explore
import wordperch.ui.screens.resources.settings_export
import wordperch.ui.screens.resources.settings_export_data
import wordperch.ui.screens.resources.settings_export_data_note
import wordperch.ui.screens.resources.settings_export_downloading
import wordperch.ui.screens.resources.settings_export_everything
import wordperch.ui.screens.resources.settings_export_everything_note
import wordperch.ui.screens.resources.settings_export_or_delete
import wordperch.ui.screens.resources.settings_export_or_delete_tv
import wordperch.ui.screens.resources.settings_favorites
import wordperch.ui.screens.resources.settings_favorites_note
import wordperch.ui.screens.resources.settings_feature_alerts
import wordperch.ui.screens.resources.settings_feature_alerts_note
import wordperch.ui.screens.resources.settings_feature_ask
import wordperch.ui.screens.resources.settings_feature_before
import wordperch.ui.screens.resources.settings_feature_before_note
import wordperch.ui.screens.resources.settings_feature_data
import wordperch.ui.screens.resources.settings_feature_data_note
import wordperch.ui.screens.resources.settings_feature_define
import wordperch.ui.screens.resources.settings_feature_define_note
import wordperch.ui.screens.resources.settings_feature_did_you_mean
import wordperch.ui.screens.resources.settings_feature_did_you_mean_note
import wordperch.ui.screens.resources.settings_feature_focus
import wordperch.ui.screens.resources.settings_feature_guide
import wordperch.ui.screens.resources.settings_feature_guide_note
import wordperch.ui.screens.resources.settings_feature_keep
import wordperch.ui.screens.resources.settings_feature_keep_note
import wordperch.ui.screens.resources.settings_feature_listen
import wordperch.ui.screens.resources.settings_feature_lists
import wordperch.ui.screens.resources.settings_feature_lists_note
import wordperch.ui.screens.resources.settings_feature_notebook
import wordperch.ui.screens.resources.settings_feature_notebook_note
import wordperch.ui.screens.resources.settings_feature_own_server
import wordperch.ui.screens.resources.settings_feature_own_server_note
import wordperch.ui.screens.resources.settings_feature_search
import wordperch.ui.screens.resources.settings_feature_tv
import wordperch.ui.screens.resources.settings_feature_tv_note
import wordperch.ui.screens.resources.settings_feature_up_next
import wordperch.ui.screens.resources.settings_feature_up_next_note
import wordperch.ui.screens.resources.settings_feature_xray
import wordperch.ui.screens.resources.settings_features
import wordperch.ui.screens.resources.settings_features_list
import wordperch.ui.screens.resources.settings_features_note_add
import wordperch.ui.screens.resources.settings_features_note_ready
import wordperch.ui.screens.resources.settings_feedback
import wordperch.ui.screens.resources.settings_feedback_details
import wordperch.ui.screens.resources.settings_feedback_details_note
import wordperch.ui.screens.resources.settings_feedback_idea
import wordperch.ui.screens.resources.settings_feedback_idea_hint
import wordperch.ui.screens.resources.settings_feedback_problem
import wordperch.ui.screens.resources.settings_feedback_problem_hint
import wordperch.ui.screens.resources.settings_feedback_sent
import wordperch.ui.screens.resources.settings_files
import wordperch.ui.screens.resources.settings_find_free_models
import wordperch.ui.screens.resources.settings_find_started_book
import wordperch.ui.screens.resources.settings_find_tv
import wordperch.ui.screens.resources.settings_finding_started
import wordperch.ui.screens.resources.settings_finish_exists
import wordperch.ui.screens.resources.settings_finish_failed
import wordperch.ui.screens.resources.settings_finish_invalid
import wordperch.ui.screens.resources.settings_finish_no_book
import wordperch.ui.screens.resources.settings_finished
import wordperch.ui.screens.resources.settings_finished_note
import wordperch.ui.screens.resources.settings_focus
import wordperch.ui.screens.resources.settings_focus_listen
import wordperch.ui.screens.resources.settings_focus_note
import wordperch.ui.screens.resources.settings_focus_pause
import wordperch.ui.screens.resources.settings_focus_pause_note
import wordperch.ui.screens.resources.settings_focus_ring
import wordperch.ui.screens.resources.settings_focus_ring_note
import wordperch.ui.screens.resources.settings_folder_hint
import wordperch.ui.screens.resources.settings_follow_voice
import wordperch.ui.screens.resources.settings_follow_voice_note
import wordperch.ui.screens.resources.settings_font_added
import wordperch.ui.screens.resources.settings_font_bad_name
import wordperch.ui.screens.resources.settings_font_collection
import wordperch.ui.screens.resources.settings_font_failed
import wordperch.ui.screens.resources.settings_font_limit
import wordperch.ui.screens.resources.settings_font_not_found
import wordperch.ui.screens.resources.settings_font_room
import wordperch.ui.screens.resources.settings_font_room_value
import wordperch.ui.screens.resources.settings_font_sample
import wordperch.ui.screens.resources.settings_font_sample_han
import wordperch.ui.screens.resources.settings_font_style_italic
import wordperch.ui.screens.resources.settings_font_styles
import wordperch.ui.screens.resources.settings_font_too_large
import wordperch.ui.screens.resources.settings_font_unreadable
import wordperch.ui.screens.resources.settings_fonts
import wordperch.ui.screens.resources.settings_fonts_add_note
import wordperch.ui.screens.resources.settings_fonts_elsewhere_device
import wordperch.ui.screens.resources.settings_fonts_elsewhere_tv
import wordperch.ui.screens.resources.settings_fonts_none
import wordperch.ui.screens.resources.settings_fonts_note
import wordperch.ui.screens.resources.settings_forget
import wordperch.ui.screens.resources.settings_forget_body
import wordperch.ui.screens.resources.settings_forget_book
import wordperch.ui.screens.resources.settings_forget_book_note
import wordperch.ui.screens.resources.settings_forget_intro
import wordperch.ui.screens.resources.settings_forget_title
import wordperch.ui.screens.resources.settings_free_model
import wordperch.ui.screens.resources.settings_free_model_hint
import wordperch.ui.screens.resources.settings_free_model_intro
import wordperch.ui.screens.resources.settings_free_model_invalid
import wordperch.ui.screens.resources.settings_free_models
import wordperch.ui.screens.resources.settings_free_models_only
import wordperch.ui.screens.resources.settings_free_only_off_note
import wordperch.ui.screens.resources.settings_free_only_on_note
import wordperch.ui.screens.resources.settings_free_terms
import wordperch.ui.screens.resources.settings_free_terms_accepted
import wordperch.ui.screens.resources.settings_free_terms_accepted_ago
import wordperch.ui.screens.resources.settings_free_terms_accepted_phone
import wordperch.ui.screens.resources.settings_free_terms_declined
import wordperch.ui.screens.resources.settings_free_terms_not_accepted
import wordperch.ui.screens.resources.settings_free_terms_row
import wordperch.ui.screens.resources.settings_free_terms_save_failed
import wordperch.ui.screens.resources.settings_free_terms_scan
import wordperch.ui.screens.resources.settings_free_terms_title
import wordperch.ui.screens.resources.settings_free_terms_until
import wordperch.ui.screens.resources.settings_free_terms_withdrawn
import wordperch.ui.screens.resources.settings_from_plugin
import wordperch.ui.screens.resources.settings_full
import wordperch.ui.screens.resources.settings_gestures
import wordperch.ui.screens.resources.settings_get_key
import wordperch.ui.screens.resources.settings_get_key_note
import wordperch.ui.screens.resources.settings_getting_started
import wordperch.ui.screens.resources.settings_getting_started_note
import wordperch.ui.screens.resources.settings_goal_books
import wordperch.ui.screens.resources.settings_goal_minutes
import wordperch.ui.screens.resources.settings_goal_not_saved
import wordperch.ui.screens.resources.settings_goal_unit_books
import wordperch.ui.screens.resources.settings_goal_unit_minutes
import wordperch.ui.screens.resources.settings_goals
import wordperch.ui.screens.resources.settings_goals_changed
import wordperch.ui.screens.resources.settings_goals_note
import wordperch.ui.screens.resources.settings_goals_tv
import wordperch.ui.screens.resources.settings_got_it
import wordperch.ui.screens.resources.settings_help
import wordperch.ui.screens.resources.settings_help_about
import wordperch.ui.screens.resources.settings_help_back_menu
import wordperch.ui.screens.resources.settings_help_close
import wordperch.ui.screens.resources.settings_help_drag_bar
import wordperch.ui.screens.resources.settings_help_drag_bar_note
import wordperch.ui.screens.resources.settings_help_escape
import wordperch.ui.screens.resources.settings_help_find_key
import wordperch.ui.screens.resources.settings_help_find_key_note
import wordperch.ui.screens.resources.settings_help_hold_paragraph
import wordperch.ui.screens.resources.settings_help_hold_paragraph_note
import wordperch.ui.screens.resources.settings_help_hold_passage
import wordperch.ui.screens.resources.settings_help_hold_passage_note
import wordperch.ui.screens.resources.settings_help_left_right
import wordperch.ui.screens.resources.settings_help_left_right_note
import wordperch.ui.screens.resources.settings_help_play_pause
import wordperch.ui.screens.resources.settings_help_play_pause_note
import wordperch.ui.screens.resources.settings_help_select
import wordperch.ui.screens.resources.settings_help_select_note
import wordperch.ui.screens.resources.settings_help_space
import wordperch.ui.screens.resources.settings_help_space_note
import wordperch.ui.screens.resources.settings_help_swipe_down
import wordperch.ui.screens.resources.settings_help_swipe_down_note
import wordperch.ui.screens.resources.settings_help_tab
import wordperch.ui.screens.resources.settings_help_tab_note
import wordperch.ui.screens.resources.settings_help_tap_display
import wordperch.ui.screens.resources.settings_help_tap_display_note
import wordperch.ui.screens.resources.settings_help_tap_page
import wordperch.ui.screens.resources.settings_help_tap_page_note
import wordperch.ui.screens.resources.settings_hide
import wordperch.ui.screens.resources.settings_hide_missing_volumes
import wordperch.ui.screens.resources.settings_hide_missing_volumes_note
import wordperch.ui.screens.resources.settings_high_contrast
import wordperch.ui.screens.resources.settings_highlights
import wordperch.ui.screens.resources.settings_hold_alerts
import wordperch.ui.screens.resources.settings_hold_alerts_note
import wordperch.ui.screens.resources.settings_home
import wordperch.ui.screens.resources.settings_home_rows_note_device
import wordperch.ui.screens.resources.settings_home_rows_note_tv
import wordperch.ui.screens.resources.settings_hyphenation
import wordperch.ui.screens.resources.settings_hyphenation_note
import wordperch.ui.screens.resources.settings_import
import wordperch.ui.screens.resources.settings_import_already_here
import wordperch.ui.screens.resources.settings_import_bookmarks
import wordperch.ui.screens.resources.settings_import_chapters
import wordperch.ui.screens.resources.settings_import_export
import wordperch.ui.screens.resources.settings_import_finishes
import wordperch.ui.screens.resources.settings_import_goals
import wordperch.ui.screens.resources.settings_import_invalid
import wordperch.ui.screens.resources.settings_import_marks
import wordperch.ui.screens.resources.settings_import_missing_books
import wordperch.ui.screens.resources.settings_import_note
import wordperch.ui.screens.resources.settings_import_notes
import wordperch.ui.screens.resources.settings_import_nothing
import wordperch.ui.screens.resources.settings_import_places
import wordperch.ui.screens.resources.settings_import_put_back
import wordperch.ui.screens.resources.settings_import_reading_time
import wordperch.ui.screens.resources.settings_import_shelves
import wordperch.ui.screens.resources.settings_import_unplaced
import wordperch.ui.screens.resources.settings_import_web_note
import wordperch.ui.screens.resources.settings_importing
import wordperch.ui.screens.resources.settings_in_progress
import wordperch.ui.screens.resources.settings_in_web_app
import wordperch.ui.screens.resources.settings_inbox
import wordperch.ui.screens.resources.settings_inbox_new
import wordperch.ui.screens.resources.settings_increase_contrast
import wordperch.ui.screens.resources.settings_increase_contrast_note
import wordperch.ui.screens.resources.settings_intelligence_conflict
import wordperch.ui.screens.resources.settings_intelligence_save_failed
import wordperch.ui.screens.resources.settings_intelligence_summary
import wordperch.ui.screens.resources.settings_job_failed_note
import wordperch.ui.screens.resources.settings_kavita_auth_key
import wordperch.ui.screens.resources.settings_keep_30
import wordperch.ui.screens.resources.settings_keep_7
import wordperch.ui.screens.resources.settings_keep_90
import wordperch.ui.screens.resources.settings_keep_ask_history
import wordperch.ui.screens.resources.settings_keep_forever
import wordperch.ui.screens.resources.settings_keep_writing
import wordperch.ui.screens.resources.settings_keep_year
import wordperch.ui.screens.resources.settings_key
import wordperch.ui.screens.resources.settings_key_check_unavailable
import wordperch.ui.screens.resources.settings_key_checked_unused
import wordperch.ui.screens.resources.settings_key_checked_used
import wordperch.ui.screens.resources.settings_key_connected
import wordperch.ui.screens.resources.settings_key_load_failed
import wordperch.ui.screens.resources.settings_key_not_added
import wordperch.ui.screens.resources.settings_key_owner_off
import wordperch.ui.screens.resources.settings_key_rejected
import wordperch.ui.screens.resources.settings_keyboard_shortcuts
import wordperch.ui.screens.resources.settings_larger_text
import wordperch.ui.screens.resources.settings_last_24_hours
import wordperch.ui.screens.resources.settings_last_30_days
import wordperch.ui.screens.resources.settings_last_used
import wordperch.ui.screens.resources.settings_last_used_lower
import wordperch.ui.screens.resources.settings_last_used_title
import wordperch.ui.screens.resources.settings_libraries
import wordperch.ui.screens.resources.settings_library
import wordperch.ui.screens.resources.settings_library_gone
import wordperch.ui.screens.resources.settings_library_key_note
import wordperch.ui.screens.resources.settings_library_link_note
import wordperch.ui.screens.resources.settings_library_linked
import wordperch.ui.screens.resources.settings_library_linked_as
import wordperch.ui.screens.resources.settings_library_linked_done
import wordperch.ui.screens.resources.settings_library_no_answer
import wordperch.ui.screens.resources.settings_library_not_allowed
import wordperch.ui.screens.resources.settings_library_rejected
import wordperch.ui.screens.resources.settings_library_relink_note
import wordperch.ui.screens.resources.settings_limits_saved
import wordperch.ui.screens.resources.settings_link
import wordperch.ui.screens.resources.settings_link_again
import wordperch.ui.screens.resources.settings_link_computer
import wordperch.ui.screens.resources.settings_link_computer_note
import wordperch.ui.screens.resources.settings_link_expired
import wordperch.ui.screens.resources.settings_link_library
import wordperch.ui.screens.resources.settings_link_library_intro
import wordperch.ui.screens.resources.settings_link_unavailable
import wordperch.ui.screens.resources.settings_links_refresh_failed
import wordperch.ui.screens.resources.settings_list_and
import wordperch.ui.screens.resources.settings_listen
import wordperch.ui.screens.resources.settings_listen_note
import wordperch.ui.screens.resources.settings_listen_note_ask
import wordperch.ui.screens.resources.settings_loading_plain
import wordperch.ui.screens.resources.settings_loading_typeface
import wordperch.ui.screens.resources.settings_make_a_key
import wordperch.ui.screens.resources.settings_make_key
import wordperch.ui.screens.resources.settings_make_password
import wordperch.ui.screens.resources.settings_make_token
import wordperch.ui.screens.resources.settings_manage_access
import wordperch.ui.screens.resources.settings_manage_elsewhere
import wordperch.ui.screens.resources.settings_manage_usage
import wordperch.ui.screens.resources.settings_match_code
import wordperch.ui.screens.resources.settings_may_run
import wordperch.ui.screens.resources.settings_may_run_needs_sign_in
import wordperch.ui.screens.resources.settings_may_run_not_connected
import wordperch.ui.screens.resources.settings_may_run_note
import wordperch.ui.screens.resources.settings_may_run_title
import wordperch.ui.screens.resources.settings_mcp_address
import wordperch.ui.screens.resources.settings_mic_ready
import wordperch.ui.screens.resources.settings_minutes_a_day
import wordperch.ui.screens.resources.settings_minutes_today
import wordperch.ui.screens.resources.settings_mode_dark
import wordperch.ui.screens.resources.settings_mode_paper
import wordperch.ui.screens.resources.settings_model
import wordperch.ui.screens.resources.settings_model_overrides
import wordperch.ui.screens.resources.settings_model_overrides_note
import wordperch.ui.screens.resources.settings_model_preferences
import wordperch.ui.screens.resources.settings_models_offline
import wordperch.ui.screens.resources.settings_models_restricted
import wordperch.ui.screens.resources.settings_models_unavailable
import wordperch.ui.screens.resources.settings_models_unavailable_note
import wordperch.ui.screens.resources.settings_models_unconfigured
import wordperch.ui.screens.resources.settings_move_tab_left
import wordperch.ui.screens.resources.settings_move_tab_right
import wordperch.ui.screens.resources.settings_name
import wordperch.ui.screens.resources.settings_navigation
import wordperch.ui.screens.resources.settings_no_alerts_note
import wordperch.ui.screens.resources.settings_no_changes
import wordperch.ui.screens.resources.settings_no_downloads
import wordperch.ui.screens.resources.settings_no_fonts
import wordperch.ui.screens.resources.settings_no_goal
import wordperch.ui.screens.resources.settings_no_longer_offered
import wordperch.ui.screens.resources.settings_no_matching_books
import wordperch.ui.screens.resources.settings_no_recent_requests
import wordperch.ui.screens.resources.settings_no_rows
import wordperch.ui.screens.resources.settings_no_speech_input
import wordperch.ui.screens.resources.settings_no_started_books
import wordperch.ui.screens.resources.settings_no_tvs
import wordperch.ui.screens.resources.settings_no_tvs_note
import wordperch.ui.screens.resources.settings_no_verified_response
import wordperch.ui.screens.resources.settings_none_available
import wordperch.ui.screens.resources.settings_none_available_note
import wordperch.ui.screens.resources.settings_none_books
import wordperch.ui.screens.resources.settings_none_downloads
import wordperch.ui.screens.resources.settings_none_offered
import wordperch.ui.screens.resources.settings_none_yet
import wordperch.ui.screens.resources.settings_not_connected
import wordperch.ui.screens.resources.settings_not_linked
import wordperch.ui.screens.resources.settings_not_measured
import wordperch.ui.screens.resources.settings_not_offered
import wordperch.ui.screens.resources.settings_not_offered_title
import wordperch.ui.screens.resources.settings_not_set
import wordperch.ui.screens.resources.settings_not_used_yet
import wordperch.ui.screens.resources.settings_not_used_yet_lower
import wordperch.ui.screens.resources.settings_not_yet
import wordperch.ui.screens.resources.settings_notes
import wordperch.ui.screens.resources.settings_notes_count
import wordperch.ui.screens.resources.settings_notes_highlights
import wordperch.ui.screens.resources.settings_nothing_running
import wordperch.ui.screens.resources.settings_nothing_sent
import wordperch.ui.screens.resources.settings_nothing_yet
import wordperch.ui.screens.resources.settings_offline
import wordperch.ui.screens.resources.settings_oidc_linked
import wordperch.ui.screens.resources.settings_oidc_not_linked
import wordperch.ui.screens.resources.settings_oidc_note
import wordperch.ui.screens.resources.settings_on_all_devices
import wordperch.ui.screens.resources.settings_on_device_status
import wordperch.ui.screens.resources.settings_on_named_device
import wordperch.ui.screens.resources.settings_on_server
import wordperch.ui.screens.resources.settings_on_this_device
import wordperch.ui.screens.resources.settings_on_this_server
import wordperch.ui.screens.resources.settings_on_this_tv
import wordperch.ui.screens.resources.settings_on_your_phone
import wordperch.ui.screens.resources.settings_on_your_server
import wordperch.ui.screens.resources.settings_opds_catalog
import wordperch.ui.screens.resources.settings_open_chatgpt_usage
import wordperch.ui.screens.resources.settings_open_connector_retry
import wordperch.ui.screens.resources.settings_open_inbox
import wordperch.ui.screens.resources.settings_open_named
import wordperch.ui.screens.resources.settings_open_notebook
import wordperch.ui.screens.resources.settings_open_on
import wordperch.ui.screens.resources.settings_opencode_keys_note
import wordperch.ui.screens.resources.settings_opencode_not_ready
import wordperch.ui.screens.resources.settings_opencode_note
import wordperch.ui.screens.resources.settings_opencode_note_tv
import wordperch.ui.screens.resources.settings_opencode_off
import wordperch.ui.screens.resources.settings_account_withdrawn
import wordperch.ui.screens.resources.settings_access_key
import wordperch.ui.screens.resources.settings_other_apps
import wordperch.ui.screens.resources.settings_other_apps_note
import wordperch.ui.screens.resources.settings_outcome_unknown
import wordperch.ui.screens.resources.settings_outcome_unknown_note
import wordperch.ui.screens.resources.settings_owner_turned_off
import wordperch.ui.screens.resources.settings_pace
import wordperch.ui.screens.resources.settings_page
import wordperch.ui.screens.resources.settings_page_note
import wordperch.ui.screens.resources.settings_pair
import wordperch.ui.screens.resources.settings_pair_again
import wordperch.ui.screens.resources.settings_pair_code_hint
import wordperch.ui.screens.resources.settings_pair_intro
import wordperch.ui.screens.resources.settings_pair_not_found
import wordperch.ui.screens.resources.settings_pair_question
import wordperch.ui.screens.resources.settings_paired_computer_sample
import wordperch.ui.screens.resources.settings_paired_computer_trial
import wordperch.ui.screens.resources.settings_paired_done
import wordperch.ui.screens.resources.settings_paired_tv_note
import wordperch.ui.screens.resources.settings_paired_tvs
import wordperch.ui.screens.resources.settings_password
import wordperch.ui.screens.resources.settings_password_for
import wordperch.ui.screens.resources.settings_password_once
import wordperch.ui.screens.resources.settings_paused
import wordperch.ui.screens.resources.settings_paused_note
import wordperch.ui.screens.resources.settings_permissions
import wordperch.ui.screens.resources.settings_permissions_note
import wordperch.ui.screens.resources.settings_personal_computer
import wordperch.ui.screens.resources.settings_personal_computer_note
import wordperch.ui.screens.resources.settings_personal_computer_practice
import wordperch.ui.screens.resources.settings_personal_computer_sample
import wordperch.ui.screens.resources.settings_personal_connections
import wordperch.ui.screens.resources.settings_personalize_summary
import wordperch.ui.screens.resources.settings_pick_up_book
import wordperch.ui.screens.resources.settings_pick_up_book_note
import wordperch.ui.screens.resources.settings_places_count
import wordperch.ui.screens.resources.settings_plan_limit
import wordperch.ui.screens.resources.settings_plan_note
import wordperch.ui.screens.resources.settings_plan_other_account
import wordperch.ui.screens.resources.settings_plan_sign_in_note
import wordperch.ui.screens.resources.settings_play
import wordperch.ui.screens.resources.settings_player
import wordperch.ui.screens.resources.settings_player_sentence
import wordperch.ui.screens.resources.settings_plugin_from
import wordperch.ui.screens.resources.settings_plugin_library_read
import wordperch.ui.screens.resources.settings_plugin_may
import wordperch.ui.screens.resources.settings_plugin_network
import wordperch.ui.screens.resources.settings_plugin_settings
import wordperch.ui.screens.resources.settings_plugin_settings_note
import wordperch.ui.screens.resources.settings_plugin_storage
import wordperch.ui.screens.resources.settings_plugin_text_read
import wordperch.ui.screens.resources.settings_plugins
import wordperch.ui.screens.resources.settings_plugins_allowed
import wordperch.ui.screens.resources.settings_plugins_allowed_note
import wordperch.ui.screens.resources.settings_plugins_empty
import wordperch.ui.screens.resources.settings_plugins_note
import wordperch.ui.screens.resources.settings_practice_closed
import wordperch.ui.screens.resources.settings_practice_computer
import wordperch.ui.screens.resources.settings_practice_finished
import wordperch.ui.screens.resources.settings_practice_how
import wordperch.ui.screens.resources.settings_practice_offline
import wordperch.ui.screens.resources.settings_practice_reader_name
import wordperch.ui.screens.resources.settings_preparing_explanation
import wordperch.ui.screens.resources.settings_preparing_sample
import wordperch.ui.screens.resources.settings_preview
import wordperch.ui.screens.resources.settings_preview_text
import wordperch.ui.screens.resources.settings_privacy_summary
import wordperch.ui.screens.resources.settings_privacy_unavailable
import wordperch.ui.screens.resources.settings_privacy_unavailable_note
import wordperch.ui.screens.resources.settings_private_books
import wordperch.ui.screens.resources.settings_private_books_never_sent
import wordperch.ui.screens.resources.settings_private_books_note
import wordperch.ui.screens.resources.settings_profile_changed
import wordperch.ui.screens.resources.settings_purpose_codex
import wordperch.ui.screens.resources.settings_purpose_kavita
import wordperch.ui.screens.resources.settings_purpose_openai
import wordperch.ui.screens.resources.settings_purpose_openrouter
import wordperch.ui.screens.resources.settings_purpose_other
import wordperch.ui.screens.resources.settings_put_first
import wordperch.ui.screens.resources.settings_qr_stale
import wordperch.ui.screens.resources.settings_questions
import wordperch.ui.screens.resources.settings_quiet
import wordperch.ui.screens.resources.settings_quiet_hours
import wordperch.ui.screens.resources.settings_quiet_hours_note
import wordperch.ui.screens.resources.settings_rank_favorites
import wordperch.ui.screens.resources.settings_rank_favorites_note
import wordperch.ui.screens.resources.settings_read_in
import wordperch.ui.screens.resources.settings_reading_app_default
import wordperch.ui.screens.resources.settings_reading_app_limit
import wordperch.ui.screens.resources.settings_reading_app_name_hint
import wordperch.ui.screens.resources.settings_reading_apps
import wordperch.ui.screens.resources.settings_reading_apps_empty
import wordperch.ui.screens.resources.settings_reading_apps_note
import wordperch.ui.screens.resources.settings_reading_font
import wordperch.ui.screens.resources.settings_reading_history
import wordperch.ui.screens.resources.settings_reading_log
import wordperch.ui.screens.resources.settings_reading_now
import wordperch.ui.screens.resources.settings_reading_reminder
import wordperch.ui.screens.resources.settings_reading_reminder_note
import wordperch.ui.screens.resources.settings_reading_speed
import wordperch.ui.screens.resources.settings_reading_speed_note
import wordperch.ui.screens.resources.settings_reading_study
import wordperch.ui.screens.resources.settings_reading_text
import wordperch.ui.screens.resources.settings_reading_way
import wordperch.ui.screens.resources.settings_reading_way_note
import wordperch.ui.screens.resources.settings_readwise_hint
import wordperch.ui.screens.resources.settings_ready
import wordperch.ui.screens.resources.settings_receipt_unreachable
import wordperch.ui.screens.resources.settings_recent_activity
import wordperch.ui.screens.resources.settings_recent_sends
import wordperch.ui.screens.resources.settings_reconnect_computer
import wordperch.ui.screens.resources.settings_recover_action
import wordperch.ui.screens.resources.settings_recover_body
import wordperch.ui.screens.resources.settings_recover_title
import wordperch.ui.screens.resources.settings_reduce_motion
import wordperch.ui.screens.resources.settings_reduce_motion_note
import wordperch.ui.screens.resources.settings_reduce_motion_system
import wordperch.ui.screens.resources.settings_reduce_transparency
import wordperch.ui.screens.resources.settings_reduce_transparency_note
import wordperch.ui.screens.resources.settings_related_notes
import wordperch.ui.screens.resources.settings_release_notes
import wordperch.ui.screens.resources.settings_release_notes_note
import wordperch.ui.screens.resources.settings_reminder_phones
import wordperch.ui.screens.resources.settings_remote
import wordperch.ui.screens.resources.settings_remove_book_body
import wordperch.ui.screens.resources.settings_remove_book_title
import wordperch.ui.screens.resources.settings_remove_credential_body
import wordperch.ui.screens.resources.settings_remove_credential_title
import wordperch.ui.screens.resources.settings_remove_downloads
import wordperch.ui.screens.resources.settings_remove_downloads_body
import wordperch.ui.screens.resources.settings_remove_downloads_title
import wordperch.ui.screens.resources.settings_remove_font_body
import wordperch.ui.screens.resources.settings_remove_kavita_body
import wordperch.ui.screens.resources.settings_remove_kavita_title
import wordperch.ui.screens.resources.settings_remove_key
import wordperch.ui.screens.resources.settings_remove_key_body
import wordperch.ui.screens.resources.settings_remove_key_title
import wordperch.ui.screens.resources.settings_remove_named_title
import wordperch.ui.screens.resources.settings_remove_profile
import wordperch.ui.screens.resources.settings_remove_profile_note
import wordperch.ui.screens.resources.settings_removed
import wordperch.ui.screens.resources.settings_removed_except
import wordperch.ui.screens.resources.settings_rename
import wordperch.ui.screens.resources.settings_rename_note
import wordperch.ui.screens.resources.settings_replace
import wordperch.ui.screens.resources.settings_replace_key
import wordperch.ui.screens.resources.settings_replace_key_note
import wordperch.ui.screens.resources.settings_report_book
import wordperch.ui.screens.resources.settings_report_book_how
import wordperch.ui.screens.resources.settings_report_book_note
import wordperch.ui.screens.resources.settings_reported_cost
import wordperch.ui.screens.resources.settings_reported_cost_note
import wordperch.ui.screens.resources.settings_request_cancelled
import wordperch.ui.screens.resources.settings_request_check_failed
import wordperch.ui.screens.resources.settings_request_expired
import wordperch.ui.screens.resources.settings_request_explanation
import wordperch.ui.screens.resources.settings_request_from
import wordperch.ui.screens.resources.settings_reset
import wordperch.ui.screens.resources.settings_reset_models
import wordperch.ui.screens.resources.settings_reset_models_body
import wordperch.ui.screens.resources.settings_reset_models_title
import wordperch.ui.screens.resources.settings_reset_personalization
import wordperch.ui.screens.resources.settings_reset_personalization_body
import wordperch.ui.screens.resources.settings_reset_personalization_title
import wordperch.ui.screens.resources.settings_restore_tab_order
import wordperch.ui.screens.resources.settings_resume_tab
import wordperch.ui.screens.resources.settings_retry
import wordperch.ui.screens.resources.settings_retry_failed
import wordperch.ui.screens.resources.settings_retrying_soon
import wordperch.ui.screens.resources.settings_review
import wordperch.ui.screens.resources.settings_review_personal
import wordperch.ui.screens.resources.settings_review_request
import wordperch.ui.screens.resources.settings_review_target_request
import wordperch.ui.screens.resources.settings_review_usage
import wordperch.ui.screens.resources.settings_revoke
import wordperch.ui.screens.resources.settings_revoke_api_key_body
import wordperch.ui.screens.resources.settings_revoke_app_body
import wordperch.ui.screens.resources.settings_revoke_key
import wordperch.ui.screens.resources.settings_revoke_title
import wordperch.ui.screens.resources.settings_revoke_token
import wordperch.ui.screens.resources.settings_revoke_token_body
import wordperch.ui.screens.resources.settings_revoked
import wordperch.ui.screens.resources.settings_revoked_app
import wordperch.ui.screens.resources.settings_revoked_expired
import wordperch.ui.screens.resources.settings_revoked_expired_note
import wordperch.ui.screens.resources.settings_revoked_group
import wordperch.ui.screens.resources.settings_revoked_group_note
import wordperch.ui.screens.resources.settings_row_order
import wordperch.ui.screens.resources.settings_row_order_note
import wordperch.ui.screens.resources.settings_runs_nothing
import wordperch.ui.screens.resources.settings_sample_disconnected
import wordperch.ui.screens.resources.settings_sample_explanation
import wordperch.ui.screens.resources.settings_saved
import wordperch.ui.screens.resources.settings_saved_books
import wordperch.ui.screens.resources.settings_saved_books_tv
import wordperch.ui.screens.resources.settings_saved_it
import wordperch.ui.screens.resources.settings_saving
import wordperch.ui.screens.resources.settings_scan_note
import wordperch.ui.screens.resources.settings_scan_note_tv
import wordperch.ui.screens.resources.settings_scan_to_sign_in
import wordperch.ui.screens.resources.settings_screen_reader
import wordperch.ui.screens.resources.settings_search_in_book
import wordperch.ui.screens.resources.settings_search_in_book_note
import wordperch.ui.screens.resources.settings_secret
import wordperch.ui.screens.resources.settings_secret_copied
import wordperch.ui.screens.resources.settings_secret_invalid
import wordperch.ui.screens.resources.settings_secret_note
import wordperch.ui.screens.resources.settings_secret_other_account
import wordperch.ui.screens.resources.settings_secret_saved
import wordperch.ui.screens.resources.settings_secret_select
import wordperch.ui.screens.resources.settings_section_about
import wordperch.ui.screens.resources.settings_section_accessibility
import wordperch.ui.screens.resources.settings_section_accounts
import wordperch.ui.screens.resources.settings_section_devices
import wordperch.ui.screens.resources.settings_section_intelligence
import wordperch.ui.screens.resources.settings_section_library
import wordperch.ui.screens.resources.settings_section_notes
import wordperch.ui.screens.resources.settings_section_notifications
import wordperch.ui.screens.resources.settings_section_personalize
import wordperch.ui.screens.resources.settings_section_privacy
import wordperch.ui.screens.resources.settings_section_reading
import wordperch.ui.screens.resources.settings_section_voice
import wordperch.ui.screens.resources.settings_section_voice_ask
import wordperch.ui.screens.resources.settings_section_xray
import wordperch.ui.screens.resources.settings_section_your_reading
import wordperch.ui.screens.resources.settings_seeing_motion
import wordperch.ui.screens.resources.settings_select_address
import wordperch.ui.screens.resources.settings_select_password
import wordperch.ui.screens.resources.settings_select_token
import wordperch.ui.screens.resources.settings_select_username
import wordperch.ui.screens.resources.settings_send
import wordperch.ui.screens.resources.settings_send_now
import wordperch.ui.screens.resources.settings_send_sent
import wordperch.ui.screens.resources.settings_send_skipped
import wordperch.ui.screens.resources.settings_send_stopped
import wordperch.ui.screens.resources.settings_send_test
import wordperch.ui.screens.resources.settings_send_test_note
import wordperch.ui.screens.resources.settings_sending_text
import wordperch.ui.screens.resources.settings_sent_ago
import wordperch.ui.screens.resources.settings_sentence_paused
import wordperch.ui.screens.resources.settings_series
import wordperch.ui.screens.resources.settings_series_authors_tabs
import wordperch.ui.screens.resources.settings_server
import wordperch.ui.screens.resources.settings_server_address
import wordperch.ui.screens.resources.settings_server_address_note
import wordperch.ui.screens.resources.settings_server_admin
import wordperch.ui.screens.resources.settings_server_admin_note
import wordperch.ui.screens.resources.settings_server_ai
import wordperch.ui.screens.resources.settings_server_models
import wordperch.ui.screens.resources.settings_server_models_note
import wordperch.ui.screens.resources.settings_server_work
import wordperch.ui.screens.resources.settings_server_work_note
import wordperch.ui.screens.resources.settings_servers_choice
import wordperch.ui.screens.resources.settings_services_failed
import wordperch.ui.screens.resources.settings_set_up
import wordperch.ui.screens.resources.settings_show
import wordperch.ui.screens.resources.settings_show_cover
import wordperch.ui.screens.resources.settings_show_labels
import wordperch.ui.screens.resources.settings_show_other_library
import wordperch.ui.screens.resources.settings_show_other_library_note
import wordperch.ui.screens.resources.settings_show_qr
import wordperch.ui.screens.resources.settings_shown_here
import wordperch.ui.screens.resources.settings_sign_in
import wordperch.ui.screens.resources.settings_sign_in_again
import wordperch.ui.screens.resources.settings_sign_in_to
import wordperch.ui.screens.resources.settings_sign_in_with
import wordperch.ui.screens.resources.settings_sign_out
import wordperch.ui.screens.resources.settings_sign_out_of
import wordperch.ui.screens.resources.settings_sign_out_title
import wordperch.ui.screens.resources.settings_signed_in_kavita
import wordperch.ui.screens.resources.settings_signing_secret_for
import wordperch.ui.screens.resources.settings_signing_secret_note
import wordperch.ui.screens.resources.settings_since_this_year
import wordperch.ui.screens.resources.settings_since_years
import wordperch.ui.screens.resources.settings_size_large
import wordperch.ui.screens.resources.settings_size_larger
import wordperch.ui.screens.resources.settings_size_medium
import wordperch.ui.screens.resources.settings_size_small
import wordperch.ui.screens.resources.settings_skipped_ago
import wordperch.ui.screens.resources.settings_sort_by
import wordperch.ui.screens.resources.settings_sources_only
import wordperch.ui.screens.resources.settings_sources_only_note
import wordperch.ui.screens.resources.settings_speak_question
import wordperch.ui.screens.resources.settings_speak_question_note
import wordperch.ui.screens.resources.settings_speech_unavailable
import wordperch.ui.screens.resources.settings_speech_unavailable_note
import wordperch.ui.screens.resources.settings_speed
import wordperch.ui.screens.resources.settings_speed_normal
import wordperch.ui.screens.resources.settings_spoilers
import wordperch.ui.screens.resources.settings_spoilers_note
import wordperch.ui.screens.resources.settings_standard
import wordperch.ui.screens.resources.settings_start_1
import wordperch.ui.screens.resources.settings_start_1_note
import wordperch.ui.screens.resources.settings_start_2
import wordperch.ui.screens.resources.settings_start_2_note
import wordperch.ui.screens.resources.settings_start_3
import wordperch.ui.screens.resources.settings_start_3_note
import wordperch.ui.screens.resources.settings_start_4
import wordperch.ui.screens.resources.settings_start_4_ask
import wordperch.ui.screens.resources.settings_start_4_ask_note
import wordperch.ui.screens.resources.settings_start_4_note
import wordperch.ui.screens.resources.settings_start_5
import wordperch.ui.screens.resources.settings_start_5_note
import wordperch.ui.screens.resources.settings_started
import wordperch.ui.screens.resources.settings_stats_failed
import wordperch.ui.screens.resources.settings_status
import wordperch.ui.screens.resources.settings_still_unconfirmed
import wordperch.ui.screens.resources.settings_stop
import wordperch.ui.screens.resources.settings_stopped_ago
import wordperch.ui.screens.resources.settings_streak
import wordperch.ui.screens.resources.settings_streak_summary
import wordperch.ui.screens.resources.settings_study_passage
import wordperch.ui.screens.resources.settings_study_passage_note
import wordperch.ui.screens.resources.settings_study_requests
import wordperch.ui.screens.resources.settings_study_requests_note
import wordperch.ui.screens.resources.settings_subscription_sign_in
import wordperch.ui.screens.resources.settings_subscriptions
import wordperch.ui.screens.resources.settings_subscriptions_none
import wordperch.ui.screens.resources.settings_subscriptions_note
import wordperch.ui.screens.resources.settings_tab_order
import wordperch.ui.screens.resources.settings_tab_order_drag
import wordperch.ui.screens.resources.settings_tab_order_note
import wordperch.ui.screens.resources.settings_take_it_with_you
import wordperch.ui.screens.resources.settings_target_markdown
import wordperch.ui.screens.resources.settings_target_markdown_note
import wordperch.ui.screens.resources.settings_target_plugin
import wordperch.ui.screens.resources.settings_target_plugin_note
import wordperch.ui.screens.resources.settings_target_readwise_note
import wordperch.ui.screens.resources.settings_target_webhook
import wordperch.ui.screens.resources.settings_target_webhook_note
import wordperch.ui.screens.resources.settings_tell_admin
import wordperch.ui.screens.resources.settings_tell_admin_note
import wordperch.ui.screens.resources.settings_test
import wordperch.ui.screens.resources.settings_test_alert
import wordperch.ui.screens.resources.settings_test_alert_failed
import wordperch.ui.screens.resources.settings_test_alert_note
import wordperch.ui.screens.resources.settings_test_alert_sent
import wordperch.ui.screens.resources.settings_test_failed
import wordperch.ui.screens.resources.settings_test_worked
import wordperch.ui.screens.resources.settings_text
import wordperch.ui.screens.resources.settings_text_size
import wordperch.ui.screens.resources.settings_text_size_note
import wordperch.ui.screens.resources.settings_the_page
import wordperch.ui.screens.resources.settings_things_ask_note
import wordperch.ui.screens.resources.settings_things_to_try
import wordperch.ui.screens.resources.settings_this_browser
import wordperch.ui.screens.resources.settings_this_month
import wordperch.ui.screens.resources.settings_this_phone
import wordperch.ui.screens.resources.settings_this_tablet
import wordperch.ui.screens.resources.settings_this_tv
import wordperch.ui.screens.resources.settings_this_tv_note
import wordperch.ui.screens.resources.settings_this_tv_phrase
import wordperch.ui.screens.resources.settings_this_week
import wordperch.ui.screens.resources.settings_this_week_summary
import wordperch.ui.screens.resources.settings_this_year
import wordperch.ui.screens.resources.settings_time_reading
import wordperch.ui.screens.resources.settings_title
import wordperch.ui.screens.resources.settings_to_check
import wordperch.ui.screens.resources.settings_token
import wordperch.ui.screens.resources.settings_token_for
import wordperch.ui.screens.resources.settings_token_once
import wordperch.ui.screens.resources.settings_token_summary
import wordperch.ui.screens.resources.settings_token_summary_revoked
import wordperch.ui.screens.resources.settings_top_speed
import wordperch.ui.screens.resources.settings_top_speed_note
import wordperch.ui.screens.resources.settings_trial_chatgpt
import wordperch.ui.screens.resources.settings_trial_ended
import wordperch.ui.screens.resources.settings_trial_ended_note
import wordperch.ui.screens.resources.settings_trial_expired
import wordperch.ui.screens.resources.settings_trial_practice
import wordperch.ui.screens.resources.settings_try_connector
import wordperch.ui.screens.resources.settings_try_sample
import wordperch.ui.screens.resources.settings_tv_no_alerts
import wordperch.ui.screens.resources.settings_tv_no_alerts_note
import wordperch.ui.screens.resources.settings_tv_paired
import wordperch.ui.screens.resources.settings_tv_reader
import wordperch.ui.screens.resources.settings_tv_reader_note
import wordperch.ui.screens.resources.settings_tv_version
import wordperch.ui.screens.resources.settings_type_instead
import wordperch.ui.screens.resources.settings_typeface
import wordperch.ui.screens.resources.settings_typeface_default_device
import wordperch.ui.screens.resources.settings_typeface_default_tv
import wordperch.ui.screens.resources.settings_typeface_name
import wordperch.ui.screens.resources.settings_typeface_removed
import wordperch.ui.screens.resources.settings_typefaces
import wordperch.ui.screens.resources.settings_typefaces_count
import wordperch.ui.screens.resources.settings_unassigned_changes
import wordperch.ui.screens.resources.settings_unassigned_note
import wordperch.ui.screens.resources.settings_unavailable
import wordperch.ui.screens.resources.settings_unavailable_favorite
import wordperch.ui.screens.resources.settings_unavailable_favorite_note
import wordperch.ui.screens.resources.settings_unlink
import wordperch.ui.screens.resources.settings_unlink_library_body
import wordperch.ui.screens.resources.settings_unlink_library_title
import wordperch.ui.screens.resources.settings_unlinked_library
import wordperch.ui.screens.resources.settings_unpair
import wordperch.ui.screens.resources.settings_unpair_body
import wordperch.ui.screens.resources.settings_unpair_title
import wordperch.ui.screens.resources.settings_up_to_chapter
import wordperch.ui.screens.resources.settings_usage
import wordperch.ui.screens.resources.settings_usage_limited
import wordperch.ui.screens.resources.settings_usage_note
import wordperch.ui.screens.resources.settings_usage_plan
import wordperch.ui.screens.resources.settings_usage_plan_unknown
import wordperch.ui.screens.resources.settings_use
import wordperch.ui.screens.resources.settings_use_default
import wordperch.ui.screens.resources.settings_use_for_all
import wordperch.ui.screens.resources.settings_use_for_every_feature
import wordperch.ui.screens.resources.settings_use_other_server
import wordperch.ui.screens.resources.settings_use_other_server_note
import wordperch.ui.screens.resources.settings_use_servers_choice
import wordperch.ui.screens.resources.settings_use_this_model
import wordperch.ui.screens.resources.settings_used_days
import wordperch.ui.screens.resources.settings_used_hours
import wordperch.ui.screens.resources.settings_used_minutes
import wordperch.ui.screens.resources.settings_used_now
import wordperch.ui.screens.resources.settings_used_yesterday
import wordperch.ui.screens.resources.settings_username
import wordperch.ui.screens.resources.settings_usual_order
import wordperch.ui.screens.resources.settings_vault_note
import wordperch.ui.screens.resources.settings_vault_note_ai
import wordperch.ui.screens.resources.settings_version
import wordperch.ui.screens.resources.settings_voice_sample
import wordperch.ui.screens.resources.settings_voice_sample_text
import wordperch.ui.screens.resources.settings_waiting
import wordperch.ui.screens.resources.settings_waiting_computer
import wordperch.ui.screens.resources.settings_waiting_computer_note
import wordperch.ui.screens.resources.settings_waiting_to_send
import wordperch.ui.screens.resources.settings_webhook_hint
import wordperch.ui.screens.resources.settings_what_it_receives
import wordperch.ui.screens.resources.settings_what_it_uses
import wordperch.ui.screens.resources.settings_what_reaches_you
import wordperch.ui.screens.resources.settings_what_reaches_you_note
import wordperch.ui.screens.resources.settings_what_to_send
import wordperch.ui.screens.resources.settings_who_pays
import wordperch.ui.screens.resources.settings_withdraw
import wordperch.ui.screens.resources.settings_words_a_minute
import wordperch.ui.screens.resources.settings_words_at_a_time
import wordperch.ui.screens.resources.settings_working
import wordperch.ui.screens.resources.settings_xray
import wordperch.ui.screens.resources.settings_xray_note
import wordperch.ui.screens.resources.settings_your_agents
import wordperch.ui.screens.resources.settings_your_agents_list
import wordperch.ui.screens.resources.settings_your_ai_accounts
import wordperch.ui.screens.resources.settings_your_automations
import wordperch.ui.screens.resources.settings_your_fonts
import wordperch.ui.screens.resources.settings_your_kavita_account
import wordperch.ui.screens.resources.settings_your_key
import wordperch.ui.screens.resources.settings_your_keys
import wordperch.ui.screens.resources.settings_your_libraries
import wordperch.ui.screens.resources.settings_your_libraries_note
import wordperch.ui.screens.resources.settings_your_plugins
import wordperch.ui.screens.resources.settings_your_rating
import wordperch.ui.screens.resources.settings_your_reading_apps
import wordperch.ui.screens.resources.settings_your_reading_apps_note
import wordperch.ui.screens.resources.settings_your_remote
import wordperch.ui.screens.resources.settings_your_scripts
import wordperch.ui.screens.resources.settings_your_scripts_note
import wordperch.ui.screens.resources.settings_your_server
import wordperch.ui.screens.resources.settings_your_server_note
import wordperch.ui.screens.resources.settings_your_typeface
import wordperch.ui.screens.resources.settings_zero_retention
import wordperch.ui.screens.resources.study_open
import wordperch.ui.screens.resources.settings_player_progress
import wordperch.ui.screens.resources.settings_player_progress_note
import wordperch.ui.screens.resources.settings_player_progress_note_tv

/*
 * Settings, as the prototype lays them out: the same sections in the same order on every device (a sidebar
 * on tablet and TV, grouped rows on a phone), each a page of grouped options. Settings that follow the
 * reader live on their server; how this device looks and reads is kept on the device. Only settings the
 * app really has are listed.
 */

private const val SCALE_KEY = "reader.textScale"
private val textSizes = listOf(Res.string.settings_size_small to 0.92f, Res.string.settings_size_medium to 1f, Res.string.settings_size_large to 1.2f, Res.string.settings_size_larger to 1.35f)
private val modes = listOf(Mode.DARK to Res.string.settings_mode_dark, Mode.PAPER to Res.string.settings_mode_paper, Mode.CONTRAST to Res.string.settings_high_contrast)
private fun keepDays() = listOf(
    "7" to tr(Res.string.settings_keep_7), "30" to tr(Res.string.settings_keep_30), "90" to tr(Res.string.settings_keep_90),
    "365" to tr(Res.string.settings_keep_year), "0" to tr(Res.string.settings_keep_forever),
)

/** A section of Settings: [id] is its English name, which web addresses and tours match; [name] is shown. */
private class Category(
    val id: String, val name: String, val icon: WpIcon, val summary: String?, val heading: String = name,
    val content: @Composable ColumnScope.() -> Unit,
)

/** A page inside a section, such as the AI log, opened from one of its rows. */
private class Page(val title: String, val parent: Page? = null, val content: @Composable ColumnScope.() -> Unit)

/** A choice among a few values, shown as a sheet. */
private class Pick(
    val title: String, val options: List<Pair<String, String>>, val selected: String,
    val guide: Pair<IntelligenceState, String>? = null, val choose: (String) -> Unit,
)

/** A question before something that can't be undone. */
private class Confirm(val title: String, val body: String, val action: String, val run: suspend () -> Unit)

/** What a value shows as, beside an option's label. */
private sealed interface Trailing {
    data class Value(val text: String) : Trailing
    data class Action(val label: String, val kind: ButtonKind = ButtonKind.SECONDARY, val run: () -> Unit) : Trailing
    /** The row opens something: a page, a choice or a question; [value] shows beside the chevron. */
    data class Next(val value: String? = null, val run: () -> Unit) : Trailing
    data class Toggle(val on: Boolean, val set: (Boolean) -> Unit) : Trailing
    data object None : Trailing
}

/** The open sheets and pages of Settings, shared by its rows. */
private class SettingsUi {
    val tvSection = androidx.compose.ui.focus.FocusRequester()
    var page by mutableStateOf<Page?>(null)
    var pick by mutableStateOf<Pick?>(null)
    var confirm by mutableStateOf<Confirm?>(null)
    var review by mutableStateOf<DepartureReview?>(null)
    var planInfo by mutableStateOf(false)
    var planSample by mutableStateOf(false)
    var feedback by mutableStateOf<String?>(null)
    var note by mutableStateOf<String?>(null)
    /** The secret the reader is typing in, to link or replace; never kept once the sheet closes. */
    var secretFor by mutableStateOf<CredentialSlot?>(null)
    /** Changes when a secret is linked, replaced or removed, so the list loads again. */
    var vault by mutableStateOf(0)
    /** The library whose account the reader is linking or replacing (#186), and a count that reloads Your libraries. */
    var libraryLink by mutableStateOf<LibraryAccount?>(null)
    var libraries by mutableStateOf(0)
    /** The Connect sheet for an AI account (#101), and a count that reloads the accounts after a change. */
    var ai by mutableStateOf<AiSheetRequest?>(null)
    var aiReload by mutableStateOf(0)
    /** The provider whose consent sheet is open (#17). */
    var consentFor by mutableStateOf<String?>(null)
    /** OpenRouter's free-models disclosure is open (#207), and whether it was shown on its own this visit. */
    var freeTerms by mutableStateOf(false)
    var freeTermsAsked = false

    fun beforeLeaving(model: AppModel, departure: Departure, finish: () -> Unit) {
        if (review != null) return
        val session = model.session as? Session.Reader
        val server = model.server
        val client = model.client
        if (session == null || server == null || model.isTv) return finish()
        val accounts = model.platform.accounts(server, session.profile.id)
        if (accounts == null || accounts.sampleOnly) return finish()
        review = DepartureReview(departure, accounts) { pending ->
            if (review === pending) {
                review = null
                if (model.session === session && model.client === client && model.server == server) finish()
            }
        }
    }
}

/** The reader's settings and records on their server, loaded once Settings opens. */
private class ServerSide(
    private val client: WordPerchClient?, private val display: Boolean, private val scope: CoroutineScope,
    /** Called with the reader's settings after each change the server accepted. */
    private val changed: (Map<String, String>) -> Unit = {},
) {
    var prefs by mutableStateOf<Map<String, String>>(emptyMap())
    var data by mutableStateOf<ReaderData?>(null)
    suspend fun load() {
        val c = client ?: return
        runCatching { c.preferences(display) }.onSuccess { prefs = it }
        runCatching { c.readerData(display) }.onSuccess { data = it }
    }
    operator fun get(name: String, fallback: String) = prefs[name] ?: fallback
    fun set(name: String, value: String) {
        val before = prefs
        prefs = prefs + (name to value)
        scope.launch {
            runCatching { client?.changePreferences(mapOf(name to value), display) }
                .onSuccess { if (it != null) { prefs = it; changed(it) } }.onFailure { prefs = before }
            if (name == "ask.keepDays") refresh()
        }
    }
    fun refresh() { scope.launch { runCatching { client?.readerData(display) }.getOrNull()?.let { data = it } } }
}

@Composable
fun SettingsScreen(model: AppModel) {
    val store = model.platform.store
    var scale by remember { mutableFloatStateOf(store.get(SCALE_KEY)?.toFloatOrNull() ?: 1f) }
    val size = textSizes.minBy { kotlin.math.abs(it.second - scale) }
    var devices by remember { mutableStateOf<List<DisplayDevice>?>(null) }
    val client = model.client
    val reader = model.session as? Session.Reader
    val tvSession = model.session as? Session.Display
    val scope = rememberCoroutineScope()
    val ui = remember(client, model.session, model.server) { SettingsUi() }
    // Moving between the phone and split layouts must not tear down an active
    // account flow or lose an action receipt. A new reader gets a new instance.
    val intelligence = remember(model, ui) {
        movableContentOf { IntelligenceSettings(model, ui) }
    }
    val server = remember(client) {
        ServerSide(client, tvSession != null, scope) { prefs ->
            // Alerts follow the account's notification choices: this device re-reads them and tells the server again.
            if (tvSession == null) { model.alerts.remember(prefs); model.syncAlerts() }
        }
    }
    LaunchedEffect(client, reader) {
        if (client != null && reader != null) devices = runCatching { client.devices() }.getOrNull()
    }
    LaunchedEffect(server) { server.load() }
    val reading = remember(client) { StatsHolder(client, model.platform.timeZone, tvSession != null, scope) }
    LaunchedEffect(reading) { reading.load() }
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    val look = remember { ReaderLook(store) }
    fun setScale(v: Float) { scale = v; store.put(SCALE_KEY, v.toString()); look.scale(v) }
    val data = server.data
    val askKeep = keepDays().firstOrNull { it.first == server["ask.keepDays", "90"] }?.second ?: tr(Res.string.settings_keep_90)

    val categories = buildList {
        add(Category("Reading", stringResource(Res.string.settings_section_reading), WpIcons.bookOpen, stringResource(Res.string.settings_words_a_minute, look.pace)) {
            Preview(look, scale)
            Group(stringResource(Res.string.settings_display), stringResource(Res.string.settings_display_note)) {
                Option(stringResource(Res.string.settings_app_theme), Trailing.None) { WpSegmented(modes.map { stringResource(it.second) }, modes.indexOfFirst { it.first == model.mode }, { model.setTheme(modes[it].first) }) }
                Option(stringResource(Res.string.settings_text_size), Trailing.None, stringResource(Res.string.settings_text_size_note)) {
                    WpSegmented(textSizes.map { stringResource(it.first) }, textSizes.indexOf(size), { setScale(textSizes[it].second) })
                }
                // One pace for every "min left" and "h left" on this device; Focus and Listen keep their own (#181).
                Option(stringResource(Res.string.settings_reading_speed), Trailing.Next(stringResource(Res.string.settings_words_a_minute, model.readingSpeed)) {
                    ui.pick = Pick(tr(Res.string.settings_reading_speed), wordperch.ui.screens.reader.ReadingSpeed.choices.map { "$it" to tr(Res.string.settings_words_a_minute, it) },
                        "${model.readingSpeed}") { model.readingSpeed(it.toInt()) }
                }, stringResource(Res.string.settings_reading_speed_note))
                // The bar is the line alone by default; its numbers are a tap away and in Contents (#73).
                Option(stringResource(Res.string.settings_player_progress), Trailing.Toggle(model.style.value.playerProgress) {
                    model.style.apply(model.style.value.copy(playerProgress = it))
                }, stringResource(if (wp.isTv) Res.string.settings_player_progress_note_tv else Res.string.settings_player_progress_note))
                if (!wp.isTv) {
                    var way by remember { mutableStateOf(ReadingWay.of(model)) }
                    Option(stringResource(Res.string.settings_reading_way), Trailing.None, stringResource(Res.string.settings_reading_way_note)) {
                        WpSegmented(ReadingWay.ways.map { it.second }, ReadingWay.ways.indexOfFirst { it.first == way }, {
                            way = ReadingWay.ways[it].first; store.put(ReadingWay.KEY, way)
                        })
                    }
                }
            }
            Group(stringResource(Res.string.settings_the_page)) {
                Option(stringResource(Res.string.settings_page), Trailing.None, stringResource(Res.string.settings_page_note)) {
                    WpSegmented(pageThemes.map { it.label }, pageThemes.indexOf(look.theme), { look.theme(pageThemes[it]) })
                }
                TypefaceOption(look, ui)
                // Book keeps how the book is set; each control changes only itself. Display in a book has a custom value too (#144).
                for (control in PageLayout.all) LayoutOption(look, control, ui)
                Option(stringResource(Res.string.settings_alignment), Trailing.None) { WpSegmented(listOf(stringResource(Res.string.settings_align_left), stringResource(Res.string.settings_align_justified)), if (look.justify) 1 else 0, { look.justify(it == 1) }) }
                if (model.platform.hyphenation) Option(stringResource(Res.string.settings_hyphenation), Trailing.Toggle(look.hyphens) { look.hyphens(it) }, stringResource(Res.string.settings_hyphenation_note))
            }
            Group(stringResource(Res.string.settings_fonts), stringResource(Res.string.settings_fonts_note)) {
                val fonts = ReaderTypefaces.fonts
                LaunchedEffect(client) { ReaderTypefaces.refresh(model, tvSession != null) }
                val fontsLabel by produceState("", fonts, wordperch.ui.screens.i18n.LocalUiLocale.current) { value = fonts?.let { fontCount(it) }.orEmpty() }
                Option(stringResource(Res.string.settings_your_fonts), Trailing.Next(fontsLabel) { ui.page = Page(tr(Res.string.settings_your_fonts)) { YourFonts(model, ui, look) } })
            }
            Group(stringResource(Res.string.settings_home), stringResource(if (wp.isTv) Res.string.settings_home_rows_note_tv else Res.string.settings_home_rows_note_device)) {
                for (row in model.homeRows) Option(row.label, Trailing.Toggle(row.shown) { on ->
                    model.arrangeHome(model.homeRows.map { if (it.id == row.id) it.copy(shown = on) else it })
                })
            }
            Group(null, stringResource(Res.string.settings_row_order_note)) {
                Option(stringResource(Res.string.settings_row_order), Trailing.Next(model.homeRows.filter { it.shown }.joinToString(", ") { it.label }.ifEmpty { stringResource(Res.string.settings_no_rows) }) {
                    ui.pick = Pick(tr(Res.string.settings_put_first), model.homeRows.map { it.id to it.label }, model.homeRows.first().id) { id ->
                        val chosen = model.homeRows.first { it.id == id }
                        model.arrangeHome(listOf(chosen) + model.homeRows.filter { it.id != id })
                    }
                })
                Option(stringResource(Res.string.settings_usual_order), Trailing.Action(stringResource(Res.string.settings_reset), run = { model.arrangeHome(HomeRow.read(null)) }))
            }
            Group(stringResource(Res.string.settings_focus), stringResource(Res.string.settings_focus_note)) {
                Option(stringResource(Res.string.settings_pace), Trailing.Next(stringResource(Res.string.settings_words_a_minute, look.pace)) {
                    ui.pick = Pick(tr(Res.string.settings_pace), look.speeds.map { "$it" to tr(Res.string.settings_words_a_minute, it) }, "${look.pace}") { look.pace(it.toInt()) }
                })
                Option(stringResource(Res.string.settings_words_at_a_time), Trailing.None) { WpSegmented(listOf("1", "2", "3"), look.focusWords - 1, { look.focusWords(it + 1) }) }
                Option(stringResource(Res.string.settings_focus_pause), Trailing.Toggle(look.focusPause) { look.focusPause(it) }, stringResource(Res.string.settings_focus_pause_note))
            }
        })
        add(Category("Personalize", stringResource(Res.string.settings_section_personalize), WpIcons.layoutGrid, stringResource(Res.string.settings_personalize_summary)) {
            val style = model.style.value
            val change = model.style::apply
            val startOptions = listOf("home" to stringResource(Res.string.settings_home), "library" to stringResource(Res.string.settings_library), "notebook" to stringResource(Res.string.settings_notes))
            TabPreview(style, model.hasChats)
            // The interface's language (#139): each language named in itself; books and notes keep their own.
            val deviceLanguage = wordperch.ui.screens.i18n.stringResource(wordperch.ui.screens.resources.Res.string.language_device)
            val languageTitle = wordperch.ui.screens.i18n.stringResource(wordperch.ui.screens.resources.Res.string.language_title)
            val languages = listOf("device" to deviceLanguage) + wordperch.ui.screens.i18n.uiLanguages
                .filter { !it.pseudo || wordperch.ui.screens.AppBuild == 0 }.map { it.tag to it.name }
            val chosenLanguage = model.language ?: "device"
            Group(languageTitle, wordperch.ui.screens.i18n.stringResource(wordperch.ui.screens.resources.Res.string.language_note)) {
                Option(languageTitle, Trailing.Next(languages.firstOrNull { it.first == chosenLanguage }?.second ?: deviceLanguage) {
                    ui.pick = Pick(languageTitle, languages, chosenLanguage) { model.chooseLanguage(it.takeIf { tag -> tag != "device" }) }
                })
            }
            Group(stringResource(Res.string.settings_navigation)) {
                Option(stringResource(Res.string.settings_open_on), Trailing.Next(startOptions.firstOrNull { it.first == style.start }?.second ?: stringResource(Res.string.settings_home)) {
                    ui.pick = Pick(tr(Res.string.settings_open_on), startOptions, style.start) { change(style.copy(start = it)) }
                })
                Option(stringResource(Res.string.settings_show_labels), Trailing.Toggle(style.labels) { change(style.copy(labels = it)) })
                Option(stringResource(Res.string.settings_arrange_tabs), Trailing.Next { ui.page = Page(tr(Res.string.settings_arrange_tabs)) { ArrangeTabs(model) } })
                if (wp.isPhone) {
                    Option(stringResource(Res.string.settings_resume_tab), Trailing.Toggle(style.resume) { change(style.copy(resume = it)) })
                    if (style.resume && model.canAsk) Option(stringResource(Res.string.settings_ask_beside_resume), Trailing.Toggle(style.ask) { change(style.copy(ask = it)) })
                } else {
                    Option(stringResource(Res.string.settings_series_authors_tabs), Trailing.Toggle(style.libraryTabs) { change(style.copy(libraryTabs = it)) })
                    if (model.canAsk) Option(stringResource(Res.string.settings_ask_shortcut), Trailing.Toggle(style.ask) { change(style.copy(ask = it)) })
                }
            }
            Group(stringResource(Res.string.settings_player)) {
                PlayerPreview(style)
                Option(stringResource(Res.string.settings_compact_controls), Trailing.Toggle(style.compactPlayer) { change(style.copy(compactPlayer = it)) })
                if (!style.compactPlayer) Option(stringResource(Res.string.settings_show_cover), Trailing.Toggle(style.playerArt) { change(style.copy(playerArt = it)) })
                Option(stringResource(Res.string.settings_sentence_paused), Trailing.Toggle(style.sentence) { change(style.copy(sentence = it)) })
                Option(stringResource(Res.string.settings_ambient_colors), Trailing.Toggle(style.ambient) { change(style.copy(ambient = it)) })
            }
            Group(stringResource(Res.string.settings_notes)) {
                Option(stringResource(Res.string.settings_sort_by), Trailing.Next(style.noteOrder.label) {
                    ui.pick = Pick(tr(Res.string.settings_sort_by), NoteOrder.entries.map { it.name to it.label }, style.noteOrder.name) {
                        change(style.copy(noteOrder = NoteOrder.valueOf(it)))
                    }
                })
                Option(stringResource(Res.string.settings_compact_list), Trailing.Toggle(style.compactNotes) { change(style.copy(compactNotes = it)) })
                Option(stringResource(Res.string.settings_related_notes), Trailing.Toggle(style.connections) { change(style.copy(connections = it)) })
            }
            Group(stringResource(Res.string.settings_on_this_device)) {
                Option(stringResource(Res.string.settings_reset_personalization), Trailing.Next {
                    ui.confirm = Confirm(tr(Res.string.settings_reset_personalization_title), tr(Res.string.settings_reset_personalization_body), tr(Res.string.settings_reset)) {
                        change(Appearance())
                    }
                })
            }
        })
        // Intelligence, Ask and X-Ray settings only matter while the owner lets this reader use them.
        val asks = model.canAsk
        if (asks) add(Category("Intelligence", stringResource(Res.string.settings_section_intelligence), WpIcons.sparkles, if (tvSession != null) stringResource(Res.string.settings_on_this_server) else stringResource(Res.string.settings_intelligence_summary)) {
            intelligence()
        })
        add(Category(if (asks) "Voice and Ask" else "Voice", stringResource(if (asks) Res.string.settings_section_voice_ask else Res.string.settings_section_voice), WpIcons.mic, null) {
            var rate by remember { mutableStateOf(store.get("listen.rate")?.toFloatOrNull()?.takeIf { it in listenRates } ?: 1.0f) }
            val speaker = model.platform.speaker
            var speaking by remember { mutableStateOf(false) }
            var failed by remember { mutableStateOf(false) }
            DisposableEffect(speaker) { onDispose { if (speaking) speaker?.stop() } }
            Group(stringResource(Res.string.settings_listen), if (asks) stringResource(Res.string.settings_listen_note_ask) else stringResource(Res.string.settings_listen_note)) {
                if (speaker == null || speaker.unavailable || failed)
                    Option(stringResource(Res.string.settings_speech_unavailable), Trailing.None, stringResource(Res.string.settings_speech_unavailable_note))
                else Option(stringResource(Res.string.settings_voice_sample), Trailing.Action(if (speaking) stringResource(Res.string.settings_stop) else stringResource(Res.string.settings_play)) {
                    if (speaking) { speaking = false; speaker.stop() }
                    else {
                        speaking = true
                        speaker.speak(tr(Res.string.settings_voice_sample_text),
                            rate, store.get("listen.voice"), deviceOnly = false, onWord = { _, _ -> }) { complete ->
                            failed = speaking && !complete
                            speaking = false
                        }
                    }
                })
                Option(stringResource(Res.string.settings_speed), Trailing.Next(speedLabel(rate)) {
                    ui.pick = Pick(tr(Res.string.settings_speed), listenRates.map { "$it" to speedLabel(it) }, "$rate") { store.put("listen.rate", it); rate = it.toFloat() }
                })
            }
            if (asks) Group(stringResource(Res.string.settings_ask), stringResource(Res.string.settings_ask_note)) {
                Option(stringResource(Res.string.settings_speak_question), Trailing.Value(if (model.platform.canListen) stringResource(Res.string.settings_mic_ready) else stringResource(Res.string.settings_type_instead)),
                    if (model.platform.canListen) stringResource(Res.string.settings_speak_question_note) else stringResource(Res.string.settings_no_speech_input))
                Option(stringResource(Res.string.settings_keep_ask_history), Trailing.Next(askKeep) {
                    ui.pick = Pick(tr(Res.string.settings_keep_ask_history), keepDays(), server["ask.keepDays", "90"]) { server.set("ask.keepDays", it) }
                })
                if (reader != null) Option(stringResource(Res.string.settings_clear_ask_history), Trailing.Next(data?.let { pluralStringResource(Res.plurals.settings_questions, it.asks, count(it.asks)) }) {
                    ui.confirm = Confirm(tr(Res.string.settings_clear_ask_history_title), tr(Res.string.settings_clear_ask_history_body), tr(Res.string.settings_clear)) {
                        client?.clearAskHistory(); server.refresh()
                    }
                })
            }
        })
        add(Category("Notes and export", stringResource(Res.string.settings_section_notes), WpIcons.notebookPen, data?.let { count(it.notes + it.highlights) }) {
            Group(stringResource(Res.string.settings_on_server, model.serverName)) {
                Option(stringResource(Res.string.settings_notes), Trailing.Value(data?.notes?.let(::count) ?: "…"))
                Option(stringResource(Res.string.settings_highlights), Trailing.Value(data?.highlights?.let(::count) ?: "…"))
                Option(stringResource(Res.string.settings_open_notebook), Trailing.Next { model.tab("notebook") })
            }
            if (reader != null) Group(stringResource(Res.string.settings_take_it_with_you)) {
                ExportOption(model, client, ui, scope)
                if (model.platform.canPickFiles && model.permissions.upload) Option(stringResource(Res.string.settings_import_export), Trailing.Action(stringResource(Res.string.settings_import)) { importAll(model, client, ui, scope) },
                    stringResource(Res.string.settings_import_note))
            }
        })
        if (asks) add(Category("X-Ray and spoilers", stringResource(Res.string.settings_section_xray), WpIcons.scanText, null) {
            Group(stringResource(Res.string.settings_spoilers), stringResource(Res.string.settings_spoilers_note)) {
                Option(stringResource(Res.string.settings_xray), Trailing.Value(stringResource(Res.string.settings_up_to_chapter)), stringResource(Res.string.settings_xray_note))
                Option(stringResource(Res.string.settings_ask), Trailing.Value(stringResource(Res.string.settings_up_to_chapter)), stringResource(Res.string.settings_ask_spoilers_note))
            }
            Group(stringResource(Res.string.settings_server_ai)) {
                Option(stringResource(Res.string.settings_ai_log), Trailing.Next { ui.page = Page(tr(Res.string.settings_ai_log)) { AiLog(model, client, tvSession != null) } })
            }
        })
        when (val session = model.session) {
            is Session.Display -> add(Category("This TV", stringResource(Res.string.settings_this_tv), WpIcons.tv, stringResource(Res.string.settings_tv_paired)) {
                Group(stringResource(Res.string.settings_this_tv)) {
                    Option(session.device.name, Trailing.Action(stringResource(Res.string.settings_unpair)) { model.signOut() }, stringResource(Res.string.settings_this_tv_note))
                }
            })
            is Session.Reader -> add(Category("Devices", stringResource(Res.string.settings_section_devices), WpIcons.monitorSmartphone, devices?.size?.toString()) {
                Group(stringResource(Res.string.settings_paired_tvs)) {
                    val list = devices
                    when {
                        list == null -> Option(stringResource(Res.string.settings_checking_tvs), Trailing.None)
                        list.isEmpty() -> Option(stringResource(Res.string.settings_no_tvs), Trailing.None, stringResource(Res.string.settings_no_tvs_note))
                        else -> list.forEach { device ->
                            Option(device.name, Trailing.Next(stringResource(Res.string.settings_remote)) { model.open(Route.Remote(device.id, device.name)) },
                                stringResource(Res.string.settings_paired_tv_note))
                        }
                    }
                }
                if (!devices.isNullOrEmpty()) Group(stringResource(Res.string.settings_manage_access)) {
                    devices.orEmpty().forEach { device ->
                        Option(device.name, Trailing.Action(stringResource(Res.string.settings_unpair), ButtonKind.DIMMED) {
                            ui.confirm = Confirm(tr(Res.string.settings_unpair_title, device.name), tr(Res.string.settings_unpair_body), tr(Res.string.settings_unpair)) {
                                checkNotNull(client).removeDevice(device.id)
                                devices = devices?.filterNot { it.id == device.id }
                            }
                        })
                    }
                }
                Group(stringResource(Res.string.settings_connect_tv)) {
                    // The TV joins the list once it has collected its approval, a moment after this; look again until it's there.
                    ApprovePairing(model) {
                        client?.let { c ->
                            val before = devices?.size ?: 0
                            scope.launch {
                                repeat(10) {
                                    devices = runCatching { c.devices() }.getOrNull() ?: devices
                                    if ((devices?.size ?: 0) > before) return@launch
                                    kotlinx.coroutines.delay(1500)
                                }
                            }
                        }
                    }
                }
            })
            null -> Unit
        }
        add(Category("Notifications", stringResource(Res.string.settings_section_notifications), WpIcons.bell, stringResource(Res.string.settings_inbox)) {
            val alerts = model.alerts
            val here = deviceWord()
            val thisHere = thisDevice()
            val delivery = when {
                !model.platform.canAlert || !alerts.enabled -> stringResource(Res.string.settings_alerts_off_here, thisHere)
                else -> stringResource(Res.string.settings_alerts_on_here, thisHere)
            }
            Group(stringResource(Res.string.settings_inbox)) {
                Option(stringResource(Res.string.settings_open_inbox), Trailing.Next(model.inboxUnread.takeIf { it > 0 }?.let { pluralStringResource(Res.plurals.settings_inbox_new, it, it) }) { model.tab("inbox") }, delivery)
            }
            Group(stringResource(Res.string.settings_what_reaches_you), stringResource(Res.string.settings_what_reaches_you_note)) {
                for ((kind, label, _) in alerts.kinds) {
                    val key = "notify.$kind"
                    val value = server[key, "inbox"]
                    Option(label, Trailing.Next(alerts.routeChoices.first { it.first == value }.second) {
                        ui.pick = Pick(label, alerts.routeChoices, value) { server.set(key, it) }
                    })
                }
                val reminder = server["notify.reminder", "off"]
                Option(stringResource(Res.string.settings_reading_reminder), Trailing.Next(alerts.reminderChoices.first { it.first == reminder }.second.let {
                    if (reminder == "off") it else stringResource(Res.string.settings_reminder_phones, it)
                }) {
                    ui.pick = Pick(tr(Res.string.settings_reading_reminder), alerts.reminderChoices, reminder) { server.set("notify.reminder", it) }
                }, stringResource(Res.string.settings_reading_reminder_note))
            }
            Group(stringResource(Res.string.settings_quiet)) {
                val quiet = server["notify.quiet", "22-7"]
                Option(stringResource(Res.string.settings_quiet_hours), Trailing.Next(alerts.quietChoices.first { it.first == quiet }.second) {
                    ui.pick = Pick(tr(Res.string.settings_quiet_hours), alerts.quietChoices, quiet) { server.set("notify.quiet", it) }
                }, stringResource(Res.string.settings_quiet_hours_note))
                Option(stringResource(Res.string.settings_hold_alerts), Trailing.Toggle(server["notify.whileReading", "hold"] == "hold") { on ->
                    server.set("notify.whileReading", if (on) "hold" else "alert")
                }, stringResource(Res.string.settings_hold_alerts_note))
            }
            if (model.platform.canAlert) Group(stringResource(Res.string.settings_on_this_device), alerts.closedLine(here)) {
                Option(stringResource(Res.string.settings_alerts_toggle, thisHere), Trailing.Toggle(alerts.enabled) { on ->
                    scope.launch {
                        if (!alerts.enable(on)) ui.note = tr(Res.string.settings_alerts_blocked, thisHere)
                        else model.client?.let { alerts.sync(it) }
                    }
                })
                if (alerts.closed == "on") Option(stringResource(Res.string.settings_test_alert), Trailing.Next(null) {
                    scope.launch {
                        val sent = model.client?.let { alerts.test(it) } == true
                        ui.note = if (sent) tr(Res.string.settings_test_alert_sent)
                            else tr(Res.string.settings_test_alert_failed)
                    }
                }, stringResource(Res.string.settings_test_alert_note, thisHere))
            } else Group(stringResource(Res.string.settings_on_this_device)) {
                Option(if (wp.isTv) stringResource(Res.string.settings_tv_no_alerts) else stringResource(Res.string.settings_alerts), Trailing.None,
                    if (wp.isTv) stringResource(Res.string.settings_tv_no_alerts_note) else stringResource(Res.string.settings_no_alerts_note))
            }
        })
        add(Category("Accessibility", stringResource(Res.string.settings_section_accessibility), WpIcons.accessibility, listOfNotNull(
            stringResource(Res.string.settings_high_contrast).takeIf { model.mode == Mode.CONTRAST }, stringResource(Res.string.settings_larger_text).takeIf { scale > 1.01f }, stringResource(Res.string.settings_bold_text).takeIf { model.boldText },
        ).joinToString(", ").ifEmpty { null }) {
            Preview(look, scale)
            Group(stringResource(Res.string.settings_text)) {
                Option(stringResource(Res.string.settings_text_size), Trailing.None) { WpSegmented(textSizes.map { stringResource(it.first) }, textSizes.indexOf(size), { setScale(textSizes[it].second) }) }
                Option(stringResource(Res.string.settings_bold_text), Trailing.Toggle(model.boldText) { model.boldText(it) }, stringResource(Res.string.settings_bold_text_note))
            }
            Group(stringResource(Res.string.settings_reading_text)) {
                TypefaceOption(look, ui, stringResource(Res.string.settings_reading_font))
                LayoutOption(look, PageLayout.lineSpacing, ui)
                LayoutOption(look, PageLayout.letters, ui)
                LayoutOption(look, PageLayout.words, ui)
            }
            Group(stringResource(Res.string.settings_seeing_motion)) {
                Option(stringResource(Res.string.settings_increase_contrast), Trailing.Toggle(model.mode == Mode.CONTRAST) { model.setTheme(if (it) Mode.CONTRAST else Mode.DARK) },
                    stringResource(Res.string.settings_increase_contrast_note))
                Option(stringResource(Res.string.settings_reduce_transparency), Trailing.Toggle(model.access.solid) { model.access(model.access.copy(solid = it)) },
                    stringResource(Res.string.settings_reduce_transparency_note))
                Option(stringResource(Res.string.settings_focus_ring), Trailing.None, stringResource(Res.string.settings_focus_ring_note)) {
                    WpSegmented(listOf(stringResource(Res.string.settings_standard), stringResource(Res.string.settings_bold)), if (model.access.boldRing) 1 else 0, { model.access(model.access.copy(boldRing = it == 1)) })
                }
                if (model.systemReduceMotion) Option(stringResource(Res.string.settings_reduce_motion), Trailing.Value(stringResource(Res.string.common_on)),
                    stringResource(Res.string.settings_reduce_motion_system))
                else Option(stringResource(Res.string.settings_reduce_motion), Trailing.Toggle(model.reduceMotion) { model.reduceMotion(it) },
                    stringResource(Res.string.settings_reduce_motion_note))
            }
            Group(stringResource(Res.string.settings_focus_listen)) {
                Option(stringResource(Res.string.settings_words_at_a_time), Trailing.None) { WpSegmented(listOf("1", "2", "3"), look.focusWords - 1, { look.focusWords(it + 1) }) }
                Option(stringResource(Res.string.settings_top_speed), Trailing.Next(stringResource(Res.string.settings_words_a_minute, look.top)) {
                    ui.pick = Pick(tr(Res.string.settings_top_speed), focusSpeeds.map { "$it" to tr(Res.string.settings_words_a_minute, it) }, "${look.top}") { look.top(it.toInt()) }
                }, stringResource(Res.string.settings_top_speed_note))
                Option(stringResource(Res.string.settings_follow_voice), Trailing.Toggle(model.followVoice) { model.followVoice(it) },
                    stringResource(Res.string.settings_follow_voice_note))
            }
            Group(stringResource(Res.string.settings_screen_reader)) {
                Option(stringResource(Res.string.settings_detail), Trailing.None, stringResource(Res.string.settings_detail_note)) {
                    WpSegmented(listOf(stringResource(Res.string.settings_brief), stringResource(Res.string.settings_full)), if (model.access.fullDetail) 1 else 0, { model.access(model.access.copy(fullDetail = it == 1)) })
                }
            }
        })
        add(Category("Library and server", stringResource(Res.string.settings_section_library), WpIcons.server, model.serverName) {
            Group(stringResource(Res.string.settings_server)) {
                Option(stringResource(Res.string.settings_your_server), Trailing.Value(model.serverName), stringResource(Res.string.settings_your_server_note, host))
                // Server admin lives in the browser; its owner signs in there with the server's recovery code.
                if (model.platform.canAdminister) Option(stringResource(Res.string.settings_server_admin), Trailing.Next { model.open(Route.Admin()) },
                    stringResource(Res.string.settings_server_admin_note))
            }
            SavedHere(model, ui)
            // Libraries beside the server's own where each reader links their own account (#186). Not on a TV.
            if (reader != null && !wp.isTv) YourLibraries(model, ui)
            // A series shows the volumes the reader's library lacks (#136), unless they'd rather not see them. On every device.
            Group(stringResource(Res.string.settings_series)) {
                Option(stringResource(Res.string.settings_hide_missing_volumes), Trailing.Toggle(server["library.missingVolumes", "show"] == "hide") { on ->
                    server.set("library.missingVolumes", if (on) "hide" else "show")
                }, stringResource(Res.string.settings_hide_missing_volumes_note))
            }
            // Other e-reader apps read this reader's library over OPDS (#129). Made from a reader's own sign-in, never on a TV.
            if (reader != null && !wp.isTv) Group(stringResource(Res.string.settings_other_apps), stringResource(Res.string.settings_other_apps_note)) {
                Option(stringResource(Res.string.settings_reading_apps), Trailing.Next { ui.page = Page(tr(Res.string.settings_reading_apps)) { ReadingApps(model, ui) } },
                    stringResource(Res.string.settings_reading_apps_note))
            }
            // Plugins the owner approved from a registry run for a reader only once they turn them on (#95). Not on a TV.
            if (reader != null && !wp.isTv) Group(stringResource(Res.string.settings_your_plugins)) {
                Option(stringResource(Res.string.settings_plugins), Trailing.Next { ui.page = Page(tr(Res.string.settings_plugins)) { ReaderPlugins(model, ui) } },
                    stringResource(Res.string.settings_plugins_note))
            }
            // Each plugin with a settings view gets its own page here (#107), drawn from the plugin's data with the kit.
            PluginPages(model, ui)
            // The reader's automations send what they do to their notes app, Readwise, a webhook or a plugin (#108). Not on a TV.
            if (reader != null && !wp.isTv) Group(stringResource(Res.string.settings_your_automations), stringResource(Res.string.settings_automations_group_note)) {
                Option(stringResource(Res.string.settings_automations), Trailing.Next { ui.page = Page(tr(Res.string.settings_automations)) { Automations(model, ui) } },
                    stringResource(Res.string.settings_automations_note))
            }
            // The reader's own AI agents reach the library over MCP (#109), each with a token. Never made on a TV.
            if (reader != null && !wp.isTv && model.permissions.intelligence) Group(stringResource(Res.string.settings_your_agents), stringResource(Res.string.settings_agents_group_note)) {
                Option(stringResource(Res.string.settings_agents), Trailing.Next { ui.page = Page(tr(Res.string.settings_agents)) { AgentTokens(model, ui) } },
                    stringResource(Res.string.settings_agents_note))
            }
            // The reader's own scripts reach the library over the API with a scoped key (#149). Never made on a TV.
            if (reader != null && !wp.isTv) Group(stringResource(Res.string.settings_your_scripts), stringResource(Res.string.settings_your_scripts_note)) {
                Option(stringResource(Res.string.settings_api_keys), Trailing.Next { ui.page = Page(tr(Res.string.settings_api_keys)) { ApiKeys(model, ui) } },
                    stringResource(Res.string.settings_api_keys_note))
            }
            Group(stringResource(Res.string.settings_connection)) {
                Option(stringResource(Res.string.settings_use_other_server), Trailing.Action(stringResource(Res.string.settings_change), ButtonKind.DIMMED) {
                    ui.beforeLeaving(model, Departure.CHANGE_SERVER) {
                        ui.confirm = Confirm(tr(Res.string.settings_change_server_title), tr(Res.string.settings_change_server_body, model.serverName), tr(Res.string.settings_change)) {
                            model.forgetServer()
                        }
                    }
                }, stringResource(Res.string.settings_use_other_server_note))
            }
        })
        add(Category("Privacy", stringResource(Res.string.settings_section_privacy), WpIcons.shieldCheck, stringResource(Res.string.settings_privacy_summary)) {
            YourData(model, client, data, askKeep, server, ui, scope, reader != null)
        })
        add(Category("Connected accounts", stringResource(Res.string.settings_section_accounts), WpIcons.link, "Kavita") {
            ServerAccounts(model, ui)
        })
        if (reader != null) add(Category("Account", stringResource(Res.string.settings_account), WpIcons.user, null) {
            Group(stringResource(Res.string.settings_account)) {
                Option(reader.profile.name, Trailing.Action(stringResource(Res.string.settings_sign_out), ButtonKind.SECONDARY) {
                    ui.beforeLeaving(model, Departure.SIGN_OUT) { model.signOut() }
                }, stringResource(Res.string.settings_signed_in_kavita))
            }
            if (model.platform.canBrowserSignIn) ProviderSignIn(model, client)
            Group(stringResource(Res.string.settings_remove_profile), stringResource(Res.string.settings_remove_profile_note)) {
                Option(stringResource(Res.string.settings_delete_profile), Trailing.Next { deleteProfile(model, client, ui) }, stringResource(Res.string.settings_delete_profile_note), danger = true)
            }
        })
        // A TV holds no reader sign-in of its own: its Account says whose library it shows, and how to change that.
        if (reader == null && model.session is Session.Display) add(Category("Account", stringResource(Res.string.settings_account), WpIcons.user, null) {
            Group(stringResource(Res.string.settings_account)) {
                Option(model.readerName?.takeIf { it.isNotBlank() } ?: stringResource(Res.string.settings_tv_reader),
                    Trailing.Value(stringResource(Res.string.settings_shown_here)), stringResource(Res.string.settings_tv_reader_note))
                Option(stringResource(Res.string.settings_show_other_library), Trailing.Action(stringResource(Res.string.settings_pair_again), ButtonKind.SECONDARY) { model.signOut() },
                    stringResource(Res.string.settings_show_other_library_note))
            }
        })
        add(Category("About", stringResource(Res.string.settings_section_about), WpIcons.circleQuestionMark, AppVersion, heading = stringResource(Res.string.settings_help_about)) {
            Group(stringResource(Res.string.settings_explore)) {
                Option(stringResource(Res.string.settings_ask_about_book), Trailing.Next { ui.page = Page(tr(Res.string.settings_explore)) { NewFeatures(model) } }, stringResource(Res.string.settings_ask_about_book_note))
                // Search in book is on phone, tablet and web; a remote has no good way to type a search.
                if (!wp.isTv) Option(stringResource(Res.string.settings_search_in_book), Trailing.Next { ui.page = Page(tr(Res.string.settings_explore)) { FeatureGuide() } }, stringResource(Res.string.settings_search_in_book_note))
                Option(stringResource(Res.string.settings_feature_guide), Trailing.Next { ui.page = Page(tr(Res.string.settings_feature_guide)) { FeatureGuide() } }, stringResource(Res.string.settings_feature_guide_note))
            }
            Group(stringResource(Res.string.settings_help)) {
                Option(stringResource(Res.string.settings_getting_started), Trailing.Next { ui.page = Page(tr(Res.string.settings_getting_started)) { GettingStarted(model) } }, stringResource(Res.string.settings_getting_started_note))
                when {
                    wp.isTv -> Option(stringResource(Res.string.settings_your_remote), Trailing.Next { ui.page = Page(tr(Res.string.settings_your_remote)) { HowTo(remoteHelp) } })
                    wp.device == wordperch.ui.tokens.Device.WEB -> Option(stringResource(Res.string.settings_keyboard_shortcuts), Trailing.Next { ui.page = Page(tr(Res.string.settings_keyboard_shortcuts)) { HowTo(keyHelp) } })
                    else -> Option(stringResource(Res.string.settings_gestures), Trailing.Next { ui.page = Page(tr(Res.string.settings_gestures)) { HowTo(touchHelp) } })
                }
            }
            Group(stringResource(Res.string.settings_feedback)) {
                Option(stringResource(Res.string.settings_tell_admin), Trailing.Next { ui.feedback = "idea" }, stringResource(Res.string.settings_tell_admin_note))
                Option(stringResource(Res.string.settings_report_book), Trailing.Next { ui.note = tr(Res.string.settings_report_book_how) },
                    stringResource(Res.string.settings_report_book_note))
            }
            Group("WordPerch") {
                val release = key(client) { rememberLoad { client?.release() } }
                val line = versionLine(AppBuild, AppVersion, (release.state as? Load.Ready)?.value, wp.device)
                Option(stringResource(Res.string.settings_version), Trailing.Value(line.value), line.detail)
                // A TV has no browser to open the page in.
                if (!wp.isTv && client != null) Option(stringResource(Res.string.settings_release_notes), Trailing.Next {
                    model.platform.openUrl(client.releaseNotesUrl())
                }, stringResource(Res.string.settings_release_notes_note))
                Option(stringResource(Res.string.settings_connected_to), Trailing.Value(host))
            }
            // Long-running work on the server (#150), read-only: the owner steers it from the admin in a browser.
            Group(stringResource(Res.string.settings_on_your_server)) { ServerWork(model) }
        })
        if (reader != null || tvSession != null) add(Category(YOUR_READING, stringResource(Res.string.settings_section_your_reading), WpIcons.history, reading.summary()) {
            YourReading(model, client, reading, ui)
        })
    }
    val phone = wp.isPhone
    val fromExplanation = model.fromExplanation
    var chosen by remember(fromExplanation) {
        mutableStateOf(when {
            fromExplanation -> categories.indexOfFirst { it.id == "Intelligence" }.takeIf { it >= 0 }
            phone -> null
            else -> 0
        })
    }
    val explanation: (() -> Unit)? = if (fromExplanation) ({ model.back() }) else null
    val name = reader?.profile?.name ?: model.readerName.orEmpty()
    val choose: (Int?) -> Unit = { chosen = it; ui.page = null }
    // Back (or Escape) closes what's open first: a sheet (its own Back layer, see Overlays), then a phone's section page.
    DisposableEffect(ui, phone, fromExplanation) {
        model.backStep = {
            when {
                ui.page != null -> { ui.page = ui.page?.parent; true }
                phone && chosen != null && !fromExplanation -> { choose(null); true }
                else -> false
            }
        }
        model.backStepWants = { ui.page != null || phone && chosen != null && !fromExplanation }
        onDispose { model.backStep = null; model.backStepWants = null }
    }
    LaunchedEffect(chosen) { model.settingsSection = chosen?.let { categories.getOrNull(it)?.id } }
    DisposableEffect(Unit) { onDispose { model.settingsSection = null } }
    LaunchedEffect(model.requestedSettingsSection) {
        val asked = model.requestedSettingsSection ?: return@LaunchedEffect
        model.requestedSettingsSection = null
        if (asked.isBlank()) {
            choose(if (phone) null else 0)
            return@LaunchedEffect
        }
        // A section by its name or the start of it ("voice", "Privacy", "xray"), as web addresses and tours give it.
        fun norm(s: String) = s.lowercase().filter { it.isLetter() }
        val want = norm(when {
            asked.equals("accounts", true) -> "connected accounts" // i18n-ignore: a section id
            asked.equals("stats", true) || asked.equals("goals", true) -> YOUR_READING
            else -> asked
        })
        (categories.indexOfFirst { norm(it.id) == want }.takeIf { it >= 0 }
            ?: categories.indexOfFirst { norm(it.id).startsWith(want) }.takeIf { it >= 0 })?.let(choose)
    }
    val review = ui.review
    val surface = Modifier.presentOnChange(chosen, ui.page, review, review?.items, review?.selected, ui.confirm)
    BoxWithConstraints(surface.fillMaxSize()) {
        if (wp.isTv) {
            TvSettings(categories, chosen ?: 0, { choose(it) }, ui, model.serverName)
        } else {
            // A tablet taskbar can draw its buttons above the reported inset. Keep the outer
            // margin outside both scroll viewports, including after resizing an open phone page.
            val margin = if (minOf(maxWidth, maxHeight) >= 600.dp) 40.dp else 0.dp
            val covered = ui.review != null || ui.confirm != null
            Box(Modifier.fillMaxSize().windowInsetsPadding(LocalSafeInsets.current ?: WindowInsets.safeDrawing)
                .then(if (covered) Modifier.clearAndSetSemantics { }.focusProperties { canFocus = false } else Modifier)
                .padding(bottom = margin)) {
                if (phone) PhoneSettings(categories, chosen, choose, name, ui, explanation) { model.tab("home") }
                else TabletSettings(categories, chosen ?: 0, { choose(it) }, name, ui, explanation)
            }
        }
        Overlays(ui, model, client, tvSession != null)
    }
}

/** A private build may supply a local voice preview. Ordinary clients have no voice bridge. */
val LocalVoicePreview = androidx.compose.runtime.staticCompositionLocalOf<(@Composable (WordPerchClient, String, () -> Unit) -> Unit)?> { null }

/* The accounts and keys the reader keeps on their server (#91): one row per secret, never its value or handle. */

internal fun CredentialStatus.stateLabel() = when (state) {
    "needs_relink" -> tr(Res.string.settings_credential_relink)
    "expired" -> tr(Res.string.settings_credential_expired)
    else -> tr(Res.string.settings_credential_linked)
}

@OptIn(kotlin.time.ExperimentalTime::class)
private fun nowSeconds() = kotlin.time.Clock.System.now().epochSeconds

/** When a secret was last used, as "5 min ago"; null when it never was. */
internal fun usedAgo(at: Long?, now: Long = nowSeconds()): String? {
    if (at == null) return null
    val s = (now - at).coerceAtLeast(0)
    return when {
        s < 60 -> tr(Res.string.settings_used_now)
        s < 3600 -> tr(Res.string.settings_used_minutes, s / 60)
        s < 86_400 -> tr(Res.string.settings_used_hours, s / 3600)
        s < 2 * 86_400 -> tr(Res.string.settings_used_yesterday)
        else -> tr(Res.string.settings_used_days, s / 86_400)
    }
}

/** A row's second line: "Linked · Last used 5 min ago". */
internal fun CredentialStatus.summary(now: Long = nowSeconds()) =
    tr(Res.string.settings_credential_summary, stateLabel(), usedAgo(lastUsedAt, now)?.let { tr(Res.string.settings_last_used, it) } ?: tr(Res.string.settings_not_used_yet))

/** What the reader is told a secret is for, on its page and when they type it in. */
private fun CredentialSlot.purpose() = when (provider) {
    "kavita" -> tr(Res.string.settings_purpose_kavita)
    "openrouter" -> tr(Res.string.settings_purpose_openrouter)
    "openai" -> tr(Res.string.settings_purpose_openai)
    "codex" -> tr(Res.string.settings_purpose_codex)
    else -> tr(Res.string.settings_purpose_other)
}

private fun CredentialStatus.slot() = CredentialSlot(kind, provider, method, title)

/** Providers that send passages off this server on the reader's own key, so ask first (#17). */
internal val CONSENT_PROVIDERS = setOf("openrouter", "openai")

/**
 * Whether a key needs the reader's approval with spend limits now (#17). OpenRouter's Free models only spends nothing
 * and asks only for the free models' terms (#157, #207); the approval waits until the reader turns it off.
 */
internal suspend fun needsKeyApproval(client: WordPerchClient, provider: String, readerId: String?): Boolean = runCatching {
    provider in CONSENT_PROVIDERS &&
        !(provider == "openrouter" && client.intelligence(false, null, readerId).settings.openRouterFreeOnly) &&
        client.consentTerms(provider).consent == null
}.getOrDefault(false)

/** Whether the reader allowed this key to be used, and their spend limits, on the key's own page. */
@Composable
private fun ConsentRow(client: WordPerchClient, ui: SettingsUi, provider: String) {
    val loaded = rememberLoad(client, provider, ui.consentFor, ui.vault) { client.consentTerms(provider) }
    val terms = (loaded.state as? Load.Ready)?.value
    val given = terms?.consent
    val detail = when {
        terms == null -> null
        given == null -> stringResource(Res.string.settings_consent_none)
        given.perTask != null && given.daily != null ->
            stringResource(Res.string.settings_consent_limits, wordperch.study.spendText(given.perTask!!, given.currency), wordperch.study.spendText(given.daily!!, given.currency))
        else -> stringResource(Res.string.settings_consent_set_limit, terms.label)
    }
    Group(null) {
        Option(stringResource(Res.string.settings_sending_text), if (terms == null) Trailing.None
            else Trailing.Next { ui.consentFor = provider }, detail ?: if (loaded.state is Load.Failed) stringResource(Res.string.settings_check_failed_later) else stringResource(Res.string.settings_checking))
    }
}

@Composable
private fun ConsentOverlay(model: AppModel, client: WordPerchClient, ui: SettingsUi, provider: String, modifier: Modifier) {
    val scope = rememberCoroutineScope()
    val loaded = rememberLoad(client, provider) { client.consentTerms(provider) }
    var busy by remember(provider) { mutableStateOf(false) }
    var message by remember(provider) { mutableStateOf<String?>(null) }
    val close = { if (!busy) ui.consentFor = null }
    when (val state = loaded.state) {
        is Load.Ready -> ProviderConsentSheet(state.value, busy, message,
            onAccept = { change ->
                busy = true
                scope.launch {
                    runCatching { client.allowProvider(provider, change) }
                        .onSuccess { ui.consentFor = null; ui.vault++; ui.note = if (state.value.consent == null) tr(Res.string.settings_allowed) else tr(Res.string.settings_limits_saved) }
                        .onFailure { e ->
                            message = when ((e as? ApiException)?.code) {
                                "intelligence_conflict" -> tr(Res.string.settings_changed_elsewhere)
                                else -> failure(e).message
                            }
                        }
                    busy = false
                }
            },
            onWithdraw = {
                busy = true
                scope.launch {
                    runCatching { client.withdrawProvider(provider) }
                        .onSuccess { ui.consentFor = null; ui.vault++; ui.note = tr(Res.string.settings_consent_withdrawn) }
                        .onFailure { e -> message = failure(e).message }
                    busy = false
                }
            },
            onDismiss = close, openUrl = { model.platform.openUrl(it) }, modifier = modifier)
        is Load.Failed -> WpSheet(stringResource(Res.string.settings_check_failed), modifier, onDismiss = close) {
            WpText(state.message, if (wp.isTv) 22f else 15f, wp.colors.text2, Modifier.fillMaxWidth())
            WpButton(stringResource(Res.string.common_try_again), { loaded.retry() }, Modifier.fillMaxWidth())
        }
        is Load.Loading -> WpSheet(stringResource(Res.string.settings_checking), modifier, onDismiss = close) { wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(120.dp)) }
    }
}

@Composable
private fun ServerAccounts(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val tv = model.isTv
    val display = model.session is Session.Display
    val loaded = rememberLoad(client, display, ui.vault) { client.credentials(display) }
    // AI accounts are one list under Intelligence (#27), and other libraries' under Library and server (#186); this page
    // keeps Kavita's.
    fun shown(kind: String, provider: String) = kind == "library" && !provider.startsWith("member-")
    val footer = when {
        tv -> stringResource(Res.string.settings_manage_elsewhere)
        model.canAsk -> stringResource(Res.string.settings_vault_note_ai)
        else -> stringResource(Res.string.settings_vault_note)
    }
    Group(stringResource(Res.string.settings_on_your_server), footer) {
        when (val state = loaded.state) {
            is Load.Loading -> Option(stringResource(Res.string.common_loading), Trailing.None)
            is Load.Failed -> Option(state.message, if (tv) Trailing.None else Trailing.Action(stringResource(Res.string.common_try_again)) { loaded.retry() })
            is Load.Ready -> {
                val list = state.value
                list.credentials.filter { shown(it.kind, it.provider) }.forEach { secret ->
                    val detail = secret.summary()
                    if (tv) Option(secret.title, Trailing.None, detail)
                    else Option(secret.title, Trailing.Next {
                        ui.page = Page(secret.title) {
                            // A slot only its provider's own sign-in writes, such as Codex's, can't be pasted into.
                            CredentialPage(model, ui, secret, replaceable = list.slots.any { it.kind == secret.kind && it.provider == secret.provider })
                        }
                    }, detail)
                }
                if (!tv) list.slots.filter { slot -> shown(slot.kind, slot.provider) && list.credentials.none { it.kind == slot.kind && it.provider == slot.provider } }
                    .forEach { slot -> Option(slot.title, Trailing.Action(stringResource(Res.string.settings_link)) { ui.secretFor = slot }, stringResource(Res.string.settings_not_linked)) }
            }
        }
    }
}

/**
 * Your libraries (#186): the other libraries where the owner lets each reader link their own account. What that account
 * sees there is what shows, and only for this reader. Hidden on a server with none, or one from before them.
 */
@Composable
private fun YourLibraries(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val loaded = rememberLoad(client, ui.libraries) {
        try { client.libraryAccounts() } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) { emptyList() }
    }
    val list = (loaded.state as? Load.Ready)?.value.orEmpty()
    if (list.isEmpty()) return
    Group(stringResource(Res.string.settings_your_libraries), stringResource(Res.string.settings_your_libraries_note)) {
        list.forEach { library ->
            when (library.state) {
                "linked" -> Option(library.name, Trailing.Next { ui.page = Page(library.name) { LibraryAccountPage(model, ui, library) } },
                    library.account?.let { stringResource(Res.string.settings_library_linked_as, it) } ?: stringResource(Res.string.settings_library_linked))
                "needs_relink" -> Option(library.name, Trailing.Action(stringResource(Res.string.settings_link_again)) { ui.libraryLink = library },
                    stringResource(Res.string.settings_library_relink_note, library.name))
                else -> Option(library.name, Trailing.Action(stringResource(Res.string.settings_link)) { ui.libraryLink = library }, stringResource(Res.string.settings_library_link_note))
            }
        }
    }
}

@Composable
private fun LibraryAccountPage(model: AppModel, ui: SettingsUi, library: LibraryAccount) {
    val client = model.client ?: return
    Group(null, stringResource(Res.string.settings_library_key_note, library.name)) {
        Option(stringResource(Res.string.settings_status), Trailing.Value(stringResource(Res.string.settings_library_linked)))
        library.account?.let { Option(stringResource(Res.string.settings_account), Trailing.Value(it)) }
        usedAgo(library.linkedAt)?.let { Option(stringResource(Res.string.settings_library_linked), Trailing.Value(it.replaceFirstChar(Char::uppercase))) }
    }
    Group(null) {
        Option(stringResource(Res.string.settings_replace_key), Trailing.Next { ui.libraryLink = library })
        Option(stringResource(Res.string.settings_unlink), Trailing.Next {
            ui.confirm = Confirm(tr(Res.string.settings_unlink_library_title, library.name),
                tr(Res.string.settings_unlink_library_body), tr(Res.string.settings_unlink)) {
                client.unlinkLibraryAccount(library.id)
                ui.page = null
                ui.libraries++
                ui.note = tr(Res.string.settings_unlinked_library, library.name)
            }
        }, danger = true)
    }
}

@Composable
private fun CredentialPage(model: AppModel, ui: SettingsUi, secret: CredentialStatus, replaceable: Boolean, note: String? = null) {
    val client = model.client ?: return
    val kavita = secret.provider == "kavita"
    val footer = when {
        note != null -> note
        replaceable && secret.state == "needs_relink" -> stringResource(Res.string.settings_credential_rejected, secret.title.substringBefore(' '))
        replaceable && secret.state == "expired" -> stringResource(Res.string.settings_credential_expired_note)
        else -> secret.slot().purpose()
    }
    Group(null, footer) {
        Option(stringResource(Res.string.settings_status), Trailing.Value(secret.stateLabel()))
        Option(stringResource(Res.string.settings_last_used_title), Trailing.Value(usedAgo(secret.lastUsedAt)?.replaceFirstChar(Char::uppercase) ?: stringResource(Res.string.settings_not_yet)))
        secret.label?.let { Option(stringResource(Res.string.settings_name), Trailing.Value(it)) }
    }
    if (replaceable && secret.provider in CONSENT_PROVIDERS) ConsentRow(client, ui, secret.provider)
    Group(null) {
        if (replaceable) Option(stringResource(Res.string.settings_replace), Trailing.Next { ui.secretFor = secret.slot() })
        Option(stringResource(Res.string.common_remove), Trailing.Next {
            ui.confirm = if (kavita) Confirm(tr(Res.string.settings_remove_kavita_title),
                tr(Res.string.settings_remove_kavita_body),
                tr(Res.string.common_remove)) {
                client.removeCredential(secret.handle)
                ui.page = null
                model.signOut()
            } else Confirm(tr(Res.string.settings_remove_credential_title, secret.title),
                tr(Res.string.settings_remove_credential_body, secret.title.substringBefore(' ')),
                tr(Res.string.common_remove)) {
                client.removeCredential(secret.handle)
                ui.page = null
                ui.vault++
                ui.note = tr(Res.string.settings_removed)
            }
        }, danger = true)
    }
}

/** Everything the Accounts and Permissions sections show: the server's AI accounts and the secrets the vault keeps. */
internal class AiOverview(val connections: AiConnections, val kept: List<CredentialStatus>)

@Composable
private fun rememberAiOverview(model: AppModel, ui: SettingsUi): Loaded<AiOverview>? {
    val client = model.client ?: return null
    val display = model.session is Session.Display
    return key(client, model.session, ui.aiReload, ui.vault) {
        rememberLoad {
            val connections = client.aiConnections()
            // An older server has no vault; the accounts it offers still show.
            val kept = try { client.credentials(display).credentials } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                catch (_: Exception) { emptyList() }
            AiOverview(connections, kept.filter { it.kind == "intelligence" })
        }
    }
}

/** A key or sign-in the vault keeps that no account the server offers covers any more, such as one the owner turned off. */
internal fun AiOverview.leftover() = kept.filter { secret ->
    connections.connections.none { it.provider == secret.provider || it.credential == "${secret.kind}/${secret.provider}" }
}

/** The routes a reader's own device still runs itself until the server covers them (#171); never one the server offers. */
internal fun deviceRoutes(accounts: PersonalAccounts?, overview: AiOverview?): List<Provider> {
    if (accounts == null || accounts.sampleOnly) return emptyList()
    // A provider the server offers, or whose key the vault already keeps, is never listed twice.
    val served = overview?.connections?.connections.orEmpty().map { it.provider }.toSet() + overview?.kept.orEmpty().map { it.provider }
    return Provider.entries.filter { it in accounts.supported && it.name.lowercase() !in served }
}

/**
 * Accounts (#27): one list of the reader's AI accounts. Rows from the server come first (#101, #91), then any route
 * this device still runs itself, marked "On this device", then a paired computer. A TV only shows them, with a QR
 * code the reader's phone scans to sign in there. Values and handles never appear.
 */
@Composable
private fun AiAccountsSection(model: AppModel, ui: SettingsUi, load: Loaded<AiOverview>, pairing: Boolean = false, planTrial: Boolean = false) {
    val client = model.client ?: return
    val overview = (load.state as? Load.Ready)?.value
    val tv = model.isTv || overview?.connections?.signInHere == false
    val reader = (model.session as? Session.Reader)?.profile
    val device = remember(model.server, reader?.id, model.platform) {
        if (model.isTv || reader == null) null else model.server?.let { model.platform.accounts(it, reader.id) }
    }
    // A QR code scanned on this phone: start that provider's sign-in here, as the same reader.
    val pending = model.pendingAiHandoff
    LaunchedEffect(pending, overview) {
        val (provider, reference) = pending ?: return@LaunchedEffect
        val state = overview ?: return@LaunchedEffect
        model.pendingAiHandoff = null
        if (tv) return@LaunchedEffect
        val connection = state.connections.connections.firstOrNull { it.provider == provider }
        if (connection == null) ui.note = tr(Res.string.settings_qr_stale)
        else ui.ai = AiSheetRequest(connection, reference = reference, reader = reader?.name)
    }
    // A TV's free-models QR code, scanned here: OpenCode → OpenRouter, with the disclosure open (#207).
    LaunchedEffect(model.pendingFreeTerms, overview) {
        if (!model.pendingFreeTerms || overview == null) return@LaunchedEffect
        model.pendingFreeTerms = false
        if (tv) return@LaunchedEffect
        val router = overview.connections.connections.firstOrNull { it.provider == "openrouter" && it.harness == OPENCODE }
        if (router == null) { ui.note = tr(Res.string.settings_opencode_off); return@LaunchedEffect }
        val parent = openCodePage(model, ui)
        ui.page = Page(router.label, parent = parent) { KeyAccount(model, ui, router.provider) }
        ui.freeTermsAsked = true
        ui.freeTerms = true
    }
    // A provider chosen in the chat's Connect an account (#211): open it where its sign-in or key lives.
    LaunchedEffect(model.pendingAiConnect, overview) {
        val provider = model.pendingAiConnect ?: return@LaunchedEffect
        val state = overview ?: return@LaunchedEffect
        model.pendingAiConnect = null
        if (tv) return@LaunchedEffect
        val connection = state.connections.connections.firstOrNull { it.provider == provider }
        when {
            connection == null -> ui.note = tr(Res.string.settings_account_withdrawn)
            connection.harness == OPENCODE -> {
                val parent = openCodePage(model, ui)
                ui.page = Page(connection.label, parent = parent) { KeyAccount(model, ui, connection.provider) }
            }
            connection.method == "paste_code" -> ui.page = Page(connection.label) { AiAccountPage(model, ui, connection.provider) }
            connection.method == "api_key" -> ui.page = Page(connection.label) { KeyAccount(model, ui, connection.provider) }
            connection.state != "connected" && connection.state != "not_for_you" -> ui.ai = AiSheetRequest(connection, reader = reader?.name)
        }
    }
    // A refused request's Review in Activity (#211): the key's page, with its approval and limits open.
    LaunchedEffect(model.pendingAiApproval, overview) {
        val provider = model.pendingAiApproval ?: return@LaunchedEffect
        val state = overview ?: return@LaunchedEffect
        model.pendingAiApproval = null
        if (tv) return@LaunchedEffect
        val offered = state.connections.connections.filter { it.provider == provider }
        val connection = offered.firstOrNull { it.state == "connected" } ?: offered.firstOrNull()
        if (connection == null) { ui.note = tr(Res.string.settings_account_withdrawn); return@LaunchedEffect }
        val parent = if (connection.harness == OPENCODE) openCodePage(model, ui) else null
        ui.page = Page(connection.label, parent = parent) { KeyAccount(model, ui, connection.provider) }
        // The approval is what's asked for, not the free models' notice the page may otherwise show first.
        ui.freeTermsAsked = true
        ui.consentFor = connection.provider
    }
    val routes = deviceRoutes(device, overview)
    val now = remember(overview) { kotlin.time.Clock.System.now().epochSeconds }
    val none = overview != null && overview.connections.connections.isEmpty() && overview.leftover().isEmpty() &&
        routes.isEmpty() && !(pairing && !tv)
    Group(stringResource(Res.string.settings_your_ai_accounts), when {
        none -> null
        tv -> stringResource(Res.string.settings_ai_accounts_note_tv)
        routes.isNotEmpty() -> stringResource(Res.string.settings_ai_accounts_note_device)
        else -> stringResource(Res.string.settings_ai_accounts_note)
    }) {
        when (val state = load.state) {
            is Load.Loading -> Option(stringResource(Res.string.common_loading), Trailing.None)
            is Load.Failed -> Option(stringResource(Res.string.settings_accounts_unavailable), if (tv) Trailing.None else Trailing.Action(stringResource(Res.string.common_try_again), run = load.retry), state.message)
            is Load.Ready -> {
                val view = state.value
                // Services OpenCode runs (#207) are one row: OpenCode, with each service on its page.
                val openCode = view.connections.connections.filter { it.harness == OPENCODE }
                if (openCode.isNotEmpty()) {
                    val connected = openCode.filter { it.state == "connected" }
                    Option("OpenCode", Trailing.Next(if (connected.isEmpty()) stringResource(Res.string.settings_not_connected) else connected.joinToString { it.label }) {
                        ui.page = openCodePage(model, ui)
                    }, stringResource(if (tv) Res.string.settings_opencode_note_tv else Res.string.settings_opencode_note))
                }
                for (connection in view.connections.connections) {
                    if (connection.harness == OPENCODE) continue
                    val key = connection.method == "api_key"
                    // A plan the reader signs in to at the provider has its own page (#155), on a TV too.
                    if (connection.method == "paste_code") {
                        Option(connection.label, Trailing.Next(aiAccountCategory(connection)) {
                            ui.page = Page(connection.label) { AiAccountPage(model, ui, connection.provider) }
                        }, aiRowNote(connection, now, tv))
                        continue
                    }
                    val trailing = when {
                        tv && connection.state == "connected" -> Trailing.None
                        // Listed so the reader knows it exists, with nothing to tap until it can serve them (#170).
                        connection.state == "not_for_you" -> Trailing.None
                        // A key has one page: adding it, its check, spending limits, features and Remove (#207).
                        !tv && key -> Trailing.Next(stringResource(keyState(connection.state))) { ui.page = Page(connection.label) { KeyAccount(model, ui, connection.provider) } }
                        tv -> Trailing.Action(stringResource(Res.string.settings_show_qr)) { ui.ai = AiSheetRequest(connection, qrOnly = true) }
                        connection.state == "connected" -> Trailing.Action(stringResource(Res.string.settings_disconnect), ButtonKind.DIMMED) { confirmDisconnect(client, ui, connection) }
                        connection.state == "unavailable" -> Trailing.Action(stringResource(Res.string.settings_retry), run = load.retry)
                        connection.state == "needs_sign_in" -> Trailing.Action(if (key) stringResource(Res.string.settings_replace_key) else stringResource(Res.string.settings_sign_in_again), ButtonKind.PRIMARY) {
                            ui.ai = AiSheetRequest(connection)
                        }
                        else -> Trailing.Action(if (key) stringResource(Res.string.settings_add_key) else stringResource(Res.string.settings_connect), ButtonKind.PRIMARY) { ui.ai = AiSheetRequest(connection) }
                    }
                    Option(connection.label, trailing, aiRowNote(connection, now, tv))
                }
                for (secret in view.leftover()) {
                    val note = stringResource(Res.string.settings_not_offered, secret.summary())
                    if (tv) Option(secret.title, Trailing.None, note)
                    else Option(secret.title, Trailing.Next {
                        ui.page = Page(secret.title) {
                            CredentialPage(model, ui, secret, replaceable = false,
                                note = stringResource(Res.string.settings_no_longer_offered, secret.title.substringBefore(' ')))
                        }
                    }, note)
                }
                if (device != null && reader != null) for (provider in routes) key(provider) { DeviceAccount(model, ui, provider, device, reader.id) }
                if (pairing && !tv) {
                    val title = if (planTrial) stringResource(Res.string.settings_personal_connections) else stringResource(Res.string.settings_try_connector)
                    Option(title, Trailing.Next {
                        ui.page = Page(title) { key(client, model.session) { PersonalConnections(model, client, ui, planTrial) } }
                    }, stringResource(if (planTrial) Res.string.settings_paired_computer_trial else Res.string.settings_paired_computer_sample))
                }
                if (none) Option(stringResource(Res.string.settings_none_available), Trailing.None, stringResource(Res.string.settings_none_available_note))
            }
        }
    }
}

/**
 * One plan's own page, such as Claude's (#155): what kind of account is signed in, never its email or name; Sign in
 * and Sign out; Scan to sign in, which a TV offers too; and the provider's own site. It reads the account again after
 * every change, so it always shows what the server holds.
 */
@Composable
private fun AiAccountPage(model: AppModel, ui: SettingsUi, provider: String) {
    val client = model.client ?: return
    val load = rememberAiOverview(model, ui) ?: return
    val overview = (load.state as? Load.Ready)?.value
    val connection = overview?.connections?.connections?.firstOrNull { it.provider == provider }
    val tv = model.isTv || overview?.connections?.signInHere == false
    val reader = (model.session as? Session.Reader)?.profile?.name
    if (connection == null) {
        Group(null) {
            when (load.state) {
                is Load.Loading -> Option(stringResource(Res.string.common_loading), Trailing.None)
                is Load.Failed -> Option(stringResource(Res.string.settings_account_unavailable), if (tv) Trailing.None else Trailing.Action(stringResource(Res.string.common_try_again), run = load.retry))
                else -> Option(stringResource(Res.string.settings_not_offered_title), Trailing.None, stringResource(Res.string.settings_owner_turned_off))
            }
        }
        return
    }
    val signedIn = connection.state in setOf("connected", "other_account")
    Group(null, stringResource(if (tv) Res.string.settings_ai_accounts_note_tv else Res.string.settings_plan_note)) {
        Option(stringResource(Res.string.settings_account), Trailing.Value(aiAccountCategory(connection)),
            if (connection.state == "other_account") stringResource(Res.string.settings_plan_other_account, connection.label) else null)
        if (!tv) {
            if (signedIn) Option(stringResource(Res.string.settings_sign_out_of, connection.label), Trailing.Action(stringResource(Res.string.settings_sign_out), ButtonKind.DIMMED) {
                confirmDisconnect(client, ui, connection)
            }, stringResource(Res.string.settings_on_all_devices))
            else Option(stringResource(Res.string.settings_sign_in_to, connection.label), Trailing.Action(stringResource(Res.string.options_account_sign_in), ButtonKind.PRIMARY) {
                ui.ai = AiSheetRequest(connection, reader = reader)
            }, stringResource(Res.string.settings_plan_sign_in_note, connection.domain))
        }
        if (!signedIn) Option(stringResource(Res.string.settings_scan_to_sign_in), Trailing.Next { ui.ai = AiSheetRequest(connection, qrOnly = true) },
            stringResource(if (tv) Res.string.settings_scan_note_tv else Res.string.settings_scan_note))
        if (!tv) Option(stringResource(Res.string.settings_open_named, connection.label), Trailing.Action(stringResource(Res.string.study_open)) {
            model.platform.openUrl("https://${connection.domain}") // i18n-ignore: a web address
        }, connection.domain)
    }
    if (connection.cost != null || connection.dataHandling != null) Group(stringResource(Res.string.settings_what_it_uses)) {
        connection.cost?.let { Option(stringResource(Res.string.settings_who_pays), Trailing.None, it) }
        connection.dataHandling?.let { Option(stringResource(Res.string.settings_what_it_receives), Trailing.None, it) }
    }
}

private fun confirmDisconnect(client: WordPerchClient, ui: SettingsUi, connection: AiConnection) {
    if (connection.method == "api_key") {
        ui.confirm = Confirm(tr(Res.string.settings_remove_key_title, connection.label),
            tr(Res.string.settings_remove_key_body, connection.label, connection.domain), tr(Res.string.common_remove)) {
            client.disconnectAi(connection.provider)
            ui.aiReload++
        }
        return
    }
    val plan = connection.method == "paste_code"
    ui.confirm = Confirm(tr(if (plan) Res.string.settings_sign_out_title else Res.string.settings_disconnect_title, connection.label),
        tr(Res.string.settings_disconnect_body, connection.label, connection.domain),
        tr(if (plan) Res.string.settings_sign_out else Res.string.settings_disconnect)) {
        val gone = client.disconnectAi(connection.provider)
        ui.aiReload++
        if (!gone.removed) ui.note = tr(Res.string.settings_disconnect_unconfirmed, connection.domain)
    }
}

/** A route this device still runs itself, until the server covers it (#171). Its page is the device's own controls. */
@Composable
private fun DeviceAccount(model: AppModel, ui: SettingsUi, provider: Provider, accounts: PersonalAccounts, reader: String) {
    var summary by remember(accounts, provider) { mutableStateOf<AccountSummary?>(null) }
    LaunchedEffect(accounts, provider) { summary = accounts.overview(provider) }
    val slot = summary?.slot ?: 0
    Option(provider.title, Trailing.Next {
        // This instance belongs to the open page. Disposing AccountControls cancels browser sign-in, so only do it on a real exit.
        val detail = movableContentOf {
            key(reader, accounts) { ProviderDetail(model, provider, accounts, slot) { ui.planInfo = true } }
        }
        ui.page = Page(provider.title) { detail() }
    }, stringResource(Res.string.settings_on_device_status, summary?.label ?: stringResource(Res.string.settings_checking)))
}

/**
 * Permissions (#27): what each feature may use, and for each AI account the server offers, what it may run, who pays
 * and what it receives, in the provider's own declared words (#17). Read-only on a TV.
 */
@Composable
private fun PermissionsSection(model: AppModel, ui: SettingsUi, load: Loaded<AiOverview>, byFeature: Pair<String, () -> Unit>?) {
    val tv = model.isTv
    val offered = (load.state as? Load.Ready)?.value?.connections?.connections.orEmpty()
        // An account that isn't for this reader (#170) may run nothing for them, so it has no permissions to show.
        .filter { it.tasks.isNotEmpty() && it.state != "not_for_you" }
    if (offered.isEmpty() && byFeature == null) return
    Group(stringResource(Res.string.settings_permissions), stringResource(Res.string.settings_permissions_note)) {
        byFeature?.let { (value, open) -> Option(stringResource(Res.string.settings_by_feature), Trailing.Next(value, open), stringResource(Res.string.settings_by_feature_note)) }
        for (connection in offered) {
            val note = permissionNote(connection)
            if (tv) Option(connection.label, Trailing.None, note)
            else Option(connection.label, Trailing.Next {
                ui.page = Page(connection.label) {
                    if (connection.method == "api_key") KeyAccount(model, ui, connection.provider) else AccountPermissions(model, ui, connection)
                }
            }, note)
        }
    }
}

/** "May run Explain, Recap and Quiz · Not connected", one account's line under Permissions. */
internal fun permissionNote(connection: AiConnection): String {
    val tasks = connection.tasks.map(::taskName)
    val list = when (tasks.size) {
        0 -> tr(Res.string.settings_runs_nothing)
        1 -> tasks[0]
        else -> tr(Res.string.settings_list_and, tasks.dropLast(1).joinToString(", "), tasks.last())
    }
    val runs = tr(Res.string.settings_may_run, list)
    return when (connection.state) {
        "connected" -> runs
        "needs_sign_in" -> tr(Res.string.settings_may_run_needs_sign_in, runs)
        else -> tr(Res.string.settings_may_run_not_connected, runs)
    }
}

/** The harness that runs a reader's own services, such as OpenRouter (#207, #157). */
private const val OPENCODE = "opencode"

private fun openCodePage(model: AppModel, ui: SettingsUi): Page = Page("OpenCode") { OpenCodeAccounts(model, ui) }

/** What a key's row offers in each of its states (#207). */
private fun keyState(state: String): StringResource = when (state) {
    "connected" -> Res.string.settings_key_connected
    "needs_sign_in" -> Res.string.settings_replace_key
    "unavailable" -> Res.string.settings_unavailable
    else -> Res.string.settings_add_your_key
}

/**
 * OpenCode (#207): it runs the reader's requests on their server with a service they connect. A service is a
 * subscription OpenCode supports, signed in to, or a service's API key; OpenRouter, with the reader's own key, is the
 * first. Each service has its own page; a TV shows a QR code for the phone instead.
 */
@Composable
private fun OpenCodeAccounts(model: AppModel, ui: SettingsUi) {
    val load = rememberAiOverview(model, ui) ?: return
    val tv = model.isTv
    val now = remember(load.state) { kotlin.time.Clock.System.now().epochSeconds }
    val services = ((load.state as? Load.Ready)?.value)?.connections?.connections.orEmpty().filter { it.harness == OPENCODE }
    // A TV shows whether free models' terms wait on the reader, and hands accepting them to the phone (#207).
    val termsNeeded = if (!tv) null else model.client?.let { client ->
        key(client, ui.aiReload, ui.freeTerms) {
            (rememberLoad { client.intelligence(false, null, (model.session as? Session.Reader)?.profile?.id) }.state as? Load.Ready)
                ?.value?.settings?.let { it.openRouterFreeOnly && it.openRouterFreeAcceptedAt == null }
        }
    }
    Group(stringResource(Res.string.settings_api_keys), stringResource(Res.string.settings_opencode_keys_note)) {
        when (load.state) {
            is Load.Loading -> Option(stringResource(Res.string.common_loading), Trailing.None)
            is Load.Failed -> Option(stringResource(Res.string.settings_services_failed), if (tv) Trailing.None else Trailing.Action(stringResource(Res.string.common_try_again), run = load.retry))
            else -> if (services.isEmpty()) Option(stringResource(Res.string.settings_none_offered), Trailing.None, stringResource(Res.string.settings_opencode_off))
        }
        for (connection in services.filter { it.method == "api_key" }) {
            val trailing = when {
                tv && connection.state == "connected" && connection.provider == "openrouter" && termsNeeded == true ->
                    Trailing.Action(stringResource(Res.string.settings_accept_on_phone), ButtonKind.PRIMARY) { ui.freeTerms = true }
                tv && connection.state == "connected" -> Trailing.None
                tv -> Trailing.Action(stringResource(Res.string.settings_show_qr)) { ui.ai = AiSheetRequest(connection, qrOnly = true) }
                else -> Trailing.Next(stringResource(keyState(connection.state))) { ui.page = Page(connection.label, parent = ui.page) { KeyAccount(model, ui, connection.provider) } }
            }
            Option(connection.label, trailing, aiRowNote(connection, now, tv))
        }
    }
    Group(stringResource(Res.string.settings_subscriptions), stringResource(Res.string.settings_subscriptions_note)) {
        val plans = services.filter { it.method != "api_key" }
        if (plans.isEmpty()) Option(stringResource(Res.string.settings_subscription_sign_in), Trailing.None, stringResource(Res.string.settings_subscriptions_none))
        for (connection in plans) Option(connection.label,
            if (tv) Trailing.Action(stringResource(Res.string.settings_show_qr)) { ui.ai = AiSheetRequest(connection, qrOnly = true) }
            else Trailing.Action(stringResource(if (connection.state == "connected") Res.string.settings_disconnect else Res.string.options_account_sign_in), ButtonKind.SECONDARY) {
                if (connection.state == "connected") confirmDisconnect(model.client ?: return@Action, ui, connection)
                else ui.ai = AiSheetRequest(connection)
            }, aiRowNote(connection, now, tv))
    }
}

/** What a reader's OpenRouter key uses with Free models only off (#207). */
internal val ZERO_RETENTION: String get() = tr(Res.string.settings_zero_retention)

/** The disclosure a reader accepts before OpenRouter's free models read anything (#207). */
internal val FREE_TERMS: String get() = tr(Res.string.settings_free_terms)

/** Where the TV's QR code takes the phone: this disclosure, on the reader's own phone (#207). */
internal fun freeTermsLink(server: String) = "${server.trimEnd('/')}/reader/?terms=openrouter"

/**
 * OpenRouter's free-models disclosure (#207). Accept records when; Not now leaves OpenRouter unusable, and says so. A TV
 * never accepts here: it shows the words and a QR code that opens this sheet on the reader's phone, and closes once
 * they accept there.
 */
@Composable
private fun FreeTermsSheet(model: AppModel, client: WordPerchClient, ui: SettingsUi, modifier: Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    val readerId = (model.session as? Session.Reader)?.profile?.id
    var saving by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    if (tv) LaunchedEffect(Unit) {
        while (true) {
            kotlinx.coroutines.delay(3000)
            val now = runCatching { client.intelligence(false, null, readerId).settings }.getOrNull() ?: continue
            if (now.openRouterFreeAcceptedAt != null || !now.openRouterFreeOnly) {
                ui.freeTerms = false; ui.aiReload++; ui.note = tr(Res.string.settings_free_terms_accepted_phone)
                return@LaunchedEffect
            }
        }
    }
    WpSheet(stringResource(Res.string.settings_free_terms_title), modifier) {
        WpText(FREE_TERMS, if (tv) 24f else 16f, c.text1, Modifier.fillMaxWidth(), lineHeight = 1.45f)
        if (tv) {
            WpText(stringResource(Res.string.settings_free_terms_scan), 20f, c.text2,
                Modifier.fillMaxWidth(), lineHeight = 1.4f)
            Box(Modifier.size(300.dp).clip(RoundedCornerShape(24.dp)).background(Color(0xFFF5F5F7)).padding(24.dp).align(Alignment.CenterHorizontally),
                contentAlignment = Alignment.Center) {
                wordperch.ui.kit.WpQrCode(freeTermsLink(model.server.orEmpty()), stringResource(Res.string.options_ai_qr_description), Modifier.fillMaxSize())
            }
            WpButton(stringResource(Res.string.options_consent_not_now), { ui.freeTerms = false }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
            return@WpSheet
        }
        WpText(stringResource(Res.string.settings_free_terms_until), 14f, c.text2,
            Modifier.fillMaxWidth(), lineHeight = 1.4f)
        problem?.let { WpText(it, 14f, c.error, Modifier.fillMaxWidth()) }
        WpButton(stringResource(if (saving) Res.string.common_saving else Res.string.notes_accept), {
            if (saving) return@WpButton
            saving = true
            scope.launch {
                try {
                    val state = client.intelligence(false, null, readerId)
                    client.changeIntelligence(IntelligenceChange(state.revision,
                        state.settings.copy(openRouterFreeAcceptedAt = kotlin.time.Clock.System.now().epochSeconds)), readerId)
                    ui.freeTerms = false; ui.aiReload++; ui.note = tr(Res.string.settings_free_terms_accepted)
                } catch (e: kotlinx.coroutines.CancellationException) {
                    throw e
                } catch (_: Throwable) {
                    problem = tr(Res.string.settings_free_terms_save_failed)
                } finally { saving = false }
            }
        }, Modifier.fillMaxWidth(), enabled = !saving)
        WpButton(stringResource(Res.string.options_consent_not_now), {
            ui.freeTerms = false
            ui.note = tr(Res.string.settings_free_terms_declined)
        }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
    }
}

/**
 * One key's page (#207), for a provider the reader pays with their own key, such as OpenRouter: add it (the provider
 * checks it first), what the check found, the spending limits WordPerch holds it to, which features use it, and Remove.
 * Reloads with the accounts list, so it follows a key added or removed from here.
 */
@Composable
private fun KeyAccount(model: AppModel, ui: SettingsUi, provider: String) {
    val client = model.client ?: return
    val load = rememberAiOverview(model, ui) ?: return
    val connection = ((load.state as? Load.Ready)?.value)?.connections?.connections?.firstOrNull { it.provider == provider }
    if (connection == null) {
        Group(null) {
            when (load.state) {
                is Load.Loading -> Option(stringResource(Res.string.common_loading), Trailing.None)
                is Load.Failed -> Option(stringResource(Res.string.settings_key_load_failed), Trailing.Action(stringResource(Res.string.common_try_again), run = load.retry),
                    stringResource(Res.string.settings_check_connection))
                else -> Option(stringResource(Res.string.settings_not_offered_title), Trailing.None, stringResource(Res.string.settings_key_owner_off))
            }
        }
        return
    }
    val now = remember(load.state) { kotlin.time.Clock.System.now().epochSeconds }
    Group(stringResource(Res.string.settings_your_key), if (connection.state == "signed_out") keyHelp(connection, adding = false) else null) {
        when (connection.state) {
            "connected" -> {
                Option(stringResource(Res.string.settings_key), Trailing.Action(stringResource(Res.string.common_remove), ButtonKind.DIMMED) { confirmDisconnect(client, ui, connection) },
                    connection.lastUsedAt?.let { stringResource(Res.string.settings_key_checked_used, connection.label, ago(it, now)) }
                        ?: stringResource(Res.string.settings_key_checked_unused, connection.label))
                Option(stringResource(Res.string.settings_replace_key), Trailing.Action(stringResource(Res.string.settings_replace)) { ui.ai = AiSheetRequest(connection) },
                    stringResource(Res.string.settings_replace_key_note))
            }
            "needs_sign_in" -> {
                Option(stringResource(Res.string.settings_key), Trailing.Action(stringResource(Res.string.settings_replace_key), ButtonKind.PRIMARY) { ui.ai = AiSheetRequest(connection) },
                    stringResource(Res.string.settings_key_rejected, connection.label))
                Option(stringResource(Res.string.settings_remove_key), Trailing.Action(stringResource(Res.string.common_remove), ButtonKind.DIMMED) { confirmDisconnect(client, ui, connection) })
            }
            "unavailable" -> Option(stringResource(Res.string.settings_key), Trailing.Action(stringResource(Res.string.common_try_again), run = load.retry),
                stringResource(Res.string.settings_key_check_unavailable))
            else -> {
                Option(stringResource(Res.string.settings_key), Trailing.Action(stringResource(Res.string.settings_add_your_key), ButtonKind.PRIMARY) { ui.ai = AiSheetRequest(connection) },
                    stringResource(Res.string.settings_key_not_added))
                if (connection.provider == "openrouter")
                    Option(stringResource(Res.string.settings_get_key), Trailing.Action("openrouter.ai") { model.platform.openUrl(OPENROUTER_KEYS) }, // i18n-ignore: a web address
                        stringResource(Res.string.settings_get_key_note))
            }
        }
    }
    // The spending limits WordPerch holds the key to (#17), once there's a key to hold.
    // OpenRouter's shows under Free models, only while that is off: a free request spends nothing (#157).
    if (connection.provider in CONSENT_PROVIDERS && connection.provider != "openrouter" && connection.state != "signed_out")
        ConsentRow(client, ui, connection.provider)
    AccountFeatures(model, ui, connection)
    Group(null) {
        connection.cost?.let { Option(stringResource(Res.string.settings_who_pays), Trailing.None, it) }
        connection.dataHandling?.let { Option(stringResource(Res.string.settings_what_it_receives), Trailing.None, it) }
        Option(stringResource(Res.string.settings_private_books), Trailing.None, stringResource(Res.string.settings_private_books_never_sent, connection.label))
    }
}

/** Which features use this account (#191), one tap to use it for all of them, and By feature for the rest. */
@Composable
private fun AccountFeatures(model: AppModel, ui: SettingsUi, connection: AiConnection) {
    val client = model.client ?: return
    val readerId = (model.session as? Session.Reader)?.profile?.id
    val scope = rememberCoroutineScope()
    val load = key(client, model.session, ui.aiReload) { rememberLoad { client.intelligence(false, null, readerId) } }
    var saved by remember(client, model.session, ui.aiReload) { mutableStateOf<IntelligenceState?>(null) }
    var saving by remember { mutableStateOf(false) }
    val state = saved ?: (load.state as? Load.Ready)?.value ?: return
    val choice = "account:${connection.provider}"
    fun save(next: wordperch.study.IntelligencePreferences, done: String? = null) {
        if (saving) return
        saving = true
        scope.launch {
            try {
                saved = client.changeIntelligence(IntelligenceChange(state.revision, next), readerId)
                done?.let { ui.note = it }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Throwable) {
                load.retry()
                ui.note = tr(Res.string.settings_choice_save_failed)
            } finally { saving = false }
        }
    }
    // OpenRouter's free models (#207): on unless the reader turns it off, and the trade-off always in view. While it's
    // on, nothing runs until the reader accepts the disclosure; it is shown once a key is added, and can be withdrawn.
    if (connection.provider == "openrouter") {
        val free = state.settings.openRouterFreeOnly
        val accepted = state.settings.openRouterFreeAcceptedAt
        LaunchedEffect(free, accepted, connection.state, ui.ai, ui.consentFor) {
            if (free && accepted == null && connection.state == "connected" && ui.ai == null && ui.consentFor == null && !ui.freeTermsAsked) {
                ui.freeTermsAsked = true
                ui.freeTerms = true
            }
        }
        Group(stringResource(Res.string.settings_free_models), if (free) wordperch.ui.screens.setup.FREE_TRADE_OFF else ZERO_RETENTION) {
            Option(stringResource(Res.string.settings_free_models_only), Trailing.Toggle(free) { on ->
                save(state.settings.copy(openRouterFreeOnly = on))
                // Off, the key may spend: it waits for the reader's approval and limits, asked for here (#17).
                if (!on) scope.launch {
                    if (runCatching { client.consentTerms("openrouter").consent == null }.getOrDefault(false)) ui.consentFor = "openrouter"
                }
            },
                stringResource(if (free) Res.string.settings_free_only_on_note else Res.string.settings_free_only_off_note))
            if (free) {
                Option(stringResource(Res.string.settings_free_terms_row), if (accepted != null)
                    Trailing.Action(stringResource(if (saving) Res.string.common_saving else Res.string.settings_withdraw), ButtonKind.DIMMED) {
                        save(state.settings.copy(openRouterFreeAcceptedAt = null), tr(Res.string.settings_free_terms_withdrawn))
                    } else Trailing.Action(stringResource(Res.string.settings_review), ButtonKind.PRIMARY) { ui.freeTerms = true },
                    if (accepted != null) stringResource(Res.string.settings_free_terms_accepted_ago, ago(accepted, kotlin.time.Clock.System.now().epochSeconds))
                    else stringResource(Res.string.settings_free_terms_not_accepted))
                Option(stringResource(Res.string.settings_free_model), Trailing.Next(state.settings.openRouterFreeModel ?: stringResource(Res.string.settings_servers_choice)) {
                    val back = ui.page
                    ui.page = Page(tr(Res.string.settings_free_model), parent = back) { FreeModelPage(model, ui, state.settings.openRouterFreeModel) { chosen ->
                        save(state.settings.copy(openRouterFreeModel = chosen), tr(Res.string.settings_saved))
                        ui.page = back
                    } }
                })
            }
        }
        // Off, the key may spend: the reader's approval and spending limits (#17).
        if (!free && connection.state != "signed_out") ConsentRow(client, ui, connection.provider)
    }
    // A service OpenCode runs has features once the server can answer with it (#157); until then, the key waits.
    val option = state.models.firstOrNull { it.id == choice }
    if (option == null) {
        if (connection.harness == OPENCODE) Group(stringResource(Res.string.settings_features)) {
            Option(stringResource(Res.string.settings_not_yet), Trailing.None, stringResource(Res.string.settings_opencode_not_ready))
        }
        return
    }
    val tasks = readingTasks.filter { it in option.tasks }
    if (tasks.isEmpty()) return
    val ready = option.status == "ready"
    val using = tasks.filter { state.settings.tasks[it] == choice }
    Group(stringResource(Res.string.settings_features), if (ready) stringResource(Res.string.settings_features_note_ready, connection.label)
        else stringResource(Res.string.settings_features_note_add)) {
        for (task in tasks) Option(taskName(task), Trailing.Value(when {
            task in using -> connection.label
            else -> state.settings.tasks[task]?.let(state::nameOf) ?: stringResource(Res.string.settings_not_set)
        }))
        if (ready && using.size < tasks.size) Option(stringResource(Res.string.settings_use_for_every_feature, connection.label),
            Trailing.Action(stringResource(if (saving) Res.string.common_saving else Res.string.settings_use_for_all), ButtonKind.PRIMARY) {
                save(state.settings.copy(tasks = state.settings.tasks + tasks.associateWith { choice }))
            }, pluralStringResource(Res.plurals.settings_features_list, tasks.size, tasks.size, tasks.joinToString(", ") { taskName(it) }))
        Option(stringResource(Res.string.settings_by_feature), Trailing.Next { ui.page = Page(tr(Res.string.settings_by_feature), parent = ui.page) { IntelligenceSettings(model, ui, features = true) } },
            stringResource(Res.string.settings_choose_model_each))
    }
}

/**
 * The reader's own free model (#207), or their server's choice. Only a `:free` model can be chosen here, so free models
 * only stays free.
 */
@Composable
private fun FreeModelPage(model: AppModel, ui: SettingsUi, current: String?, choose: (String?) -> Unit) {
    val c = wp.colors
    val text = rememberTextFieldState(current.orEmpty())
    val typed = text.text.toString().trim()
    val valid = FREE_MODEL.matches(typed)
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        WpText(stringResource(Res.string.settings_free_model_intro), 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
        WpField(text, stringResource(Res.string.settings_free_model_hint), Modifier.fillMaxWidth(), icon = null)
        if (typed.isNotEmpty() && !valid) WpText(stringResource(Res.string.settings_free_model_invalid), 14f, c.error, Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton(stringResource(Res.string.settings_use_this_model), { choose(typed) }, enabled = valid && typed != current)
            WpButton(stringResource(Res.string.settings_find_free_models), { model.platform.openUrl(wordperch.ui.screens.setup.FREE_MODELS_PAGE) },
                kind = ButtonKind.SECONDARY, icon = WpIcons.externalLink)
        }
        if (current != null) WpButton(stringResource(Res.string.settings_use_servers_choice), { choose(null) }, kind = ButtonKind.SECONDARY)
    }
}

private val FREE_MODEL = Regex("[a-zA-Z0-9][a-zA-Z0-9_.-]*/[a-zA-Z0-9][a-zA-Z0-9_.-]*:free")

@Composable
private fun AccountPermissions(model: AppModel, ui: SettingsUi, connection: AiConnection) {
    Group(stringResource(Res.string.settings_may_run_title), stringResource(Res.string.settings_may_run_note)) {
        for (task in connection.tasks) Option(taskName(task), Trailing.None)
    }
    // A kept key sends nothing until the reader allows it, once, with their spend limits (#17).
    val client = model.client
    if (client != null && connection.method == "api_key" && connection.provider in CONSENT_PROVIDERS && connection.state != "signed_out")
        ConsentRow(client, ui, connection.provider)
    Group(null) {
        connection.cost?.let { Option(stringResource(Res.string.settings_who_pays), Trailing.None, it) }
        connection.dataHandling?.let { Option(stringResource(Res.string.settings_what_it_receives), Trailing.None, it) }
        Option(stringResource(Res.string.settings_private_books), Trailing.None, stringResource(Res.string.settings_private_books_note, connection.label))
    }
}

/**
 * Usage (#27, #52): the reader's own totals and limits, then their recent requests and any whose charge is unconfirmed.
 * Calm at every level: a warning from 80 % and a plain stop at the limit, each saying what still works. Never on a
 * shared screen: the server sends no totals to a paired TV.
 */
@Composable
private fun UsageSection(model: AppModel, ui: SettingsUi, state: IntelligenceState) {
    if (model.isTv) return
    val usage = state.usage
    val unknown = state.recent.count { it.state == "unknown" }
    val planUnknown = state.recent.any { it.needsPlanReview }
    val limited = usage != null && (usage.limits.daily != null || usage.limits.monthly != null)
    val footer = when {
        planUnknown -> stringResource(Res.string.settings_usage_plan_unknown)
        usage?.limitNote() != null -> usage.limitNote()
        limited -> stringResource(Res.string.settings_usage_limited)
        state.recent.any { it.destination == "openai" } -> stringResource(Res.string.settings_usage_plan)
        else -> stringResource(Res.string.settings_usage_note)
    }
    Group(stringResource(Res.string.settings_usage), footer) {
        if (usage != null) {
            @Composable fun window(label: String, n: Int, limit: Int?) {
                val bar: (@Composable () -> Unit)? = limit?.let { { LimitBar(n.toFloat() / it) } }
                Option(label, Trailing.Value(used(n, limit)), below = bar)
            }
            window(stringResource(Res.string.settings_last_24_hours), usage.day, usage.limits.daily)
            window(stringResource(Res.string.settings_last_30_days), usage.month, usage.limits.monthly)
            if (usage.costs.isNotEmpty()) Option(stringResource(Res.string.settings_reported_cost), Trailing.Value(usage.costs.joinToString(", ") { it.label() }),
                stringResource(Res.string.settings_reported_cost_note))
            if (usage.unpriced > 0) Option(stringResource(Res.string.settings_cost_unknown), Trailing.Value(count(usage.unpriced.toLong())),
                stringResource(Res.string.settings_cost_unknown_note))
        }
        Option(stringResource(Res.string.settings_recent_activity), Trailing.Next(when {
            planUnknown -> stringResource(Res.string.settings_review_usage)
            unknown > 0 -> stringResource(Res.string.settings_to_check, unknown)
            state.recent.isEmpty() -> null
            else -> state.recent.size.toString()
        }) {
            ui.page = Page(tr(Res.string.settings_recent_activity)) {
                key(model.client, model.session) { RecentActivity(model) }
            }
        })
    }
}

@Composable
private fun IntelligenceSettings(model: AppModel, ui: SettingsUi, features: Boolean = false) {
    val client = model.client ?: return
    val voice = LocalVoicePreview.current
    val readerId = (model.session as? Session.Reader)?.profile?.id
    if (voice != null && !features && !model.isTv && readerId != null) {
        key(model.session, client) {
            voice(client, readerId) {
                model.settingsSection = null
                model.tab("home")
            }
        }
        return
    }
    val display = model.session is Session.Display
    val scope = rememberCoroutineScope()
    val origin = if (!features && model.fromExplanation && !model.isTv && readerId != null) model.studyReturn else null
    val load = key(client, model.session, origin?.book) {
        rememberLoad { client.intelligence(display, origin?.book, readerId) }
    }
    var saved by remember(client, model.session) { mutableStateOf<IntelligenceState?>(null) }
    var saving by remember { mutableStateOf(false) }
    val fetched = (load.state as? Load.Ready)?.value
    val state = saved ?: fetched
    if (state == null) {
        val problem = load.state as? Load.Failed
        if (origin == null && !features && problem != null && !problem.profileChanged) rememberAiOverview(model, ui)?.let { AiAccountsSection(model, ui, it) }
        if (problem != null) Group(null) {
            if (problem.profileChanged) Option(stringResource(Res.string.settings_profile_changed), Trailing.Action(stringResource(Res.string.settings_retry), run = load.retry), problem.message)
            else if (origin != null) Option(stringResource(Res.string.settings_privacy_unavailable), Trailing.Action(stringResource(Res.string.settings_retry), run = load.retry),
                stringResource(Res.string.settings_privacy_unavailable_note))
            else Option(stringResource(Res.string.settings_models_unavailable), Trailing.Action(stringResource(Res.string.settings_retry), run = load.retry), stringResource(Res.string.settings_models_unavailable_note))
        } else wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(68.dp))
        return
    }
    // A preferences PATCH has no book scope. Its defaults must never reset the book switch.
    if (origin != null && readerId != null && fetched != null)
        BookPrivacyControl(client, readerId, origin.book, wordperch.study.BookPrivacy(fetched.bookRevision, fetched.bookPrivate), origin.bookTitle)
    val prefs = state.settings
    if (state.pairingAvailable && !features && !display && !model.isTv) {
        val owner = (model.session as? Session.Reader)?.profile?.id
        val desktop = remember(model.server, owner, model.platform) {
            model.server?.let { server -> owner?.let { model.platform.accounts(server, it) } }
        }
        if (desktop?.sampleOnly == true) {
            key(owner, desktop) {
                PersonalSample(model, desktop, { ui.planSample = true; ui.planInfo = true }) { mode ->
                    if (mode == AccountSample.NOTES_PLAN || mode == AccountSample.NOTES_PRACTICE)
                        NotesConnection(model, mode == AccountSample.NOTES_PLAN)
                    else PersonalConnections(model, client, ui, trials = true, sample = mode)
                }
            }
            return
        }
    }
    val current by rememberUpdatedState(state)
    fun save(update: IntelligencePreferences) {
        if (saving || update == current.settings || display) return
        saving = true
        scope.launch {
            try {
                saved = client.changeIntelligence(IntelligenceChange(current.revision, update), readerId)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Throwable) {
                saved = null
                load.retry()
                ui.note = if ((e as? ApiException)?.code == "intelligence_conflict")
                    tr(Res.string.settings_intelligence_conflict)
                else tr(Res.string.settings_intelligence_save_failed)
            } finally { saving = false }
        }
    }
    fun choose(task: String? = null) {
        val prefs = current.settings
        ui.pick = Pick(task?.let(::taskName) ?: tr(Res.string.settings_default_model), current.taskChoices(task),
            if (task == null) prefs.defaultModel else prefs.tasks[task] ?: "inherit",
            guide = task?.let { current to it }) { id ->
            save(prefs.selectModel(task, id))
        }
    }
    // The parent category leaves composition when a detail page opens. Keep the request scope
    // and current settings with the page doing the edit, including on narrow displays.
    if (features) {
        Group(stringResource(Res.string.settings_model_overrides), stringResource(Res.string.settings_model_overrides_note)) {
            readingTasks.forEach { task ->
                val label = prefs.tasks[task]?.let(state::nameOf) ?: stringResource(Res.string.settings_default)
                Option(taskName(task), if (saving) Trailing.Value(label) else Trailing.Next(label) { choose(task) })
            }
        }
        return
    }
    val shared = display || model.isTv
    val summary = state.defaultSummary()
    val canChoose = !shared && !saving && (state.models.any { it.supportsDefault() } ||
        prefs.defaultModel != "source" && prefs.defaultModel != "auto")
    if (state.companionPractice) key(client, model.session) {
        var show by remember { mutableStateOf(true) }
        if (show) Group(stringResource(Res.string.settings_practice_computer)) {
            CompanionPractice(model, client, display) {
                if (model.isTv) ui.tvSection.requestFocus()
                show = false
            }
        }
    }
    ModelOverview(summary, if (canChoose) ({ choose() }) else null)
    val accounts = rememberAiOverview(model, ui)
    if (shared) {
        Group(stringResource(Res.string.settings_available_tv), stringResource(Res.string.settings_available_tv_note)) {
            for (item in state.models) Option(item.label, Trailing.Value(when {
                readingTasks.none(item::supports) -> stringResource(Res.string.settings_unavailable)
                else -> stringResource(Res.string.settings_ready)
            }))
            Option(stringResource(Res.string.settings_sources_only), Trailing.Value(stringResource(Res.string.settings_always_available)), stringResource(Res.string.settings_sources_only_note))
        }
        accounts?.let { AiAccountsSection(model, ui, it) }
        accounts?.let { PermissionsSection(model, ui, it, null) }
        return
    }
    val fallback = when (state.localState) {
        "restricted" -> stringResource(Res.string.settings_models_restricted)
        "offline" -> stringResource(Res.string.settings_models_offline)
        "unconfigured" -> stringResource(Res.string.settings_models_unconfigured)
        else -> null
    }
    // A server with no model of its own says nothing about one: readers' own accounts are how it answers (#207).
    if (fallback != null && state.localState != "unconfigured") Group(null, stringResource(Res.string.settings_server_models_note)) {
        Option(stringResource(Res.string.settings_server_models), Trailing.Action(stringResource(Res.string.settings_check_again)) { saved = null; load.retry() }, fallback)
    }
    accounts?.let { AiAccountsSection(model, ui, it, state.pairingAvailable, state.planTrialAvailable) }
    // What each task may use: one model choice per feature, and what each account may run.
    val byFeature = if (fallback == null || prefs.tasks.isNotEmpty() || state.models.any { it.id.startsWith("account:") }) ({
        ui.page = Page(tr(Res.string.settings_by_feature)) { IntelligenceSettings(model, ui, features = true) }
    }) else null
    accounts?.let { PermissionsSection(model, ui, it, byFeature?.let { open -> (if (prefs.tasks.isEmpty()) stringResource(Res.string.settings_use_default) else prefs.tasks.size.toString()) to open }) }
    // Personal totals only for the reader themself, never on a shared screen.
    if (model.session is Session.Reader) UsageSection(model, ui, state)
    val missing = state.missingFavorites()
    if (missing.isNotEmpty() || state.models.any { it.id in prefs.favorites || readingTasks.any(it::supports) }) Group(stringResource(Res.string.settings_favorites), stringResource(Res.string.settings_favorites_note)) {
        if (state.automaticModelId != null && state.models.size > 1) {
            Option(stringResource(Res.string.settings_rank_favorites), Trailing.Toggle(prefs.rankFavorites) {
                save(prefs.copy(rankFavorites = it))
            }, stringResource(Res.string.settings_rank_favorites_note))
        }
        for (id in missing) {
            Option(stringResource(Res.string.settings_unavailable_favorite, prefs.rank(id) + 1), Trailing.Action(stringResource(Res.string.common_remove)) {
                if (!saving) save(prefs.copy(favorites = prefs.favorites - id))
            }, stringResource(Res.string.settings_unavailable_favorite_note))
        }
        for (item in state.models.sortedBy { prefs.rank(it.id) }) {
            val on = item.id in prefs.favorites
            if (!on && readingTasks.none(item::supports)) continue
            Option(item.label, Trailing.Toggle(on) {
                save(prefs.copy(favorites = if (it) prefs.favorites + item.id else prefs.favorites - item.id))
            }, if (item.status == "ready") null else stringResource(Res.string.settings_offline))
        }
    }
    if (prefs.tasks.isNotEmpty() || prefs.favorites.isNotEmpty() || prefs.rankFavorites ||
        prefs.defaultModel !in setOf("auto", "source")) Group(stringResource(Res.string.settings_model_preferences)) {
        Option(stringResource(Res.string.settings_reset_models), if (saving) Trailing.Value(stringResource(Res.string.settings_saving)) else Trailing.Action(stringResource(Res.string.settings_reset)) {
            ui.confirm = Confirm(tr(Res.string.settings_reset_models_title), tr(Res.string.settings_reset_models_body), tr(Res.string.settings_reset)) {
                save(sourceSettings)
            }
        })
    }
}

@Composable
private fun LimitBar(fraction: Float) {
    val c = wp.colors
    Box(Modifier.fillMaxWidth().padding(top = 6.dp, bottom = 2.dp).height(if (wp.isTv) 6.dp else 4.dp)
        .clip(RoundedCornerShape(3.dp)).background(c.control)) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).fillMaxHeight().clip(RoundedCornerShape(3.dp))
            .background(if (fraction >= 1f) c.text2 else c.position))
    }
}

@Composable
private fun RecentActivity(model: AppModel) {
    val client = model.client ?: return
    val reader = (model.session as? Session.Reader)?.profile?.id ?: return
    if (model.isTv) return
    val usage = key(client, model.session) { rememberLoad { client.modelUsage(reader) } }
    when (val load = usage.state) {
        Load.Loading -> wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(68.dp))
        is Load.Failed -> Group(null) {
            Option(stringResource(Res.string.settings_activity_unavailable), Trailing.Action(stringResource(Res.string.settings_retry), run = usage.retry), load.message)
        }
        is Load.Ready -> {
            val receipts = load.value
            if (receipts.any { it.state == "started" }) LaunchedEffect(Unit) {
                while (true) {
                    kotlinx.coroutines.delay(5_000)
                    usage.refresh()
                }
            }
            val scope = rememberCoroutineScope()
            var busy by remember { mutableStateOf<String?>(null) }
            var note by remember { mutableStateOf<String?>(null) }
            fun act(receipt: ModelReceipt, work: suspend () -> ModelReceipt) {
                if (busy != null) return
                busy = receipt.id
                scope.launch {
                    note = try {
                        val after = work()
                        usage.refresh()
                        if (after.uncertain) tr(Res.string.settings_still_unconfirmed, after.providerLabel()) else null
                    } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                    catch (_: Throwable) { tr(Res.string.settings_receipt_unreachable) }
                    finally { busy = null }
                }
            }
            // Checking reads the server's receipt again; neither action sends anything to a model.
            val actions = ReceiptActions({ r -> act(r) { client.modelReceipt(r.id, reader) } },
                { r, notCharged -> act(r) { client.resolveReceipt(r.id, notCharged, reader) } }, busy)
            val (review, recent) = receipts.partition { it.needsPlanReview }
            if (receipts.any { it.destination == "openai" }) {
                Group(if (review.isEmpty()) stringResource(Res.string.settings_chatgpt_plan) else stringResource(Res.string.settings_chatgpt_plan_unconfirmed),
                    if (review.isEmpty()) null else stringResource(Res.string.settings_chatgpt_plan_note)) {
                    PlanActivity(review, actions) { model.platform.openUrl("https://chatgpt.com/settings/usage") }
                }
            }
            if (recent.isNotEmpty() || receipts.isEmpty()) {
                val local = recent.all { it.destination == "local" }
                Group(if (local) stringResource(Res.string.settings_on_this_server) else stringResource(Res.string.settings_study_requests),
                    stringResource(Res.string.settings_study_requests_note)) {
                    if (recent.isEmpty()) Option(stringResource(Res.string.settings_no_recent_requests), Trailing.None)
                    else ActivityRows(recent, actions = actions)
                }
            }
            note?.let { Group(null) { Option(it, Trailing.None) } }
            if (recent.any { it.state == "unknown" && it.charge == "none" }) Group(null) {
                Option(stringResource(Res.string.settings_outcome_unknown), Trailing.None,
                    stringResource(Res.string.settings_outcome_unknown_note))
            }
        }
    }
}

/** Only the fixed fictional sample is available. The optional plan lab runs on a separate
 * personal connector and requires its own approval. Credentials never enter Settings. */
@Composable
private fun PersonalConnections(model: AppModel, client: WordPerchClient, ui: SettingsUi, trials: Boolean,
                                sample: AccountSample = AccountSample.NONE) {
    val scope = rememberCoroutineScope()
    var link by remember(client) { mutableStateOf<LinkCode?>(null) }
    var devices by remember(client) { mutableStateOf<List<LinkedDevice>>(emptyList()) }
    var checked by remember(client) { mutableStateOf(false) }
    var result by remember(client) { mutableStateOf<DemoResult?>(null) }
    var error by remember(client) { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val pending = result?.takeIf { it.status == "pending" || it.status == "claimed" }
    fun perform(work: suspend () -> Unit) {
        if (busy) return
        busy = true
        error = null
        scope.launch {
            try { work() }
            catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (_: Throwable) { error = tr(Res.string.settings_link_unavailable) }
            finally { busy = false }
        }
    }
    fun cancel(active: LinkCode) = perform {
        try { client.cancelLink(active.code) }
        finally { if (link?.code == active.code) link = null }
    }
    LaunchedEffect(client) {
        while (true) {
            val before = devices
            try {
                val updated = client.linkedDevices()
                if (!busy && devices == before) {
                    devices = updated
                    checked = true
                    if (error == tr(Res.string.settings_links_refresh_failed)) error = null
                }
            } catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (_: Throwable) {
                error = tr(Res.string.settings_links_refresh_failed)
                devices = emptyList()
            }
            kotlinx.coroutines.delay(when {
                devices.any { it.kind != "demo" && !it.closed } -> 1800L
                trials || devices.any { !it.online } -> 3000L
                else -> 10000L
            })
        }
    }
    LaunchedEffect(link?.code) {
        val code = link?.code ?: return@LaunchedEffect
        while (link?.code == code) {
            kotlinx.coroutines.delay(2000)
            if (link?.code != code) break
            if (busy) continue
            try {
                val update = client.linkStatus()
                if (!busy && link?.code == code) link = update.takeIf { it.code == code }
            } catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (_: Throwable) {
                if (busy || link?.code != code) continue
                link = null
                error = tr(Res.string.settings_link_expired)
            }
        }
    }
    LaunchedEffect(pending?.operation) {
        val id = pending?.operation ?: return@LaunchedEffect
        while (result?.operation == id) {
            kotlinx.coroutines.delay(1500)
            try {
                val update = client.demoStatus(id)
                if (result?.operation == id && result?.status in setOf("pending", "claimed")) result = update
                if (update.status !in setOf("pending", "claimed")) return@LaunchedEffect
            } catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (_: Throwable) {
                error = tr(Res.string.settings_request_check_failed)
                return@LaunchedEffect
            }
        }
    }
    val managed = sample != AccountSample.NONE
    val personal = devices.filter { trials && when (sample) {
        AccountSample.NONE -> it.kind in setOf("chatgpt-lab", "chatgpt-fixture")
        AccountSample.PLAN -> it.kind == "chatgpt-lab"
        AccountSample.PRACTICE -> it.kind == "chatgpt-fixture"
        AccountSample.NOTES_PLAN, AccountSample.NOTES_PRACTICE -> false
    } }
    if (managed && !checked && error == null) wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(122.dp))
    if (managed && checked && personal.isEmpty() && error == null) WpText(
        stringResource(Res.string.settings_sample_disconnected), 15f, wp.colors.text2)
    for (device in personal) key(device.id) {
        val active = device.trial
        val simulation = device.kind == "chatgpt-fixture"
        val offer = device.handoff?.takeIf { simulation && (active == null || it.operation == active.operation) }
        var selection by remember { mutableStateOf<TrialChoice?>(null) }
        val selected = selection?.takeIf { it in device.choices } ?: device.choices.firstOrNull()
        val progress = active?.status in setOf("pending", "claimed")
        val group = if (simulation) stringResource(Res.string.settings_trial_practice) else stringResource(Res.string.settings_trial_chatgpt)
        Group(group) {
            if (active == null && selected != null) {
                Option(stringResource(Res.string.settings_model), Trailing.Next(selected.label) {
                    ui.pick = Pick(tr(Res.string.settings_choose_model), device.choices.map { it.id to it.label }, selected.id) { chosen ->
                        selection = device.choices.firstOrNull { it.id == chosen }
                    }
                })
            }
            when {
                active == null && selected == null ->
                    Option(if (device.closed) stringResource(Res.string.settings_trial_ended) else stringResource(Res.string.settings_waiting_computer), Trailing.None,
                        if (device.closed) stringResource(Res.string.settings_trial_ended_note) else stringResource(Res.string.settings_waiting_computer_note))
                else -> Option(when (active?.status) {
                    "completed" -> if (simulation && active.answer == null) stringResource(Res.string.settings_practice_finished) else stringResource(Res.string.settings_explanation)
                    "pending" -> if (managed) stringResource(Res.string.settings_review_personal) else stringResource(Res.string.settings_approve_computer)
                    "claimed" -> stringResource(Res.string.settings_preparing_explanation)
                    "declined" -> stringResource(Res.string.settings_declined_computer)
                    "cancelled" -> stringResource(Res.string.settings_request_cancelled)
                    "changed" -> stringResource(Res.string.settings_account_model_changed)
                    "limit" -> stringResource(Res.string.settings_plan_limit)
                    "failed" -> stringResource(Res.string.settings_no_verified_response)
                    "offline" -> stringResource(Res.string.settings_computer_offline)
                    null -> if (offer == null) stringResource(Res.string.settings_explain_passage) else stringResource(Res.string.settings_request_from, offer.target)
                    else -> stringResource(Res.string.settings_trial_expired)
                }, Trailing.None) {
                    val colors = wp.colors
                    val waiting = active?.status == "pending"
                    val explanation = active?.answer
                    StudyMotion(model, active?.status ?: offer?.operation ?: "ready") {
                        Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                            verticalArrangement = Arrangement.spacedBy(14.dp)) {
                            if (offer != null && (active == null || progress))
                                WpText(stringResource(Res.string.settings_match_code, offer.target, offer.code), 23f, colors.position, weight = FontWeight.SemiBold)
                            WpText("“$companionPassage”",
                                if (explanation == null) 23f else 17f,
                                if (explanation == null) colors.text1 else colors.text2, book = true, lineHeight = 1.3f)
                            if (explanation != null) WpText(explanation, 21f, colors.text1, book = true, lineHeight = 1.32f)
                            val caption = when {
                                offer != null && active == null -> stringResource(Res.string.settings_caption_check_code)
                                offer != null && active?.status == "completed" -> stringResource(Res.string.settings_caption_sent)
                                active == null && simulation -> stringResource(Res.string.settings_caption_simulate)
                                active == null && managed -> stringResource(Res.string.settings_caption_review)
                                active == null -> stringResource(Res.string.settings_caption_approve)
                                waiting -> stringResource(Res.string.settings_caption_waiting)
                                active.status == "declined" -> stringResource(Res.string.settings_caption_declined)
                                simulation && active.status == "cancelled" -> stringResource(Res.string.settings_caption_cancelled)
                                simulation && active.status == "offline" -> stringResource(Res.string.settings_caption_offline)
                                simulation -> stringResource(Res.string.settings_caption_simulated)
                                active.status == "completed" -> stringResource(Res.string.settings_caption_completed)
                                active.status == "claimed" -> stringResource(Res.string.settings_caption_claimed)
                                else -> stringResource(Res.string.settings_caption_other)
                            }
                            WpText(listOfNotNull(active?.model, caption).joinToString("  ·  "), 15f, colors.text2, lineHeight = 1.35f)
                            if (offer != null && active == null && selected != null) key(offer.operation) {
                                fun respond(choice: TrialChoice?) = perform {
                                    client.reviewCompanion(CompanionReview(offer.operation, offer.code, choice?.id))
                                    devices = client.linkedDevices()
                                }
                                WpButton(stringResource(Res.string.settings_review_target_request, offer.target), { respond(selected) },
                                    Modifier.fillMaxWidth(), enabled = !busy, icon = WpIcons.shieldCheck)
                                WpButton(stringResource(Res.string.settings_decline), { respond(null) }, Modifier.fillMaxWidth(), enabled = !busy,
                                    kind = ButtonKind.SECONDARY)
                            } else if (active == null && selected != null) {
                                WpButton(if (managed) stringResource(Res.string.settings_review_request) else stringResource(Res.string.settings_request_explanation), {
                                    perform {
                                        val response = client.planTrial(TrialRequest(device.id, operationUuid(), selected.id, device.kind))
                                        if (response.status == "offline") error = tr(Res.string.settings_reconnect_computer)
                                        else devices = devices.map { if (it.id == device.id) it.copy(trial = response) else it }
                                    }
                                }, Modifier.fillMaxWidth(), enabled = !busy, icon = WpIcons.sparkles)
                            } else if (progress && active != null) {
                                WpButton(stringResource(Res.string.settings_cancel_request), {
                                    perform {
                                        val update = client.cancelDemo(active.operation)
                                        devices = devices.map { if (it.id == device.id) it.copy(trial = update) else it }
                                    }
                                }, Modifier.fillMaxWidth(), enabled = !busy, kind = ButtonKind.SECONDARY)
                            }
                        }
                    }
                }
            }
            if (!simulation) Option(stringResource(Res.string.settings_manage_usage), Trailing.Next {
                runCatching { model.platform.openUrl("https://chatgpt.com/settings/usage") }
                    .onFailure { ui.note = tr(Res.string.settings_open_chatgpt_usage) }
            })
            if (!managed) Option(stringResource(Res.string.settings_disconnect), Trailing.Next {
                ui.confirm = Confirm(tr(Res.string.settings_disconnect_computer_title),
                    tr(if (simulation) Res.string.settings_disconnect_trial else Res.string.settings_disconnect_trial_plan), tr(Res.string.settings_disconnect)) {
                    client.removeLink(device.id)
                    devices = devices.filterNot { it.id == device.id }
                }
            }, danger = true)
        }
    }
    val highlights = devices.filter { it.kind == "highlight-practice" }
    val practiceOnly = highlights.isNotEmpty() && devices.size == highlights.size && !trials
    if (!managed && (personal.isEmpty() || highlights.isNotEmpty() || devices.any { it.kind == "demo" } || link != null))
    Group(stringResource(Res.string.settings_personal_computer), when {
        highlights.isNotEmpty() || link?.kind == "highlight-practice" ->
            stringResource(Res.string.settings_personal_computer_practice)
        !trials -> stringResource(Res.string.settings_personal_computer_sample)
        else -> stringResource(Res.string.settings_personal_computer_note)
    }) {
        val active = link
        when {
            active == null && practiceOnly -> Unit
            active == null -> Option(stringResource(Res.string.settings_link_computer), Trailing.Next {
                perform { link = client.createLink() }
            }, stringResource(Res.string.settings_link_computer_note))
            active.confirmation == null -> Option(stringResource(Res.string.settings_enter_code), Trailing.Action(stringResource(Res.string.common_cancel)) { cancel(active) },
                stringResource(Res.string.settings_enter_code_note)) {
                WpText(active.code.chunked(4).joinToString("  "), 26f, wp.colors.text1, weight = FontWeight.SemiBold)
            }
            else -> Option(stringResource(Res.string.settings_check_screens), Trailing.None, when (active.kind) {
                "chatgpt-lab" -> stringResource(Res.string.settings_check_screens_lab)
                "chatgpt-fixture" -> stringResource(Res.string.settings_check_screens_fixture)
                "highlight-practice" -> stringResource(Res.string.settings_check_screens_highlight)
                else -> stringResource(Res.string.settings_check_screens_other)
            }) {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText(active.confirmation.orEmpty(), 25f, wp.colors.text1, weight = FontWeight.SemiBold)
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpButton(stringResource(Res.string.settings_confirm), {
                            perform {
                                val device = client.confirmLink(LinkConfirmation(active.code, active.confirmation.orEmpty()))
                                devices = devices + device
                                link = null
                            }
                        }, enabled = !busy)
                        WpButton(stringResource(Res.string.common_cancel), { cancel(active) }, enabled = !busy, kind = ButtonKind.SECONDARY)
                    }
                }
            }
        }
        for (device in devices.filter { it.kind == "demo" || it.kind == "highlight-practice" }) {
            val practice = device.kind == "highlight-practice"
            val name = stringResource(if (practice) Res.string.settings_practice_reader_name else Res.string.settings_computer_name, device.id.takeLast(4))
            Option(name, when {
                practice && device.closed -> Trailing.Value(stringResource(Res.string.settings_ended))
                !device.online -> Trailing.Value(stringResource(Res.string.settings_offline))
                practice -> Trailing.Value(if (device.trial?.status == "pending") stringResource(Res.string.settings_waiting) else stringResource(Res.string.settings_credential_linked))
                busy || pending != null -> Trailing.None
                else -> Trailing.Action(stringResource(Res.string.settings_try_sample)) {
                    perform { result = client.demo(DemoRequest(device.id, operationUuid())) }
                }
            }, when {
                practice && device.closed -> stringResource(Res.string.settings_practice_closed)
                practice && !device.online -> stringResource(Res.string.settings_practice_offline)
                practice -> stringResource(Res.string.settings_practice_how)
                device.online -> stringResource(Res.string.settings_demo_online)
                else -> stringResource(Res.string.settings_demo_offline)
            })
            Option(stringResource(Res.string.settings_disconnect_named, name), Trailing.Next {
                ui.confirm = Confirm(tr(Res.string.settings_disconnect_computer_title), tr(Res.string.settings_disconnect_computer_pending), tr(Res.string.settings_disconnect)) {
                    client.removeLink(device.id)
                    devices = devices.filterNot { it.id == device.id }
                    result = null
                }
            }, danger = true)
        }
    }
    if (error != null) WpText(error.orEmpty(), 15f, wp.colors.error, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    val sample = result ?: return
    Group(stringResource(Res.string.settings_explain_sample)) {
        val status = when (sample.status) {
            "completed" -> stringResource(Res.string.settings_sample_explanation)
            "declined" -> stringResource(Res.string.settings_declined_computer)
            "cancelled" -> stringResource(Res.string.settings_request_cancelled)
            "offline" -> stringResource(Res.string.settings_open_connector_retry)
            "pending" -> stringResource(Res.string.settings_approve_computer)
            "claimed" -> stringResource(Res.string.settings_preparing_sample)
            else -> stringResource(Res.string.settings_request_expired)
        }
        Option(status, if (pending != null) Trailing.Action(stringResource(Res.string.common_cancel)) {
            perform { result = client.cancelDemo(sample.operation) }
        } else Trailing.None, sample.answer ?: "Mara left the old iron key with Jory by the river.") // i18n-ignore: the sample's fixed answer about its English passage
    }
}

/** "phone", "tablet", "browser": what this device is called in a sentence. */
@Composable
private fun deviceWord() = stringResource(when { wp.isPhone -> Res.string.settings_device_phone; wp.device == wordperch.ui.tokens.Device.WEB -> Res.string.settings_device_browser; wp.isTv -> Res.string.settings_device_tv; else -> Res.string.settings_device_tablet })

/** "this phone", "this tablet", "this browser": this device named in a sentence. */
@Composable
private fun thisDevice() = stringResource(when { wp.isPhone -> Res.string.settings_this_phone; wp.device == wordperch.ui.tokens.Device.WEB -> Res.string.settings_this_browser; wp.isTv -> Res.string.settings_this_tv_phrase; else -> Res.string.settings_this_tablet })

/** What this device keeps to read without the server (downloads per device). */
@Composable
private fun SavedHere(model: AppModel, ui: SettingsUi) {
    val saved = model.saved
    if (wp.isTv) {
        Group(stringResource(Res.string.settings_on_this_tv)) { Option(stringResource(Res.string.settings_saved_books), Trailing.Value(stringResource(Res.string.settings_none_books)), stringResource(Res.string.settings_saved_books_tv)) }
        return
    }
    val kept = saved.kept
    val current = saved.entries.firstOrNull { it.automatic }
    val thisHere = thisDevice()
    Group(stringResource(Res.string.settings_on_named_device, thisHere), if (saved.entries.isEmpty()) stringResource(Res.string.settings_downloads_none_note) else
        stringResource(Res.string.settings_downloads_note)) {
        // The storage line: everything kept here, the reader's books and the one being read (#93).
        if (saved.entries.isEmpty()) Option(stringResource(Res.string.settings_downloads), Trailing.Value(stringResource(Res.string.settings_none_downloads)))
        else Option(stringResource(Res.string.settings_downloads), Trailing.Action(stringResource(Res.string.settings_remove_downloads), ButtonKind.DIMMED) {
            ui.confirm = Confirm(tr(Res.string.settings_remove_downloads_title, thisHere),
                tr(Res.string.settings_remove_downloads_body),
                tr(Res.string.common_remove)) {
                val stayed = saved.removeAll()
                ui.note = if (stayed == 0) tr(Res.string.settings_downloads_removed) else
                    wordperch.ui.screens.i18n.plural(Res.plurals.settings_removed_except, stayed, count(stayed))
            }
        }, if (kept.isEmpty()) stringResource(Res.string.settings_downloads_used_none, sizeLabel(saved.bytes))
            else pluralStringResource(Res.plurals.settings_downloads_used, kept.size, sizeLabel(saved.bytes), count(kept.size)))
        // What was made here without the server and hasn't reached it yet.
        val queue = model.waitingNotes
        val legacy = model.unassignedNotes
        val reader = (model.session as? Session.Reader)?.profile
        if (reader != null && queue.owner != null && legacy.waiting.isNotEmpty()) {
            Option(stringResource(Res.string.settings_unassigned_changes), Trailing.Action(stringResource(Res.string.settings_review), ButtonKind.SECONDARY) {
                ui.confirm = Confirm(tr(Res.string.settings_recover_title, reader.name),
                    tr(Res.string.settings_recover_body),
                    tr(Res.string.settings_recover_action)) {
                    if (queue === model.waitingNotes && reader.id == model.client?.me()?.id) {
                        if (queue.recoverFrom(legacy)) model.sendWaitingNotes()
                        else ui.note = noteNotSaved
                    }
                }
            }, stringResource(Res.string.settings_unassigned_note))
        }
        val notes = queue.waiting.size
        val places = saved.unsentPlaces().size
        if (notes + places > 0) Option(stringResource(Res.string.settings_waiting_to_send), Trailing.Action(stringResource(Res.string.settings_send_now), ButtonKind.SECONDARY) { model.sendWaitingNotes() },
            listOfNotNull(notes.takeIf { it > 0 }?.let { pluralStringResource(Res.plurals.settings_notes_count, it, count(it)) }, places.takeIf { it > 0 }?.let { pluralStringResource(Res.plurals.settings_places_count, it, count(it)) }).joinToString(", "))
        for (e in kept.sortedByDescending { it.savedAt }) Option(e.title, Trailing.Action(stringResource(Res.string.common_remove), ButtonKind.DIMMED) {
            ui.confirm = Confirm(tr(Res.string.settings_remove_book_title, e.title), tr(Res.string.settings_remove_book_body), tr(Res.string.common_remove)) {
                if (!saved.remove(e.bookId)) ui.note = wordperch.ui.screens.library.unsentPlace
            }
        }, listOfNotNull(e.author, sizeLabel(e.bytes)).joinToString(", "))
        current?.let { e -> Option(e.title, Trailing.Value(sizeLabel(e.bytes)), stringResource(Res.string.settings_reading_now)) }
    }
}

private fun speedLabel(rate: Float) = if (rate == 1.0f) tr(Res.string.settings_speed_normal) else "${rate}×"
/** [n] grouped as the interface's language writes it. */
private fun count(n: Int) = (Words.locale ?: UiLocale("en")).number(n)

@Composable
private fun ExportOption(model: AppModel, client: WordPerchClient?, ui: SettingsUi, scope: CoroutineScope) {
    if (wp.isTv) Option(stringResource(Res.string.settings_export_everything), Trailing.Action(stringResource(Res.string.settings_export)) { exportAll(model, client, ui, scope) },
        stringResource(Res.string.settings_export_everything_note))
    else Option(stringResource(Res.string.settings_export_data), Trailing.Next { model.open(Route.Export()) },
        stringResource(Res.string.settings_export_data_note))
}

private fun exportAll(model: AppModel, client: WordPerchClient?, ui: SettingsUi, scope: CoroutineScope) {
    val c = client ?: return
    scope.launch {
        ui.note = runCatching { model.platform.openUrl(c.exportLink()) }
            .fold({ tr(Res.string.settings_export_downloading) }, { failure(it).message })
    }
}

/** Puts back a WordPerch export: the reader picks `wordperch.json` or the whole ZIP. */
private fun importAll(model: AppModel, client: WordPerchClient?, ui: SettingsUi, scope: CoroutineScope) {
    val c = client ?: return
    scope.launch {
        val file = model.platform.pickFile(".json,.zip,application/json,application/zip") ?: return@launch
        ui.note = tr(Res.string.settings_importing)
        ui.note = runCatching { c.importArchive(file) }.fold({ importSummary(it) }) { e ->
            if (e is wordperch.client.ApiException && e.code == "invalid_archive") tr(Res.string.settings_import_invalid)
            else failure(e).message
        }
    }
}

/** One line for what an import did, in the reader's words. Suspends while it picks each count's plural form. */
internal suspend fun importSummary(r: wordperch.client.ImportReport): String {
    suspend fun n(resource: org.jetbrains.compose.resources.PluralStringResource, n: Int, vararg more: Any) =
        wordperch.ui.screens.i18n.plural(resource, n, count(n), *more)
    val put = listOfNotNull(
        r.notes.takeIf { it > 0 }?.let { n(Res.plurals.settings_import_notes, it) }, r.bookmarks.takeIf { it > 0 }?.let { n(Res.plurals.settings_import_bookmarks, it) },
        r.places.takeIf { it > 0 }?.let { n(Res.plurals.settings_import_places, it) }, (r.marks + r.ratings).takeIf { it > 0 }?.let { n(Res.plurals.settings_import_marks, it) },
        r.chapters.takeIf { it > 0 }?.let { n(Res.plurals.settings_import_chapters, it) },
        r.finishes.takeIf { it > 0 }?.let { n(Res.plurals.settings_import_finishes, it) },
        tr(Res.string.settings_import_reading_time).takeIf { r.readingTime > 0 }, tr(Res.string.settings_import_goals).takeIf { r.goals > 0 },
        r.shelves.takeIf { it > 0 }?.let { n(Res.plurals.settings_import_shelves, it) },
    )
    val lines = mutableListOf(if (put.isEmpty()) tr(Res.string.settings_import_nothing) else tr(Res.string.settings_import_put_back, put.joinToString(", ")))
    if (r.alreadyHere > 0) lines += n(Res.plurals.settings_import_already_here, r.alreadyHere)
    if (r.unplaced.isNotEmpty()) lines += n(Res.plurals.settings_import_unplaced, r.unplaced.size)
    if (r.missingBooks.isNotEmpty()) lines += n(Res.plurals.settings_import_missing_books, r.missingBooks.size, r.missingBooks.take(3).joinToString(", "))
    return lines.joinToString(" ")
}

/**
 * Linking the owner's identity provider to this reader, so it signs them in beside Kavita. Shown only when the
 * server offers one. Linking runs in the browser and comes back here; unlinking leaves open sessions alone.
 */
@Composable
private fun ProviderSignIn(model: AppModel, client: WordPerchClient?) {
    var refresh by remember { mutableStateOf(0) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val state by produceState<ReaderSignIn?>(null, client, refresh) { value = runCatching { client?.readerSignIn() }.getOrNull() }
    val current = state ?: return
    val provider = current.oidc?.name ?: return
    // Back from linking: the result shows here, once.
    LaunchedEffect(model.signInResult) {
        val result = model.signInResult ?: return@LaunchedEffect
        problem = signInResultMessage(result, provider)
        model.signInResult = null
        refresh++
    }
    Group(stringResource(Res.string.settings_sign_in), problem ?: stringResource(Res.string.settings_oidc_note, provider)) {
        if (current.linked == null) Option(stringResource(Res.string.settings_sign_in_with, provider), Trailing.Action(stringResource(Res.string.settings_link)) {
            client?.let { model.platform.navigate(it.oidcStartUrl(link = true)) }
        }, stringResource(Res.string.settings_oidc_not_linked, provider))
        else Option(stringResource(Res.string.settings_sign_in_with, provider), Trailing.Action(stringResource(Res.string.settings_unlink)) {
            scope.launch {
                problem = try { client?.unlinkOidc(); refresh++; null } catch (e: Throwable) { failure(e).message }
            }
        }, stringResource(Res.string.settings_oidc_linked))
    }
}

private fun deleteProfile(model: AppModel, client: WordPerchClient?, ui: SettingsUi) {
    ui.beforeLeaving(model, Departure.DELETE_PROFILE) {
        ui.confirm = Confirm(
            tr(Res.string.settings_delete_profile_title),
            tr(Res.string.settings_delete_profile_body),
            tr(Res.string.settings_delete),
        ) { client?.deleteProfile(); model.signOut() }
    }
}

/* Your data: what the server keeps, taking it away, and clearing it. */

@Composable
private fun YourData(
    model: AppModel, client: WordPerchClient?, data: ReaderData?, askKeep: String, server: ServerSide, ui: SettingsUi, scope: CoroutineScope, own: Boolean,
) {
    val since = data?.since?.let { year -> val years = currentYear() - year + 1; if (years <= 1) stringResource(Res.string.settings_since_this_year) else stringResource(Res.string.settings_since_years, years) }
    Group(stringResource(Res.string.settings_on_server, model.serverName)) {
        Option(stringResource(Res.string.settings_reading_history), Trailing.Value(data?.let { listOfNotNull(pluralStringResource(Res.plurals.settings_books, it.books, count(it.books)), since).joinToString(", ") } ?: "…"))
        Option(stringResource(Res.string.settings_notes_highlights), Trailing.Value(data?.let { count(it.notes + it.highlights) } ?: "…"))
        Option(stringResource(Res.string.settings_ask_history), Trailing.Value(data?.let { pluralStringResource(Res.plurals.settings_questions, it.asks, count(it.asks)) } ?: "…"))
    }
    if (own) Group(stringResource(Res.string.settings_take_it_with_you)) {
        ExportOption(model, client, ui, scope)
        if (model.platform.canPickFiles) Option(stringResource(Res.string.settings_import_export), Trailing.Action(stringResource(Res.string.settings_import)) { importAll(model, client, ui, scope) },
            stringResource(Res.string.settings_import_note))
        else Option(stringResource(Res.string.settings_import_export), Trailing.Value(stringResource(Res.string.settings_in_web_app)), stringResource(Res.string.settings_import_web_note, model.serverName))
    }
    Group(stringResource(Res.string.settings_clear), stringResource(Res.string.settings_clear_note)) {
        Option(stringResource(Res.string.settings_keep_ask_history), Trailing.Next(askKeep) {
            ui.pick = Pick(tr(Res.string.settings_keep_ask_history), keepDays(), server["ask.keepDays", "90"]) { server.set("ask.keepDays", it) }
        })
        if (own) {
            Option(stringResource(Res.string.settings_forget_book), Trailing.Next { ui.page = Page(tr(Res.string.settings_forget_book)) { ForgetABook(client, server, ui) } }, stringResource(Res.string.settings_forget_book_note))
            Option(stringResource(Res.string.settings_delete_profile), Trailing.Next { deleteProfile(model, client, ui) }, stringResource(Res.string.settings_delete_profile_note), danger = true)
        } else {
            Option(stringResource(Res.string.settings_export_or_delete), Trailing.Value(stringResource(Res.string.settings_on_your_phone)), stringResource(Res.string.settings_export_or_delete_tv))
        }
    }
    Group(stringResource(Res.string.settings_server_ai)) {
        Option(stringResource(Res.string.settings_ai_log), Trailing.Next { ui.page = Page(tr(Res.string.settings_ai_log)) { AiLog(model, client, !own) } })
    }
}

@Composable
private fun ForgetABook(client: WordPerchClient?, server: ServerSide, ui: SettingsUi) {
    var books by remember { mutableStateOf<List<ShelfBook>?>(null) }
    LaunchedEffect(client) { books = runCatching { client?.shelf(status = "reading")?.books }.getOrNull() ?: emptyList() }
    val search = rememberTextFieldState()
    val term = search.text.toString().trim()
    val list = books?.filter { it.title.contains(term, ignoreCase = true) || it.author.orEmpty().contains(term, ignoreCase = true) }
    WpText(stringResource(Res.string.settings_forget_intro), 16f, wp.colors.text2)
    WpField(search, stringResource(Res.string.settings_find_started_book), Modifier.fillMaxWidth())
    Group(stringResource(Res.string.settings_in_progress)) {
        when {
            list == null -> Option(stringResource(Res.string.settings_finding_started), Trailing.None)
            list.isEmpty() -> Option(if (term.isEmpty()) stringResource(Res.string.settings_no_started_books) else stringResource(Res.string.settings_no_matching_books), Trailing.None)
            else -> list.forEach { book ->
                Option(book.title, Trailing.Next {
                    ui.confirm = Confirm(tr(Res.string.settings_forget_title, book.title), tr(Res.string.settings_forget_body), tr(Res.string.settings_forget)) {
                        client?.forgetBook(book.id)
                        books = books?.filterNot { it.id == book.id }
                        server.refresh()
                    }
                }, book.author)
            }
        }
    }
}

@Composable
private fun AiLog(model: AppModel, client: WordPerchClient?, display: Boolean) {
    var entries by remember { mutableStateOf<List<AiReadEntry>?>(null) }
    LaunchedEffect(client) { entries = runCatching { client?.aiLog(display)?.entries }.getOrNull() ?: emptyList() }
    val list = entries
    Group(null, stringResource(Res.string.settings_ai_log_note)) {
        when {
            list == null -> Option(stringResource(Res.string.settings_reading_log), Trailing.None)
            list.isEmpty() -> Option(stringResource(Res.string.settings_nothing_yet), Trailing.None, stringResource(Res.string.settings_ai_log_empty))
            else -> list.take(100).forEach { e ->
                val name = e.feature.replace('_', ' ').replaceFirstChar { it.uppercase() }
                val book = e.bookId
                val link = if (book == null) Trailing.Value(e.read) else Trailing.Next(e.read) { model.open(Route.Book(book, e.title)) }
                Option("$name  ·  ${e.title}", link, e.why)
            }
        }
    }
}

@Composable
private fun FeatureGuide() {
    Group(stringResource(Res.string.settings_reading_study)) {
        for ((title, body) in featureNotes) Option(stringResource(title), Trailing.None, stringResource(body))
    }
}

private val featureNotes = listOf(
    Res.string.settings_ask to Res.string.settings_feature_ask,
    Res.string.settings_feature_define to Res.string.settings_feature_define_note,
    Res.string.settings_xray to Res.string.settings_feature_xray,
    Res.string.settings_search_in_book to Res.string.settings_feature_search,
    Res.string.settings_feature_did_you_mean to Res.string.settings_feature_did_you_mean_note,
    Res.string.settings_feature_lists to Res.string.settings_feature_lists_note,
    Res.string.settings_feature_up_next to Res.string.settings_feature_up_next_note,
    Res.string.settings_feature_keep to Res.string.settings_feature_keep_note,
    Res.string.settings_feature_alerts to Res.string.settings_feature_alerts_note,
    Res.string.settings_feature_before to Res.string.settings_feature_before_note,
    Res.string.settings_listen to Res.string.settings_feature_listen,
    Res.string.settings_feature_notebook to Res.string.settings_feature_notebook_note,
    Res.string.settings_feature_tv to Res.string.settings_feature_tv_note,
    Res.string.settings_feature_data to Res.string.settings_feature_data_note,
    Res.string.settings_feature_own_server to Res.string.settings_feature_own_server_note,
    Res.string.settings_focus to Res.string.settings_feature_focus,
)

/** The first things to know, in order. */
@Composable
private fun NewFeatures(model: AppModel) {
    Group(stringResource(Res.string.settings_things_to_try)) {
        if (model.canAsk) Option(stringResource(Res.string.settings_ask_about_book), Trailing.Next { model.voice() }, stringResource(Res.string.settings_things_ask_note))
        Option(stringResource(Res.string.settings_study_passage), Trailing.Next { model.tab("notebook") }, stringResource(Res.string.settings_study_passage_note))
        Option(stringResource(Res.string.settings_pick_up_book), Trailing.Next { model.tab("library") }, stringResource(Res.string.settings_pick_up_book_note))
    }
}

@Composable
private fun GettingStarted(model: AppModel) {
    Group(null) {
        for ((title, body) in listOf(
            stringResource(Res.string.settings_start_1) to stringResource(Res.string.settings_start_1_note),
            stringResource(Res.string.settings_start_2) to stringResource(Res.string.settings_start_2_note),
            stringResource(Res.string.settings_start_3) to stringResource(Res.string.settings_start_3_note),
            if (model.canAsk) stringResource(Res.string.settings_start_4_ask) to stringResource(Res.string.settings_start_4_ask_note)
            else stringResource(Res.string.settings_start_4) to stringResource(Res.string.settings_start_4_note),
            stringResource(Res.string.settings_start_5) to stringResource(Res.string.settings_start_5_note),
        )) Option(title, when (title.first()) {
            '1' -> Trailing.Next { model.tab("library") }
            '2' -> model.lastBook?.let { (id, name) -> Trailing.Next { model.open(Route.Reader(id, name)) } } ?: Trailing.None
            '3' -> Trailing.Next { model.tab("notebook") }
            '4' -> if (model.canAsk) Trailing.Next { model.voice() } else Trailing.Next { model.lastBook?.let { (id, name) -> model.open(Route.Reader(id, name)) } ?: model.tab("library") }
            else -> Trailing.Next { model.tab("home") }
        }, body)
    }
}

private val touchHelp = listOf(
    Res.string.settings_help_tap_page to Res.string.settings_help_tap_page_note,
    Res.string.settings_help_hold_passage to Res.string.settings_help_hold_passage_note,
    Res.string.settings_help_drag_bar to Res.string.settings_help_drag_bar_note,
    Res.string.settings_help_swipe_down to Res.string.settings_help_swipe_down_note,
    Res.string.settings_help_tap_display to Res.string.settings_help_tap_display_note,
)
private val keyHelp = listOf(
    Res.string.settings_help_find_key to Res.string.settings_help_find_key_note,
    Res.string.settings_help_escape to Res.string.settings_help_close,
    Res.string.settings_help_space to Res.string.settings_help_space_note,
    Res.string.settings_help_tab to Res.string.settings_help_tab_note,
    Res.string.settings_help_hold_paragraph to Res.string.settings_help_hold_paragraph_note,
)
private val remoteHelp = listOf(
    Res.string.settings_help_select to Res.string.settings_help_select_note,
    Res.string.settings_help_left_right to Res.string.settings_help_left_right_note,
    Res.string.settings_help_back_menu to Res.string.settings_help_close,
    Res.string.settings_help_play_pause to Res.string.settings_help_play_pause_note,
)

/** A short list of how to do things on this device. */
@Composable
private fun HowTo(items: List<Pair<StringResource, StringResource>>) {
    Group(null) { for ((title, body) in items) Option(stringResource(title), Trailing.None, stringResource(body)) }
}

@Composable
private fun Preview(look: ReaderLook, scale: Float) {
    val c = wp.colors
    val tv = wp.isTv
    Column(Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(if (tv) 24.dp else 18.dp)).background(Color.White.copy(alpha = 0.06f))
        .padding(horizontal = if (tv) 28.dp else 18.dp, vertical = if (tv) 24.dp else 16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(stringResource(Res.string.settings_preview), if (tv) 20f else 12f, c.text3, weight = FontWeight.SemiBold)
        val setting = look.setting()
        WpText(stringResource(Res.string.settings_preview_text), (if (tv) 30f else 19f) * scale, c.reading,
            book = look.serif, lineHeight = 1.4f * setting.lineFactor, family = look.ownFont?.let { ReaderTypefaces.family(it) },
            letterSpacing = setting.letterEm * (if (tv) 30f else 19f) * scale, wordSpacing = setting.wordEm * (if (tv) 30f else 19f) * scale,
            indent = setting.indentEm)
    }
}

/* Options, sized per device. */

private class RowCount { var n = 0 }
private val LocalRows = compositionLocalOf { RowCount() }

/** A titled group of options: a card of rows on phone and tablet, a plain list on TV. */
@Composable
private fun Group(title: String?, footer: String? = null, content: @Composable ColumnScope.() -> Unit) {
    val tv = wp.isTv
    val phone = wp.isPhone
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(bottom = if (tv) 18.dp else 6.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (title != null) WpText(title, if (tv) 24f else 13f, c.text3, Modifier.padding(start = if (tv) 22.dp else 4.dp).semantics { heading() },
            weight = if (tv) FontWeight.Bold else FontWeight.SemiBold)
        val rows = remember { RowCount() }
        rows.n = 0
        CompositionLocalProvider(LocalRows provides rows) {
            Column(
                Modifier.fillMaxWidth().then(if (tv) Modifier else Modifier.clip(RoundedCornerShape(if (phone) 18.dp else 14.dp)).background(Color.White.copy(alpha = 0.06f))),
                verticalArrangement = Arrangement.spacedBy(if (tv) 4.dp else 0.dp),
                content = content,
            )
        }
        if (footer != null) WpText(footer, if (tv) 20f else 13f, c.text3, Modifier.padding(horizontal = if (tv) 22.dp else 4.dp), lineHeight = if (tv) 28f / 20f else 18f / 13f)
    }
}

@Composable
private fun Option(label: String, trailing: Trailing, description: String? = null, danger: Boolean = false, below: (@Composable () -> Unit)? = null) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val rows = LocalRows.current
    val first = remember(rows) { rows.n++ == 0 }
    val action: (() -> Unit)? = when (trailing) {
        is Trailing.Action -> trailing.run
        is Trailing.Next -> trailing.run
        is Trailing.Toggle -> ({ trailing.set(!trailing.on) })
        else -> null
    }
    // On TV every row takes focus and turns white; elsewhere rows that open or switch something are tapped whole.
    val whole = below == null && (tv || trailing is Trailing.Next || trailing is Trailing.Toggle)
    val lit = tv && whole && i.focused
    val rule = Color.White.copy(alpha = 0.08f)
    Column(
        // The corners are clipped after the focus grows the row, so its words and value stay whole.
        Modifier.fillMaxWidth()
            .then(if (whole) Modifier.wpTap(i, action ?: {},
                role = if (trailing is Trailing.Toggle) Role.Switch else Role.Button) else Modifier)
            .clip(RoundedCornerShape(if (tv) 18.dp else 0.dp))
            // A switch row is one switch to VoiceOver and TalkBack: named by its label, saying whether it's on.
            .then(if (trailing is Trailing.Toggle) Modifier.semantics(mergeDescendants = true) {
                toggleableState = androidx.compose.ui.state.ToggleableState(trailing.on)
            } else Modifier)
            .background(if (lit) Color(0xFFF5F5F7) else Color.Transparent)
            .drawBehind { if (!tv && !first) drawLine(rule, Offset(16.dp.toPx(), 0f), Offset(size.width, 0f), 1f) }
            .padding(horizontal = if (tv) 22.dp else 16.dp, vertical = if (tv) 0.dp else if (description != null || below != null) 11.dp else 0.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 3.dp),
    ) {
        Row(Modifier.fillMaxWidth().height(if (tv) 72.dp else if (description != null || below != null) 26.dp else 48.dp),
            horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp), verticalAlignment = Alignment.CenterVertically) {
            if (danger) Box(Modifier.size(if (tv) 10.dp else 7.dp).clip(CircleShape).background(c.error))
            WpText(label, if (tv) 26f else 16f, if (lit) Color(0xFF0B0B0C) else c.text1, Modifier.weight(1f),
                weight = if (lit) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
            val dim = if (lit) Color(0x990B0B0C) else c.text3
            when (trailing) {
                is Trailing.Value -> WpText(trailing.text, if (tv) 24f else 15f, dim, maxLines = 1)
                is Trailing.Action -> if (tv) WpText(trailing.label, 24f, dim)
                    else WpButton(trailing.label, trailing.run, kind = trailing.kind, compact = true)
                is Trailing.Next -> {
                    trailing.value?.let { WpText(it, if (tv) 24f else 15f, dim, maxLines = 1) }
                    WpIconView(WpIcons.chevronRight, if (tv) 22f else 16f, if (lit) dim else c.text4)
                }
                is Trailing.Toggle -> if (tv) WpText(if (trailing.on) stringResource(Res.string.common_on) else stringResource(Res.string.common_off), 24f, dim) else WpSwitch(trailing.on)
                Trailing.None -> Unit
            }
        }
        if (description != null) {
            WpText(description, if (tv) 22f else 13f, if (lit) Color(0x990B0B0C) else c.text3,
                Modifier.padding(bottom = if (tv) 16.dp else 0.dp, end = if (trailing is Trailing.Toggle && !tv) 60.dp else 0.dp),
                lineHeight = if (tv) 30f / 22f else 17f / 13f)
        }
        below?.let { Box(Modifier.padding(top = if (tv) 0.dp else 6.dp, bottom = if (tv) 16.dp else 0.dp)) { it() } }
    }
}

/* Sheets over Settings: a choice, a question, a message to the admin. */

@Composable
private fun BoxScope.Overlays(ui: SettingsUi, model: AppModel, client: WordPerchClient?, display: Boolean) {
    val c = wp.colors
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    ui.note?.let { note ->
        LaunchedEffect(note) { kotlinx.coroutines.delay(maxOf(5000L, note.length * 70L)); if (ui.note == note) ui.note = null }
        Box(Modifier.align(Alignment.BottomCenter).padding(bottom = if (wp.isPhone) 30.dp else 48.dp, start = 20.dp, end = 20.dp)
            .clip(RoundedCornerShape(16.dp)).background(c.popover).padding(horizontal = 18.dp, vertical = 12.dp)
            .semantics { liveRegion = LiveRegionMode.Polite }) {
            WpText(note, if (tv) 22f else 14f, c.text1)
        }
    }
    val review = ui.review
    if (ui.pick == null && ui.confirm == null && ui.feedback == null && ui.secretFor == null && ui.consentFor == null && !ui.planInfo &&
        review == null && ui.ai == null && ui.libraryLink == null && !ui.freeTerms) return
    val close = { ui.pick = null; ui.confirm = null; ui.feedback = null; ui.secretFor = null; ui.consentFor = null; ui.planInfo = false
        ui.review = null; ui.ai = null; ui.libraryLink = null; ui.freeTerms = false }
    val checking = review != null && !review.opened && review.items == null
    if (review != null && review.selected == null) {
        LaunchedEffect(review) {
            val items = review.accounts.reviewBeforeLeaving()
            if (ui.review !== review) return@LaunchedEffect
            // Once a reader opens account controls, never leave on their behalf.
            if (!review.opened && items.isEmpty()) review.proceed()
            else {
                review.opened = true
                review.items = items
            }
        }
    }
    val waiting = checking && !afterAMoment()
    // While a confirmed action is under way, nothing closes its sheet.
    var busy by remember { mutableStateOf(false) }
    val frame = when { wp.isPhone -> Modifier.fillMaxWidth(); tv -> Modifier.width(720.dp).fillMaxHeight(); else -> Modifier.width(460.dp) }
    val sheet = Modifier.fillMaxWidth().then(if (tv) Modifier.fillMaxHeight() else Modifier)
    WpModal(close, hold = busy, dim = if (waiting) 0f else null) {
        if (waiting) return@WpModal
        Box(frame) {
        if (review != null) DepartureSheet(model, review, sheet, close)
        ui.ai?.let { request ->
            val clipboard = androidx.compose.ui.platform.LocalClipboardManager.current
            if (client != null) key(request) {
                var linked by remember { mutableStateOf(false) }
                val provider = request.connection.provider
                AiConnectSheet(request, client, model.server.orEmpty(), aiSurface(wp.isPhone, wp.device == wordperch.ui.tokens.Device.TABLET),
                    scope, { model.platform.openSignIn(it) }, { clipboard.setText(androidx.compose.ui.text.AnnotatedString(it)) },
                    sheet, {
                        if (ui.ai === request) {
                            ui.ai = null
                            // A new key sends nothing until the reader allows it, once (#17).
                            if (linked && provider in CONSENT_PROVIDERS) scope.launch {
                                if (needsKeyApproval(client, provider, (model.session as? Session.Reader)?.profile?.id)) ui.consentFor = provider
                            }
                        }
                    }, { ui.aiReload++; linked = request.connection.method == "api_key" })
            }
        }
        if (ui.planInfo) WpSheet(stringResource(Res.string.settings_chatgpt_connected), sheet) {
            WpText(if (ui.planSample) stringResource(Res.string.settings_chatgpt_sample_note)
                else stringResource(Res.string.settings_chatgpt_connected_note),
                15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
            WpButton(stringResource(Res.string.settings_got_it), close, Modifier.fillMaxWidth())
        }
        ui.pick?.let { pick ->
            WpSheet(pick.title, sheet) {
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(if (tv) 6.dp else 2.dp)) {
                    pick.guide?.let { (state, task) ->
                        ModelGuide(state, task, enabled = true) { id -> pick.choose(id); ui.pick = null }
                    }
                    pick.options.forEach { (value, label) ->
                        val i = rememberInteraction()
                        val on = value == pick.selected
                        val lit = tv && i.focused
                        Row(Modifier.fillMaxWidth().height(if (tv) 68.dp else 50.dp).clip(RoundedCornerShape(if (tv) 16.dp else 12.dp)).semantics { selected = on }
                            .wpTap(i, { pick.choose(value); ui.pick = null }).background(if (lit) Color(0xFFF5F5F7) else Color.Transparent)
                            .padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                            WpText(label, if (tv) 26f else 17f, if (lit) Color(0xFF0B0B0C) else c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                            if (on) WpIconView(WpIcons.check, if (tv) 24f else 18f, if (lit) Color(0xFF0B0B0C) else c.text1)
                        }
                    }
                }
                if (!tv) WpButton(stringResource(Res.string.common_cancel), { ui.pick = null }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
            }
        }
        ui.confirm?.let { q ->
            DisposableEffect(q) { onDispose { busy = false } }
            var error by remember(q) { mutableStateOf<String?>(null) }
            WpSheet(q.title, sheet) {
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                    WpText(q.body, if (tv) 24f else 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                    error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.common_cancel), { ui.confirm = null }, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton(if (busy) stringResource(Res.string.settings_working) else q.action, {
                        busy = true
                        scope.launch {
                            runCatching { q.run() }.onSuccess { ui.confirm = null }.onFailure { error = failure(it).message }
                            busy = false
                        }
                    }, Modifier.weight(1f), enabled = !busy)
                }
            }
        }
        ui.consentFor?.let { provider -> if (client != null) ConsentOverlay(model, client, ui, provider, sheet) }
        if (ui.freeTerms && client != null) FreeTermsSheet(model, client, ui, sheet)
        ui.secretFor?.let { slot ->
            val text = rememberTextFieldState()
            var busy by remember(slot) { mutableStateOf(false) }
            var error by remember(slot) { mutableStateOf<String?>(null) }
            fun done() { text.edit { replace(0, length, "") }; ui.secretFor = null }
            WpSheet(slot.title, sheet, onDismiss = { if (!busy) done() }, editing = shortTyping()) {
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText(slot.purpose(), if (tv) 24f else 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                    WpField(text, if (slot.provider == "kavita") stringResource(Res.string.settings_kavita_auth_key) else stringResource(Res.string.settings_api_key), Modifier.fillMaxWidth(), icon = null,
                        secret = true, autoFocus = true)
                    WpText(stringResource(Res.string.settings_secret_note), if (tv) 20f else 13f, c.text3, Modifier.fillMaxWidth())
                    error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.common_cancel), { done() }, Modifier.weight(1f), kind = ButtonKind.SECONDARY, enabled = !busy)
                    WpButton(if (busy) stringResource(Res.string.settings_checking) else stringResource(Res.string.common_save), {
                        busy = true
                        scope.launch {
                            runCatching { client?.linkCredential(slot.kind, slot.provider, text.text.toString().trim()) }
                                .onSuccess {
                                    done(); ui.page = null; ui.vault++
                                    // A new key sends nothing until the reader allows it, once (#17).
                                    val ask = client != null &&
                                        needsKeyApproval(client, slot.provider, (model.session as? Session.Reader)?.profile?.id)
                                    if (ask) ui.consentFor = slot.provider else ui.note = tr(Res.string.settings_secret_saved)
                                }
                                .onFailure { e ->
                                    error = when ((e as? ApiException)?.code) {
                                        "invalid_credential" -> tr(Res.string.settings_secret_invalid)
                                        "upstream_identity_changed" -> tr(Res.string.settings_secret_other_account)
                                        else -> failure(e).message
                                    }
                                }
                            busy = false
                        }
                    }, Modifier.weight(1f), enabled = !busy && text.text.isNotBlank())
                }
            }
        }
        ui.libraryLink?.let { library ->
            val text = rememberTextFieldState()
            var busy by remember(library) { mutableStateOf(false) }
            var error by remember(library) { mutableStateOf<String?>(null) }
            fun done() { text.edit { replace(0, length, "") }; ui.libraryLink = null }
            WpSheet(stringResource(Res.string.settings_link_library, library.name), sheet, onDismiss = { if (!busy) done() }, editing = shortTyping()) {
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText(stringResource(Res.string.settings_link_library_intro, library.name),
                        if (tv) 24f else 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                    WpField(text, library.credential ?: stringResource(Res.string.settings_access_key), Modifier.fillMaxWidth(), icon = null, secret = true, autoFocus = true)
                    WpText(stringResource(Res.string.settings_secret_note), if (tv) 20f else 13f, c.text3, Modifier.fillMaxWidth())
                    error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.common_cancel), { done() }, Modifier.weight(1f), kind = ButtonKind.SECONDARY, enabled = !busy)
                    WpButton(stringResource(if (busy) Res.string.settings_checking else Res.string.settings_link), {
                        busy = true
                        scope.launch {
                            runCatching { client?.linkLibraryAccount(library.id, text.text.toString().trim()) }
                                .onSuccess {
                                    done(); ui.page = null; ui.libraries++
                                    ui.note = tr(Res.string.settings_library_linked_done, library.name)
                                }
                                .onFailure { e ->
                                    error = when ((e as? ApiException)?.code) {
                                        "invalid_credential" -> tr(Res.string.settings_library_rejected, library.name)
                                        "library_unreachable" -> tr(Res.string.settings_library_no_answer, library.name)
                                        "library_not_found" -> tr(Res.string.settings_library_not_allowed, library.name)
                                        else -> failure(e).message
                                    }
                                }
                            busy = false
                        }
                    }, Modifier.weight(1f), enabled = !busy && text.text.isNotBlank())
                }
            }
        }
        ui.feedback?.let { kind ->
            val text = rememberTextFieldState()
            var share by remember { mutableStateOf(true) }
            var error by remember { mutableStateOf<String?>(null) }
            // A written message is never lost to a stray tap or swipe.
            val draft = rememberDraftGuard(text.text.isNotBlank())
            WpSheet(stringResource(Res.string.settings_tell_admin), sheet, editing = shortTyping() && !draft.asking) {
                DraftPrompt(draft, stringResource(Res.string.settings_discard_message), stringResource(Res.string.settings_keep_writing)) { ui.feedback = null }
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (!shortTyping()) WpSegmented(listOf(stringResource(Res.string.settings_feedback_idea), stringResource(Res.string.settings_feedback_problem)), if (kind == "problem") 1 else 0, { ui.feedback = if (it == 1) "problem" else "idea" }, Modifier.fillMaxWidth())
                    WpField(text, if (kind == "problem") stringResource(Res.string.settings_feedback_problem_hint) else stringResource(Res.string.settings_feedback_idea_hint), Modifier.fillMaxWidth(), icon = null, lines = 5)
                    val i = rememberInteraction()
                    Row(Modifier.fillMaxWidth().wpTap(i, { share = !share }).padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Column(Modifier.weight(1f)) {
                            WpText(stringResource(Res.string.settings_feedback_details), if (tv) 24f else 16f, c.text1, weight = FontWeight.Medium)
                            WpText(stringResource(Res.string.settings_feedback_details_note), if (tv) 20f else 13f, c.text3)
                        }
                        WpSwitch(share)
                    }
                    error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.common_cancel), { ui.feedback = null }, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton(stringResource(Res.string.settings_send), {
                        scope.launch {
                            val details = if (share) "WordPerch $AppVersion, ${model.platform.device.name.lowercase()}, ${model.platform.deviceName}" else null // i18n-ignore: diagnostics for the admin
                            runCatching { client?.sendFeedback(FeedbackInput(kind, text.text.toString().trim(), diagnostics = details), display) }
                                .onSuccess { ui.feedback = null; ui.note = tr(Res.string.settings_feedback_sent) }
                                .onFailure { error = failure(it).message }
                        }
                    }, Modifier.weight(1f), enabled = text.text.isNotBlank())
                }
            }
        }
        }
    }
}

/* Phone: the categories as grouped rows; one opens as its own page. */

@Composable
private fun PhoneSettings(categories: List<Category>, chosen: Int?, choose: (Int?) -> Unit, name: String,
                          ui: SettingsUi, explanation: (() -> Unit)?, home: () -> Unit) {
    val c = wp.colors
    val listScroll = rememberScrollState()
    val detailScroll = key(chosen) { rememberScrollState() }
    val scroll = when {
        ui.page != null -> key(ui.page?.title) { rememberScrollState() }
        chosen != null -> detailScroll
        else -> listScroll
    }
    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(start = 20.dp, end = 20.dp, top = 2.dp, bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        val open = chosen?.let(categories::getOrNull)
        if (open != null) {
            val page = ui.page
            when {
                page != null -> BackLink(page.parent?.title ?: open.name) { ui.page = page.parent }
                explanation != null -> BackLink(stringResource(Res.string.settings_back_to_explanation), explanation)
                else -> BackLink(stringResource(Res.string.settings_title)) { choose(null) }
            }
            WpText(page?.title ?: open.heading, 34f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold, letterSpacing = -0.5f, lineHeight = 1.15f)
            if (page != null) page.content(this) else open.content(this)
            return@Column
        }
        Column {
            BackLink(stringResource(Res.string.settings_home), home)
            WpText(stringResource(Res.string.settings_title), 34f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold, letterSpacing = -0.5f)
        }
        val account = categories.indexOfFirst { it.id == "Account" }
        if (name.isNotBlank()) {
            val i = rememberInteraction()
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = 0.06f))
                    .wpTap(i, { if (account >= 0) choose(account) }).padding(horizontal = 16.dp, vertical = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                Initials(name, 52f, 20f)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    WpText(name.substringBefore(" "), 22f, c.text1, weight = FontWeight.Medium, book = true)
                    WpText(stringResource(Res.string.settings_account_summary), 13f, c.text3)
                }
                WpIconView(WpIcons.chevronRight, 18f, c.text4)
            }
        }
        val yours = categories.indexOfFirst { it.id == YOUR_READING }
        if (yours >= 0) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = 0.06f))) {
            CategoryRow(categories[yours], last = true) { choose(yours) }
        }
        val rest = categories.withIndex().filter { it.value.id != "Account" && it.value.id != YOUR_READING }
        listOf(rest.take(4), rest.drop(4)).filter { it.isNotEmpty() }.forEach { group ->
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = 0.06f))) {
                group.forEachIndexed { n, (index, category) ->
                    CategoryRow(category, last = n == group.lastIndex) { choose(index) }
                }
            }
        }
    }
}

@Composable
private fun CategoryRow(category: Category, last: Boolean, open: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val rule = Color.White.copy(alpha = 0.08f)
    Row(
        Modifier.fillMaxWidth().height(52.dp).wpTap(i, open)
            .drawBehind { if (!last) drawLine(rule, Offset(58.dp.toPx(), size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
            .padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(30.dp).clip(RoundedCornerShape(8.dp)).background(Color.White.copy(alpha = 0.12f)), contentAlignment = Alignment.Center) {
            WpIconView(category.icon, 17f, c.text1)
        }
        WpText(category.name, 16f, c.text1, weight = FontWeight.Medium, maxLines = 1)
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) { category.summary?.let { WpText(it, 15f, c.text3, maxLines = 1) } }
        WpIconView(WpIcons.chevronRight, 16f, c.text4)
    }
}

@Composable
private fun BackLink(label: String, onClick: () -> Unit) {
    val i = rememberInteraction()
    val tv = wp.isTv
    val tint = if (tv && i.focused) Color(0xFF0B0B0C) else wp.colors.text1
    Row(Modifier.height(if (tv) 56.dp else 44.dp).clip(RoundedCornerShape(if (tv) 16.dp else 8.dp)).wpTap(i, onClick)
        .background(if (tv && i.focused) Color(0xFFF5F5F7) else Color.Transparent).padding(horizontal = if (tv) 14.dp else 0.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.chevronLeft, if (tv) 26f else 20f, tint)
        WpText(label, if (tv) 24f else 17f, tint)
    }
}

@Composable
private fun Initials(name: String, size: Float, text: Float) {
    val initials = name.split(' ', '-', '.').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    Box(Modifier.size(size.dp).clip(CircleShape).background(Color(0xFF3A3A3C)), contentAlignment = Alignment.Center) {
        WpText(initials, text, Color.White, weight = FontWeight.SemiBold)
    }
}

/* Tablet: a sidebar of categories beside the chosen one's options. */

private const val YOUR_READING = "Your reading" // i18n-ignore: the section's id

/** The sidebar's order: Your reading first, under the reader's name, then the rest as listed. */
private fun sidebarOrder(categories: List<Category>): List<IndexedValue<Category>> =
    categories.withIndex().sortedBy { if (it.value.id == YOUR_READING) -1 else it.index }

@Composable
private fun TabletSettings(categories: List<Category>, chosen: Int, choose: (Int) -> Unit, name: String,
                           ui: SettingsUi, explanation: (() -> Unit)?) {
    val c = wp.colors
    Row(Modifier.fillMaxSize().padding(start = 40.dp, end = 40.dp, top = 80.dp)) {
        Column(Modifier.width(250.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(bottom = 40.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            if (name.isNotBlank()) {
                Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 18.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Initials(name, 44f, 17f)
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        WpText(name.substringBefore(' '), 17f, c.text1, weight = FontWeight.SemiBold)
                        WpText(stringResource(Res.string.settings_your_kavita_account), 12f, c.text3)
                    }
                }
            }
            sidebarOrder(categories).forEach { (n, category) ->
                val i = rememberInteraction()
                val on = n == chosen
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 44.dp).clip(RoundedCornerShape(10.dp)).semantics { selected = on }
                    .wpTap(i, { choose(n) }).background(if (on) Color.White.copy(alpha = 0.18f) else Color.Transparent)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
                ) {
                    WpIconView(category.icon, 18f, if (on) c.text1 else c.text2)
                    WpText(category.name, 16f, if (on) c.text1 else c.text2, weight = if (on) FontWeight.SemiBold else FontWeight.Medium)
                }
            }
        }
        Column(Modifier.padding(start = 28.dp, top = 4.dp).width(720.dp).fillMaxHeight()
            .verticalScroll(key(chosen, ui.page?.title) { rememberScrollState() }).padding(bottom = 60.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            val open = categories[chosen.coerceIn(categories.indices)]
            val page = ui.page
            if (page != null) BackLink(page.parent?.title ?: open.name) { ui.page = page.parent }
            else if (explanation != null) BackLink(stringResource(Res.string.settings_back_to_explanation), explanation)
            WpText(page?.title ?: open.heading, 30f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            if (page != null) page.content(this) else open.content(this)
        }
    }
}

/* TV: the same split at ten feet, with the remote's focus as the one white row. */

@Composable
private fun TvSettings(categories: List<Category>, chosen: Int, choose: (Int) -> Unit, ui: SettingsUi, serverName: String) {
    val c = wp.colors
    // The remote starts on the chosen section, so the first press moves rather than only landing somewhere.
    val start = ui.tvSection
    LaunchedEffect(Unit) { runCatching { kotlinx.coroutines.delay(60); start.requestFocus() } }
    Box(Modifier.fillMaxSize()) {
        WpText(stringResource(Res.string.settings_title), 56f, c.text1, Modifier.padding(start = 90.dp, top = 70.dp).semantics { heading() }, weight = FontWeight.Bold, letterSpacing = -1f)
        Column(Modifier.padding(start = 90.dp, top = 170.dp).width(560.dp).height(800.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(2.dp)) {
            sidebarOrder(categories).forEach { (n, category) ->
                val i = rememberInteraction()
                val on = n == chosen
                val lit = i.focused
                // Moving onto a category shows its options, as the remote passes over it.
                LaunchedEffect(lit) { if (lit && n != chosen) choose(n) }
                Row(
                    Modifier.fillMaxWidth().height(60.dp).then(if (n == chosen) Modifier.focusRequester(start) else Modifier)
                        .semantics { selected = on }.wpTap(i, { choose(n) }).clip(RoundedCornerShape(18.dp))
                        .background(if (lit) Color(0xFFF5F5F7) else if (on) Color.White.copy(alpha = 0.12f) else Color.Transparent).padding(horizontal = 22.dp),
                    horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
                ) {
                    val tint = if (lit) Color(0xFF0B0B0C) else if (on) c.text1 else c.text3
                    WpIconView(category.icon, 26f, tint)
                    WpText(category.name, 26f, tint, weight = if (on || lit) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
                }
            }
        }
        WpText(stringResource(Res.string.settings_tv_version, AppVersion, serverName), 24f, c.text3, Modifier.padding(start = 90.dp, top = 1000.dp))
        Box(Modifier.padding(start = 720.dp, top = 170.dp).width(1.dp).height(830.dp).background(Color.White.copy(alpha = 0.08f)))
        Column(Modifier.padding(start = 790.dp, top = 170.dp).width(1040.dp).fillMaxHeight()
            .verticalScroll(key(chosen, ui.page?.title) { rememberScrollState() }).padding(bottom = 60.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val page = ui.page
            if (page != null) {
                BackLink(page.parent?.title ?: categories[chosen.coerceIn(categories.indices)].name) { ui.page = page.parent }
                WpText(page.title, 34f, c.text1, Modifier.padding(start = 22.dp, bottom = 8.dp).semantics { heading() }, weight = FontWeight.SemiBold)
                page.content(this)
            } else categories[chosen.coerceIn(categories.indices)].content(this)
        }
    }
}

/**
 * Settings → Reading apps (#129): the OPDS catalog address and a password for each other e-reader app. A password is
 * shown once, opens only the catalog, and can be revoked; each one lists what it downloaded.
 */
@Composable
private fun ReadingApps(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var apps by remember(client) { mutableStateOf<List<ReadingAppPassword>?>(null) }
    var made by remember(client) { mutableStateOf<ReadingAppCreated?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val label = rememberTextFieldState()
    suspend fun reload() {
        try { apps = client.readingApps().passwords } catch (e: Throwable) { message = failure(e).message }
    }
    LaunchedEffect(client) { reload() }
    fun copy(copied: StringResource, select: StringResource, text: String) {
        ui.note = when (model.platform.share(text)) {
            wordperch.ui.screens.Shared.COPIED -> tr(copied)
            wordperch.ui.screens.Shared.SHARED -> null
            wordperch.ui.screens.Shared.NONE -> tr(select)
        }
    }
    val catalog = client.opdsCatalog
    Group(stringResource(Res.string.settings_catalog_address), stringResource(Res.string.settings_catalog_address_note)) {
        Option(stringResource(Res.string.settings_opds_catalog), Trailing.Action(stringResource(Res.string.settings_copy), ButtonKind.SECONDARY) { copy(Res.string.settings_copied_address, Res.string.settings_select_address, catalog) }, catalog)
    }
    made?.let { created ->
        Group(stringResource(Res.string.settings_password_for, created.password.label), stringResource(Res.string.settings_password_once)) {
            Option(stringResource(Res.string.settings_username), Trailing.Action(stringResource(Res.string.settings_copy), ButtonKind.SECONDARY) { copy(Res.string.settings_copied_username, Res.string.settings_select_username, created.password.login) }, created.password.login)
            Option(stringResource(Res.string.settings_password), Trailing.Action(stringResource(Res.string.settings_copy), ButtonKind.SECONDARY) { copy(Res.string.settings_copied_password, Res.string.settings_select_password, created.secret) }, created.secret)
            Option(stringResource(Res.string.settings_entered_it), Trailing.Action(stringResource(Res.string.common_done), ButtonKind.DIMMED) { made = null })
        }
    }
    Group(stringResource(Res.string.settings_add_reading_app)) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            fun add() {
                // A name is only for telling apps apart later; without one the password is still made.
                val name = label.text.toString().trim().ifEmpty { tr(Res.string.settings_reading_app_default) }.take(60)
                scope.launch {
                    message = try {
                        made = client.createReadingApp(name)
                        label.edit { replace(0, length, "") }
                        reload()
                        null
                    } catch (e: ApiException) {
                        if (e.code == "reading_app_limit") tr(Res.string.settings_reading_app_limit) else failure(e).message
                    } catch (e: Throwable) {
                        failure(e).message
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpField(label, stringResource(Res.string.settings_reading_app_name_hint), Modifier.weight(1f), icon = null, onDone = { add() })
                WpButton(stringResource(Res.string.settings_make_password), { add() }, kind = ButtonKind.SECONDARY)
            }
            message?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
        }
    }
    val list = apps
    Group(stringResource(Res.string.settings_your_reading_apps), stringResource(Res.string.settings_your_reading_apps_note)) {
        when {
            list == null -> Option(stringResource(Res.string.settings_loading_plain), Trailing.None)
            list.isEmpty() -> Option(stringResource(Res.string.settings_none_yet), Trailing.None, stringResource(Res.string.settings_reading_apps_empty))
            else -> for (app in list) {
                val now = readingAppNow()
                val used = app.lastUsedAt?.let { stringResource(Res.string.settings_last_used, readingAppAgo(it, now).lowercase()) } ?: stringResource(Res.string.settings_not_used_yet)
                val books = if (app.downloads == 0) stringResource(Res.string.settings_no_downloads)
                    else pluralStringResource(Res.plurals.settings_downloads_count, app.downloads, count(app.downloads))
                val shown = app.recent.firstOrNull()?.let { stringResource(Res.string.settings_downloads_latest, books, it.title) } ?: books
                val about = "${app.login} · $used · $shown"
                if (app.revokedAt != null) Option(app.label, Trailing.Value(stringResource(Res.string.settings_revoked_app)), about)
                else Option(app.label, Trailing.Action(stringResource(Res.string.settings_revoke), ButtonKind.DIMMED) {
                    ui.confirm = Confirm(tr(Res.string.settings_revoke_title, app.label), tr(Res.string.settings_revoke_app_body), tr(Res.string.settings_revoke)) {
                        client.revokeReadingApp(app.id)
                        reload()
                    }
                }, about)
            }
        }
    }
}

/**
 * Settings → Plugins (#95): the registry plugins the owner approved, each with its publisher and what it may do. A
 * plugin serves this reader only while they have it on.
 */
@Composable
private fun ReaderPlugins(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var plugins by remember(client) { mutableStateOf<List<ReaderPlugin>?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(client) {
        try { plugins = client.readerPlugins().plugins } catch (e: Throwable) { problem = failure(e).message }
    }
    val list = plugins
    Group(stringResource(Res.string.settings_plugins_allowed), stringResource(Res.string.settings_plugins_allowed_note)) {
        when {
            list == null -> Option(problem ?: stringResource(Res.string.settings_loading_plain), Trailing.None)
            list.isEmpty() -> Option(stringResource(Res.string.settings_none_yet), Trailing.None, stringResource(Res.string.settings_plugins_empty))
            else -> for (plugin in list) {
                val may = plugin.permissions.map(::pluginAccess)
                val about = listOfNotNull(plugin.description.takeIf { it.isNotBlank() }, stringResource(Res.string.settings_plugin_from, plugin.publisher),
                    may.takeIf { it.isNotEmpty() }?.let { stringResource(Res.string.settings_plugin_may, it.joinToString("; ")) })
                Option(plugin.name, Trailing.Toggle(plugin.on) { on ->
                    scope.launch {
                        try {
                            val changed = client.choosePlugin(plugin.id, on)
                            plugins = plugins?.map { if (it.id == changed.id) changed else it }
                        } catch (e: Throwable) {
                            ui.note = failure(e).message
                        }
                    }
                }, about.joinToString(" "))
            }
        }
    }
}

/** What a plugin's permission lets it do, in a reader's words. */
private fun pluginAccess(permission: String): String = when {
    permission == "library:read" -> tr(Res.string.settings_plugin_library_read)
    permission == "storage" -> tr(Res.string.settings_plugin_storage)
    permission == "text:read" -> tr(Res.string.settings_plugin_text_read)
    permission.startsWith("network:") -> tr(Res.string.settings_plugin_network, permission.removePrefix("network:"))
    else -> permission
}

/**
 * Settings → AI agents (#109): the MCP address and a token for each of the reader's own AI agents. A token is shown
 * once and opens only /mcp. It reads what the reader can; Allow changes lets it add notes and bookmarks. Each quote and
 * change is listed under the token, and a token can be revoked.
 */
@Composable
private fun AgentTokens(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var tokens by remember(client) { mutableStateOf<List<AgentToken>?>(null) }
    var made by remember(client) { mutableStateOf<AgentTokenCreated?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var allowNew by remember { mutableStateOf(false) }
    val label = rememberTextFieldState()
    suspend fun reload() {
        try { tokens = client.agentTokens().tokens } catch (e: Throwable) { message = failure(e).message }
    }
    LaunchedEffect(client) { reload() }
    fun copy(copied: StringResource, select: StringResource, text: String) {
        ui.note = when (model.platform.share(text)) {
            wordperch.ui.screens.Shared.COPIED -> tr(copied)
            wordperch.ui.screens.Shared.SHARED -> null
            wordperch.ui.screens.Shared.NONE -> tr(select)
        }
    }
    val endpoint = client.mcpEndpoint
    Group(stringResource(Res.string.settings_server_address), stringResource(Res.string.settings_server_address_note)) {
        Option(stringResource(Res.string.settings_mcp_address), Trailing.Action(stringResource(Res.string.settings_copy), ButtonKind.SECONDARY) { copy(Res.string.settings_copied_address, Res.string.settings_select_address, endpoint) }, endpoint)
    }
    made?.let { created ->
        Group(stringResource(Res.string.settings_token_for, created.token.label), stringResource(Res.string.settings_token_once)) {
            Option(stringResource(Res.string.settings_token), Trailing.Action(stringResource(Res.string.settings_copy), ButtonKind.SECONDARY) { copy(Res.string.settings_copied_token, Res.string.settings_select_token, created.secret) }, created.secret)
            Option(stringResource(Res.string.settings_added_it), Trailing.Action(stringResource(Res.string.common_done), ButtonKind.DIMMED) { made = null })
        }
    }
    Group(stringResource(Res.string.settings_add_agent)) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            fun add() {
                // A name is only for telling agents apart later; without one the token is still made.
                val name = label.text.toString().trim().ifEmpty { tr(Res.string.settings_agent_default) }.take(60)
                scope.launch {
                    message = try {
                        made = client.createAgentToken(name, allowNew)
                        label.edit { replace(0, length, "") }
                        allowNew = false
                        reload()
                        null
                    } catch (e: ApiException) {
                        if (e.code == "agent_token_limit") tr(Res.string.settings_agent_limit) else failure(e).message
                    } catch (e: Throwable) {
                        failure(e).message
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpField(label, stringResource(Res.string.settings_agent_name_hint), Modifier.weight(1f), icon = null, onDone = { add() })
                WpButton(stringResource(Res.string.settings_make_token), { add() }, kind = ButtonKind.SECONDARY)
            }
            message?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
        }
        Option(stringResource(Res.string.settings_allow_changes), Trailing.Toggle(allowNew) { allowNew = it }, stringResource(Res.string.settings_allow_changes_new))
    }
    val list = tokens
    when {
        list == null -> Group(stringResource(Res.string.settings_your_agents_list)) { Option(stringResource(Res.string.settings_loading_plain), Trailing.None) }
        list.isEmpty() -> Group(stringResource(Res.string.settings_your_agents_list)) { Option(stringResource(Res.string.settings_none_yet), Trailing.None, stringResource(Res.string.settings_agents_empty)) }
        else -> {
            val now = readingAppNow()
            for (token in list.filter { it.revokedAt == null }) {
                val used = token.lastUsedAt?.let { stringResource(Res.string.settings_last_used_lower, readingAppAgo(it, now).lowercase()) } ?: stringResource(Res.string.settings_not_used_yet_lower)
                val changes = if (token.changes == 0) stringResource(Res.string.settings_no_changes) else pluralStringResource(Res.plurals.settings_changes_count, token.changes, count(token.changes))
                Group(token.label, stringResource(Res.string.settings_token_summary, token.hint, used, changes)) {
                    Option(stringResource(Res.string.settings_allow_changes), Trailing.Toggle(token.allowChanges) { allow ->
                        scope.launch {
                            try {
                                val changed = client.allowAgentChanges(token.id, allow)
                                tokens = tokens?.map { if (it.id == changed.id) changed else it }
                            } catch (e: Throwable) {
                                ui.note = failure(e).message
                            }
                        }
                    }, stringResource(Res.string.settings_allow_changes_note))
                    for (activity in token.recent.take(3)) Option(activity.summary, Trailing.Value(readingAppAgo(activity.at, now)))
                    Option(stringResource(Res.string.settings_revoke_token), Trailing.Action(stringResource(Res.string.settings_revoke), ButtonKind.DIMMED) {
                        ui.confirm = Confirm(tr(Res.string.settings_revoke_title, token.label), tr(Res.string.settings_revoke_token_body), tr(Res.string.settings_revoke)) {
                            client.revokeAgentToken(token.id)
                            reload()
                        }
                    })
                }
            }
            val revoked = list.filter { it.revokedAt != null }
            if (revoked.isNotEmpty()) Group(stringResource(Res.string.settings_revoked_group), stringResource(Res.string.settings_revoked_group_note)) {
                for (token in revoked) {
                    val changes = if (token.changes == 0) stringResource(Res.string.settings_no_changes) else pluralStringResource(Res.plurals.settings_changes_count, token.changes, count(token.changes))
                    Option(token.label, Trailing.Value(stringResource(Res.string.settings_revoked)), stringResource(Res.string.settings_token_summary_revoked, token.hint, changes))
                }
            }
        }
    }
}

/** How long a reader's new key lasts, in days; "never" for none. */
private fun apiKeyLifetimes() = listOf("30" to tr(Res.string.settings_api_key_days_30), "90" to tr(Res.string.settings_api_key_days_90),
    "365" to tr(Res.string.settings_api_key_year), "never" to tr(Res.string.settings_api_key_no_expiry))

/**
 * Settings → API keys (#149): keys for the reader's own scripts. Each holds chosen scopes and, if the reader likes, only
 * some of their libraries, and lasts a chosen time. The secret shows once; every request a key makes is listed under it,
 * and a key can be revoked. AI agents keep their own tokens over MCP, one tap away.
 */
@Composable
private fun ApiKeys(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var list by remember(client) { mutableStateOf<wordperch.client.ApiKeyList?>(null) }
    var made by remember(client) { mutableStateOf<wordperch.client.ApiKeyCreated?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var scopes by remember { mutableStateOf(setOf("library:read")) }
    var allLibraries by remember { mutableStateOf(true) }
    var libraries by remember { mutableStateOf(emptySet<String>()) }
    var lifetime by remember { mutableStateOf("90") }
    val label = rememberTextFieldState()
    suspend fun reload() {
        try { list = client.apiKeys() } catch (e: Throwable) { message = failure(e).message }
    }
    LaunchedEffect(client) { reload() }
    /** Copies [text], saying so with [copied], or asks the reader to select it with [select] where nothing can copy. */
    fun copy(copied: StringResource, select: StringResource, text: String) {
        ui.note = when (model.platform.share(text)) {
            wordperch.ui.screens.Shared.COPIED -> tr(copied)
            wordperch.ui.screens.Shared.SHARED -> null
            wordperch.ui.screens.Shared.NONE -> tr(select)
        }
    }
    val endpoint = client.apiEndpoint
    Group(stringResource(Res.string.settings_api_address), stringResource(Res.string.settings_api_address_note)) {
        Option(stringResource(Res.string.admin_address), Trailing.Action(stringResource(Res.string.settings_copy), ButtonKind.SECONDARY) {
            copy(Res.string.settings_api_address_copied, Res.string.settings_api_address_select, endpoint)
        }, endpoint)
    }
    made?.let { created ->
        Group(stringResource(Res.string.settings_api_key_for, created.key.label), stringResource(Res.string.settings_api_key_once)) {
            Option(stringResource(Res.string.settings_key), Trailing.Action(stringResource(Res.string.settings_copy), ButtonKind.SECONDARY) {
                copy(Res.string.settings_api_key_copied, Res.string.settings_api_key_select, created.secret)
            }, created.secret)
            Option(stringResource(Res.string.settings_api_key_added), Trailing.Action(stringResource(Res.string.common_done), ButtonKind.DIMMED) { made = null })
        }
    }
    val choices = list?.libraries.orEmpty()
    Group(stringResource(Res.string.settings_make_a_key)) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            fun add() {
                val name = label.text.toString().trim().ifEmpty { tr(Res.string.settings_api_key_default_name) }.take(60)
                val chosen = if (allLibraries) null else libraries.toList()
                if (scopes.isEmpty()) { message = tr(Res.string.settings_api_key_no_scopes); return }
                if (chosen != null && chosen.isEmpty()) { message = tr(Res.string.settings_api_key_no_libraries); return }
                scope.launch {
                    message = try {
                        made = client.createApiKey(wordperch.client.ApiKeyInput(name, wordperch.ui.screens.setup.apiKeyScopes.map { it.first }.filter { it in scopes },
                            chosen, lifetime.toIntOrNull()))
                        label.edit { replace(0, length, "") }
                        reload()
                        null
                    } catch (e: ApiException) {
                        if (e.code == "api_key_limit") tr(Res.string.settings_api_key_limit) else failure(e).message
                    } catch (e: Throwable) {
                        failure(e).message
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpField(label, stringResource(Res.string.settings_api_key_name_hint), Modifier.weight(1f), icon = null, onDone = { add() })
                WpButton(stringResource(Res.string.settings_make_key), { add() }, kind = ButtonKind.SECONDARY)
            }
            message?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
        }
        for ((id, words) in wordperch.ui.screens.setup.apiKeyScopes) Option(words, Trailing.Toggle(id in scopes) { on ->
            scopes = if (on) scopes + id else scopes - id
        })
        Option(stringResource(Res.string.settings_expires), Trailing.Next(apiKeyLifetimes().first { it.first == lifetime }.second) {
            ui.pick = Pick(tr(Res.string.settings_expires), apiKeyLifetimes(), lifetime) { lifetime = it }
        })
    }
    if (choices.size > 1) Group(stringResource(Res.string.settings_libraries), stringResource(Res.string.settings_api_key_libraries_note)) {
        Option(stringResource(Res.string.settings_all_libraries), Trailing.Toggle(allLibraries) { allLibraries = it }, stringResource(Res.string.settings_all_libraries_note))
        if (!allLibraries) for (library in choices) Option(library.name, Trailing.Toggle(library.id in libraries) { on ->
            libraries = if (on) libraries + library.id else libraries - library.id
        })
    }
    val keys = list?.keys
    val date: (Long) -> String = { wordperch.ui.screens.setup.dateOf(it) }
    when {
        keys == null -> Group(stringResource(Res.string.settings_your_keys)) { Option(stringResource(Res.string.settings_loading_plain), Trailing.None) }
        keys.none { it.revokedAt == null && !it.expired } -> Group(stringResource(Res.string.settings_your_keys)) {
            Option(stringResource(Res.string.settings_none_yet), Trailing.None, stringResource(Res.string.settings_api_keys_empty))
        }
        else -> for (key in keys.filter { it.revokedAt == null && !it.expired }) {
            Group(key.label, wordperch.ui.screens.setup.apiKeyLine(key, date)) {
                Option(stringResource(Res.string.settings_api_key_can), Trailing.Value(""), wordperch.ui.screens.setup.apiKeyScopeWords(key.scopes))
                key.libraries?.let { ids ->
                    val gone = stringResource(Res.string.settings_library_gone)
                    Option(stringResource(Res.string.settings_libraries), Trailing.Value(""), ids.joinToString(", ") { id -> choices.firstOrNull { it.id == id }?.name ?: gone })
                }
                for (use in key.recent.take(3)) Option("${use.method} ${use.path}", Trailing.Value("${use.status} · ${date(use.at)}"))
                Option(stringResource(Res.string.settings_revoke_key), Trailing.Action(stringResource(Res.string.settings_revoke), ButtonKind.DIMMED) {
                    ui.confirm = Confirm(tr(Res.string.settings_revoke_title, key.label), tr(Res.string.settings_revoke_api_key_body), tr(Res.string.settings_revoke)) {
                        client.revokeApiKey(key.id)
                        reload()
                    }
                })
            }
        }
    }
    val ended = keys.orEmpty().filter { it.revokedAt != null || it.expired }
    if (ended.isNotEmpty()) Group(stringResource(Res.string.settings_revoked_expired), stringResource(Res.string.settings_revoked_expired_note)) {
        for (key in ended) Option(key.label, Trailing.Value(stringResource(if (key.revokedAt != null) Res.string.settings_api_key_revoked else Res.string.settings_api_key_expired)),
            wordperch.ui.screens.setup.apiKeyLine(key, date))
    }
    if (model.permissions.intelligence) Group(stringResource(Res.string.settings_agents), stringResource(Res.string.settings_agents_mcp_note)) {
        Option(stringResource(Res.string.settings_agents), Trailing.Next { ui.page = Page(tr(Res.string.settings_agents)) { AgentTokens(model, ui) } })
    }
}

/**
 * Settings → a plugin's page (#107): one row for each plugin that adds a settings view, opening its page. The page is
 * the plugin's view, drawn with the kit; its switches, choices and buttons run on the server.
 */
@Composable
private fun PluginPages(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val views = wordperch.ui.screens.rememberLoad("settings", client) { client.pluginViews("settings") }
    val ready = (views.state as? wordperch.ui.screens.Load.Ready)?.value
    if (ready.isNullOrEmpty()) return
    Group(stringResource(Res.string.settings_plugin_settings), stringResource(Res.string.settings_plugin_settings_note)) {
        for (view in ready) {
            val title = (view.node as? wordperch.client.ViewNode.Section)?.title ?: view.pluginName
            Option(title, Trailing.Next { ui.page = Page(title) { PluginView(model, view, "settings", Modifier.fillMaxWidth(), card = false) } },
                if (title != view.pluginName) stringResource(Res.string.settings_from_plugin, view.pluginName) else null)
        }
    }
}

/** What each event is called in Settings → Automations (#108). */
private val automationEvents = linkedMapOf(
    "highlight.created" to Res.string.settings_highlights, "note.created" to Res.string.settings_notes, "book.finished" to Res.string.settings_event_finished,
    "chapter.completed" to Res.string.settings_event_chapters, "quiz.completed" to Res.string.settings_event_quizzes, "book.added" to Res.string.settings_event_added,
)

/** What [kind] is called, or [kind] itself for an event this app doesn't know yet. */
private fun automationEvent(kind: String) = automationEvents[kind]?.let { tr(it) } ?: kind

private fun automationTarget(target: String) = when (target) {
    "markdown" -> tr(Res.string.settings_target_markdown)
    "webhook" -> tr(Res.string.settings_target_webhook)
    "readwise" -> "Readwise"
    else -> tr(Res.string.settings_target_plugin)
}

private fun automationState(result: AutomationResult?, now: Long): String = when (result?.state) {
    null -> tr(Res.string.settings_nothing_sent)
    "delivered" -> tr(Res.string.settings_sent_ago, readingAppAgo(result.at, now).lowercase())
    "skipped" -> tr(Res.string.settings_skipped_ago, readingAppAgo(result.at, now).lowercase())
    "retrying" -> tr(Res.string.settings_retrying_soon)
    else -> tr(Res.string.settings_stopped_ago, readingAppAgo(result.at, now).lowercase())
}

/**
 * Settings → Automations (#108): each automation sends the events the reader chose to one place, at least once and in
 * order, retrying when that place is down. A webhook's signing secret is shown once. Each automation can be paused,
 * tested, retried and deleted, and lists its recent sends.
 */
@Composable
private fun Automations(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var list by remember(client) { mutableStateOf<AutomationList?>(null) }
    var made by remember(client) { mutableStateOf<AutomationCreated?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var chosen by remember { mutableStateOf<AutomationTarget?>(null) }
    var events by remember { mutableStateOf(setOf("highlight.created", "note.created")) }
    var open by remember { mutableStateOf<String?>(null) }
    var sends by remember { mutableStateOf<List<AutomationDelivery>?>(null) }
    val name = rememberTextFieldState()
    val detail = rememberTextFieldState()
    suspend fun reload() {
        try { list = client.automations() } catch (e: Throwable) { message = failure(e).message }
    }
    LaunchedEffect(client) { reload() }
    made?.let { created ->
        val secret = created.secret
        if (secret != null) Group(stringResource(Res.string.settings_signing_secret_for, created.automation.label), stringResource(Res.string.settings_signing_secret_note)) {
            Option(stringResource(Res.string.settings_secret), Trailing.Action(stringResource(Res.string.settings_copy), ButtonKind.SECONDARY) {
                ui.note = when (model.platform.share(secret)) {
                    wordperch.ui.screens.Shared.COPIED -> tr(Res.string.settings_secret_copied)
                    wordperch.ui.screens.Shared.SHARED -> null
                    wordperch.ui.screens.Shared.NONE -> tr(Res.string.settings_secret_select)
                }
            }, secret)
            Option(stringResource(Res.string.settings_saved_it), Trailing.Action(stringResource(Res.string.common_done), ButtonKind.DIMMED) { made = null })
        }
    }
    val current = list
    if (current == null) { Group(stringResource(Res.string.settings_automations)) { Option(message ?: stringResource(Res.string.settings_loading_plain), Trailing.None) }; return }
    Group(stringResource(Res.string.settings_add_automation_title), stringResource(Res.string.settings_add_automation_note)) {
        for (target in current.targets) {
            val key = target.target + (target.hook?.let { ":${target.plugin}:$it" } ?: "")
            val selected = chosen?.let { it.target + (it.hook?.let { h -> ":${it.plugin}:$h" } ?: "") } == key
            Option(target.label, when {
                !target.available -> Trailing.Value(stringResource(Res.string.common_off))
                selected -> Trailing.Action(stringResource(Res.string.common_cancel), ButtonKind.DIMMED) { chosen = null }
                else -> Trailing.Action(stringResource(Res.string.settings_set_up), ButtonKind.SECONDARY) {
                    chosen = target
                    events = events.filter { it in target.events }.toSet().ifEmpty { setOf(target.events.first()) }
                    detail.edit { replace(0, length, "") }
                }
            }, target.reason ?: when (target.target) {
                "markdown" -> stringResource(Res.string.settings_target_markdown_note)
                "webhook" -> stringResource(Res.string.settings_target_webhook_note)
                "readwise" -> stringResource(Res.string.settings_target_readwise_note)
                else -> stringResource(Res.string.settings_target_plugin_note, target.plugin.toString())
            })
        }
    }
    chosen?.let { target ->
        Group(stringResource(Res.string.settings_what_to_send)) {
            for (kind in target.events) Option(automationEvent(kind), Trailing.Toggle(kind in events) { on ->
                events = if (on) events + kind else (events - kind).ifEmpty { events }
            })
        }
        Group(stringResource(Res.string.settings_details)) {
            Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpField(name, stringResource(Res.string.settings_automation_name_hint), icon = null)
                when (target.target) {
                    "webhook" -> WpField(detail, stringResource(Res.string.settings_webhook_hint), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Uri)
                    "markdown" -> WpField(detail, stringResource(Res.string.settings_folder_hint), icon = null)
                    "readwise" -> WpField(detail, stringResource(Res.string.settings_readwise_hint), icon = null, secret = true)
                }
                WpButton(stringResource(Res.string.settings_add_automation), {
                    scope.launch {
                        val text = detail.text.toString().trim()
                        val input = AutomationInput(target.target, name.text.toString().trim().ifEmpty { target.label }.take(60), events.toList(),
                            url = text.takeIf { target.target == "webhook" }, folder = text.takeIf { target.target == "markdown" },
                            token = text.takeIf { target.target == "readwise" }, plugin = target.plugin, hook = target.hook)
                        message = try {
                            made = client.createAutomation(input)
                            name.edit { replace(0, length, "") }
                            detail.edit { replace(0, length, "") }
                            chosen = null
                            reload()
                            null
                        } catch (e: ApiException) {
                            when (e.code) {
                                "invalid_automation" -> when (target.target) {
                                    "webhook" -> tr(Res.string.settings_automation_bad_url)
                                    "markdown" -> tr(Res.string.settings_automation_bad_folder)
                                    else -> tr(Res.string.settings_automation_bad_other)
                                }
                                "automation_limit" -> tr(Res.string.settings_automation_limit)
                                else -> failure(e).message
                            }
                        } catch (e: Throwable) {
                            failure(e).message
                        }
                    }
                }, kind = ButtonKind.SECONDARY)
                message?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
            }
        }
    }
    if (current.automations.isEmpty()) {
        Group(stringResource(Res.string.settings_your_automations)) { Option(stringResource(Res.string.settings_none_yet), Trailing.None, stringResource(Res.string.settings_automations_empty)) }
        return
    }
    val now = readingAppNow()
    for (automation in current.automations) {
        val what = automation.events.joinToString(", ") { automationEvent(it).lowercase() }.replaceFirstChar(Char::uppercase)
        val waiting = if (automation.waiting > 0) stringResource(Res.string.settings_automation_waiting, automation.waiting) else null
        Group(automation.label, listOfNotNull(automationTarget(automation.target), what, automationState(automation.last, now), waiting).joinToString(" · ")) {
            automation.last?.detail?.let { Option(it, Trailing.None) }
            Option(stringResource(Res.string.settings_paused), Trailing.Toggle(automation.paused) { paused ->
                scope.launch {
                    try { client.changeAutomation(automation.id, AutomationChange(paused = paused)); reload() }
                    catch (e: Throwable) { ui.note = failure(e).message }
                }
            }, stringResource(Res.string.settings_paused_note))
            Option(stringResource(Res.string.settings_send_test), Trailing.Action(stringResource(Res.string.settings_test), ButtonKind.SECONDARY) {
                scope.launch {
                    ui.note = try {
                        val result = client.testAutomation(automation.id)
                        if (result.state == "delivered") tr(Res.string.settings_test_worked, result.detail.orEmpty()).trim() else result.detail ?: tr(Res.string.settings_test_failed)
                    } catch (e: Throwable) { failure(e).message }
                }
            }, stringResource(Res.string.settings_send_test_note))
            if (automation.last?.state == "failed") Option(stringResource(Res.string.settings_retry_failed), Trailing.Action(stringResource(Res.string.settings_retry), ButtonKind.SECONDARY) {
                scope.launch {
                    try { client.retryAutomation(automation.id); reload() } catch (e: Throwable) { ui.note = failure(e).message }
                }
            })
            Option(stringResource(Res.string.settings_recent_sends), Trailing.Action(if (open == automation.id) stringResource(Res.string.settings_hide) else stringResource(Res.string.settings_show), ButtonKind.SECONDARY) {
                if (open == automation.id) { open = null; sends = null } else {
                    open = automation.id; sends = null
                    scope.launch { sends = try { client.automationDeliveries(automation.id).deliveries } catch (e: Throwable) { ui.note = failure(e).message; emptyList() } }
                }
            })
            if (open == automation.id) {
                val recent = sends
                when {
                    recent == null -> Option(stringResource(Res.string.settings_loading_plain), Trailing.None)
                    recent.isEmpty() -> Option(stringResource(Res.string.settings_nothing_sent), Trailing.None)
                    else -> for (send in recent.take(10)) Option(automationEvent(send.kind),
                        Trailing.Value(when (send.state) { "delivered" -> stringResource(Res.string.settings_send_sent); "skipped" -> stringResource(Res.string.settings_send_skipped); "pending" -> stringResource(Res.string.settings_waiting); else -> stringResource(Res.string.settings_send_stopped) }),
                        listOfNotNull(readingAppAgo(send.happenedAt, now), send.detail).joinToString(" · "))
                }
            }
            Option(stringResource(Res.string.settings_delete_automation), Trailing.Action(stringResource(Res.string.settings_delete), ButtonKind.DIMMED) {
                ui.confirm = Confirm(tr(Res.string.settings_delete_named_title, automation.label), tr(Res.string.settings_delete_automation_body), tr(Res.string.settings_delete)) {
                    client.deleteAutomation(automation.id)
                    reload()
                }
            })
        }
    }
}

@OptIn(kotlin.time.ExperimentalTime::class)
private fun readingAppNow(): Long = kotlin.time.Clock.System.now().epochSeconds

private fun readingAppAgo(at: Long, now: Long): String {
    val s = (now - at).coerceAtLeast(0)
    return when {
        s < 60 -> tr(Res.string.settings_ago_now)
        s < 3600 -> tr(Res.string.settings_ago_minutes, s / 60)
        s < 86_400 -> tr(Res.string.settings_ago_hours, s / 3600)
        s < 2 * 86_400 -> tr(Res.string.settings_ago_yesterday)
        else -> tr(Res.string.settings_ago_days, s / 86_400)
    }
}

/** Lets a signed-in reader approve the code a TV shows, after checking which TV asked. */
@Composable
private fun ApprovePairing(model: AppModel, paired: suspend () -> Unit) {
    val code = rememberTextFieldState()
    var candidate by remember { mutableStateOf<PairingCandidate?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val client = model.client ?: return
    fun find() {
        if (code.text.length < 4) return
        scope.launch {
            message = try {
                candidate = client.reviewPairing(code.text.toString())
                null
            } catch (e: ApiException) {
                tr(Res.string.settings_pair_not_found)
            } catch (e: Throwable) {
                failure(e).message
            }
        }
    }
    // The code from a TV's scanned QR code, after signing in if need be (#138): look the TV up at once, so the
    // reader only has to check its name and approve.
    val scanned = model.pendingPair
    LaunchedEffect(scanned) {
        scanned ?: return@LaunchedEffect
        model.pairTaken()
        code.edit { replace(0, length, scanned) }
        find()
    }
    Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText(stringResource(Res.string.settings_pair_intro), 13f, wp.colors.text3, lineHeight = 18f / 13f)
        val pending = candidate
        if (pending == null) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpField(code, stringResource(Res.string.settings_pair_code_hint), Modifier.weight(1f), icon = WpIcons.tv, onDone = { find() })
                WpButton(stringResource(Res.string.settings_find_tv), { find() }, kind = ButtonKind.SECONDARY, enabled = code.text.length >= 4)
            }
        } else {
            WpText(stringResource(Res.string.settings_pair_question, pending.name), 15f, wp.colors.text1)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton(stringResource(Res.string.settings_pair), {
                    scope.launch {
                        message = try {
                            client.approvePairing(pending, code.text.toString())
                            code.edit { replace(0, length, "") }
                            paired()
                            tr(Res.string.settings_paired_done, pending.name)
                        } catch (e: Throwable) {
                            failure(e).message
                        }
                        candidate = null
                    }
                })
                WpButton(stringResource(Res.string.common_cancel), { candidate = null }, kind = ButtonKind.DIMMED)
            }
        }
        message?.let { WpText(it, 13f, wp.colors.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }) }
    }
}

/** This year by the device's clock (UTC), from the days since 1970 by the civil-calendar rule. */
@OptIn(kotlin.time.ExperimentalTime::class)
internal fun currentYear(): Int {
    val days = kotlin.time.Clock.System.now().toEpochMilliseconds().floorDiv(86_400_000L) + 719_468
    val era = days.floorDiv(146_097)
    val doe = days - era * 146_097
    val yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365
    val doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
    val mp = (5 * doy + 2) / 153
    val month = if (mp < 10) mp + 3 else mp - 9
    return (yoe + era * 400 + if (month <= 2) 1 else 0).toInt()
}

@Composable
private fun TabPreview(style: Appearance, chats: Boolean, move: ((Int, Int) -> Unit)? = null) {
    val c = wp.colors
    val phone = wp.isPhone
    val tv = wp.isTv
    val tabs = style.destinations(phone, chats)
    val bar = RoundedCornerShape(36.dp)
    val onMove by rememberUpdatedState(move)
    var dragging by remember { mutableStateOf<Int?>(null) }
    var shift by remember { mutableFloatStateOf(0f) }
    val drag = if (move == null || tv) Modifier else Modifier.pointerInput(tabs.map { it.id }) {
        try {
            detectHorizontalDragGestures(
                onDragStart = { point ->
                    dragging = (point.x / size.width * tabs.size).toInt().coerceIn(tabs.indices)
                    shift = 0f
                },
                onDragCancel = { dragging = null },
                onDragEnd = {
                    dragging?.let { from -> onMove?.invoke(from, (shift * tabs.size / size.width).roundToInt()) }
                    dragging = null
                },
            ) { _, dx ->
                val step = size.width.toFloat() / tabs.size
                dragging?.let { shift = (shift + dx).coerceIn(-it * step, (tabs.lastIndex - it) * step) }
            }
        } finally {
            dragging = null
        }
    }
    Row(Modifier.fillMaxWidth().clip(bar).background(c.raised).padding(5.dp).then(drag)) {
        tabs.forEachIndexed { index, tab ->
            val active = style.start == tab.id
            val held = index == dragging
            Column(Modifier.weight(1f).zIndex(if (held) 1f else 0f).graphicsLayer {
                translationX = if (held) shift else 0f
            }.clip(bar).background(if (held || active) c.selected else Color.Transparent)
                .padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpIconView(tab.icon, if (tv) 26f else 20f, if (active) c.text1 else c.text2)
                if (style.labels) WpText(tab.label, if (tv) 18f else 12f, c.text1, maxLines = 1)
            }
        }
    }
}

@Composable
private fun PlayerPreview(style: Appearance) {
    val c = wp.colors
    val size = if (style.compactPlayer) 18f else if (wp.isTv) 34f else 24f
    Column(Modifier.fillMaxWidth().padding(16.dp), horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (style.sentence) WpText(stringResource(Res.string.settings_player_sentence), 16f, c.text2, book = true)
        Row(horizontalArrangement = Arrangement.spacedBy(24.dp), verticalAlignment = Alignment.CenterVertically) {
            if (!style.compactPlayer && style.playerArt) WpIconView(WpIcons.bookOpen, size, c.text2)
            WpIconView(WpIcons.rotateCcw, size, c.text2)
            WpIconView(WpIcons.play, size * 1.35f, c.text1)
            WpIconView(WpIcons.rotateCw, size, c.text2)
        }
    }
}

@Composable
private fun ArrangeTabs(model: AppModel) {
    val style = model.style.value
    val phone = wp.isPhone
    val tv = wp.isTv
    val c = wp.colors
    val chats = model.hasChats
    val tabs = style.destinations(phone, chats)
    TabPreview(style, chats) { from, delta ->
        if (delta != 0) model.style.apply(style.moveTab(phone, from, delta, chats))
    }
    Group(if (tv) stringResource(Res.string.settings_tab_order) else stringResource(Res.string.settings_tab_order_drag), stringResource(Res.string.settings_tab_order_note)) {
        tabs.forEachIndexed { index, tab ->
            Row(Modifier.fillMaxWidth().padding(horizontal = if (tv) 24.dp else 14.dp, vertical = 9.dp),
                horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 10.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpIconView(tab.icon, if (tv) 29f else 21f, c.text2)
                WpText(tab.label, if (tv) 28f else 16f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                if (index == 0) Spacer(Modifier.size(if (tv) 72.dp else 46.dp))
                else ToolbarButton(WpIcons.arrowLeft, stringResource(Res.string.settings_move_tab_left, tab.label)) { model.style.apply(style.moveTab(phone, index, -1, chats)) }
                if (index == tabs.lastIndex) Spacer(Modifier.size(if (tv) 72.dp else 46.dp))
                else ToolbarButton(WpIcons.arrowRight, stringResource(Res.string.settings_move_tab_right, tab.label)) { model.style.apply(style.moveTab(phone, index, 1, chats)) }
            }
        }
    }
    WpButton(stringResource(Res.string.settings_restore_tab_order), { model.style.apply(style.copy(order = emptyList())) }, kind = ButtonKind.SECONDARY)
}

/* Your reading (#140): statistics, goals and history, from what the reader's devices already send while reading. */

/** The reader's statistics, loaded when Settings opens so the section's summary can show the streak. */
private class StatsHolder(private val client: WordPerchClient?, private val zone: String, private val display: Boolean,
                          private val scope: CoroutineScope) {
    var stats by mutableStateOf<wordperch.reader.ReadingStats?>(null)
    var failed by mutableStateOf(false)
    fun load() {
        val c = client ?: return
        scope.launch {
            runCatching { c.readingStats(zone, display) }
                .onSuccess { stats = it; failed = false }.onFailure { if (stats == null) failed = true }
        }
    }
    fun summary(): String? = stats?.let { s ->
        if (s.streak.days > 1) tr(Res.string.settings_streak_summary, s.streak.days) else tr(Res.string.settings_this_week_summary, readingTimeText(s.week.minutes))
    }
}

private fun bookGoals() = listOf("0" to tr(Res.string.settings_no_goal)) + listOf(6, 12, 20, 26, 52, 100).map { "$it" to tr(Res.string.settings_goal_books, it) }
private fun minuteGoals() = listOf("0" to tr(Res.string.settings_no_goal)) + listOf(10, 15, 20, 30, 45, 60, 90).map { "$it" to tr(Res.string.settings_goal_minutes, it) }

@Composable
private fun YourReading(model: AppModel, client: WordPerchClient?, holder: StatsHolder, ui: SettingsUi) {
    val c = wp.colors
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    val s = holder.stats
    if (s == null) {
        if (holder.failed) Group(null, stringResource(Res.string.settings_stats_failed)) {}
        else Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            repeat(3) { wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(if (tv) 90.dp else 64.dp)) }
        }
        return
    }
    var period by remember { mutableStateOf(0) }
    val periods = listOf(stringResource(Res.string.settings_this_week) to s.week, stringResource(Res.string.settings_this_month) to s.month, stringResource(Res.string.settings_this_year) to s.year)
    if (tv) {
        // The TV reads the reader's statistics and changes none of them.
        WpText(stringResource(Res.string.settings_this_week), 24f, c.text3, Modifier.padding(start = 22.dp).semantics { heading() }, weight = FontWeight.Bold)
        StatTiles(s.week, Modifier.padding(horizontal = 22.dp))
        WpText(stringResource(Res.string.settings_this_year), 24f, c.text3, Modifier.padding(start = 22.dp, top = 12.dp).semantics { heading() }, weight = FontWeight.Bold)
        StatTiles(s.year, Modifier.padding(horizontal = 22.dp))
    } else {
        WpSegmented(periods.map { it.first }, period, { period = it })
        StatTiles(periods[period].second)
    }

    fun setGoals(books: Int?, minutes: Int?) {
        val c2 = client ?: return
        scope.launch {
            runCatching { c2.setReadingGoals(wordperch.reader.GoalsChange(books, minutes, s.goals.revision)) }
                .onSuccess { holder.load() }
                .onFailure { e ->
                    holder.load()
                    ui.note = if ((e as? ApiException)?.code == "reading_goals_changed") tr(Res.string.settings_goals_changed)
                        else tr(Res.string.settings_goal_not_saved)
                }
        }
    }
    val goals = s.goals
    val anyGoal = goals.booksPerYear != null || goals.minutesPerDay != null
    if (anyGoal || !tv) Group(stringResource(Res.string.settings_goals), if (tv) stringResource(Res.string.settings_goals_tv) else
        stringResource(Res.string.settings_goals_note)) {
        if (anyGoal) Row(Modifier.fillMaxWidth().padding(vertical = if (tv) 12.dp else 18.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
            goals.booksPerYear?.let { GoalRing(s.year.booksFinished, it, stringResource(Res.string.settings_goal_unit_books), stringResource(Res.string.settings_books_this_year)) }
            goals.minutesPerDay?.let { GoalRing(s.minutesToday, it, stringResource(Res.string.settings_goal_unit_minutes), stringResource(Res.string.settings_minutes_today)) }
        }
        if (!tv) {
            Option(stringResource(Res.string.settings_books_a_year), Trailing.Next(goals.booksPerYear?.let { stringResource(Res.string.settings_goal_books, it) } ?: stringResource(Res.string.settings_no_goal)) {
                ui.pick = Pick(tr(Res.string.settings_books_a_year), bookGoals(), "${goals.booksPerYear ?: 0}") { setGoals(it.toInt().takeIf { n -> n > 0 }, goals.minutesPerDay) }
            })
            Option(stringResource(Res.string.settings_minutes_a_day), Trailing.Next(goals.minutesPerDay?.let { stringResource(Res.string.settings_goal_minutes, it) } ?: stringResource(Res.string.settings_no_goal)) {
                ui.pick = Pick(tr(Res.string.settings_minutes_a_day), minuteGoals(), "${goals.minutesPerDay ?: 0}") { setGoals(goals.booksPerYear, it.toInt().takeIf { n -> n > 0 }) }
            })
        }
    }
    Group(stringResource(Res.string.settings_streak)) {
        Option(streakText(s.streak), Trailing.None, streakNote(s.streak))
    }
    Group(stringResource(Res.string.settings_pace)) {
        Option(s.wordsPerMinute?.let { stringResource(Res.string.settings_words_a_minute, it) } ?: stringResource(Res.string.settings_not_measured), Trailing.None, speedText(s.wordsPerMinute, model.readingSpeed))
    }
    Group(stringResource(Res.string.settings_calendar)) {
        Box(Modifier.padding(horizontal = if (tv) 22.dp else 16.dp, vertical = if (tv) 12.dp else 14.dp)) { HeatStrip(s) }
    }
    if (s.books.isNotEmpty()) Group(stringResource(Res.string.settings_books_title), if (tv) null else stringResource(Res.string.settings_books_note)) {
        for (book in s.books.take(if (tv) 12 else 200)) {
            val line = bookLine(book, s.today) + (ratingText(book.rating)?.let { " · $it" } ?: "")
            if (tv) Option(book.title, Trailing.None, line)
            else Option(book.title, Trailing.Next {
                ui.page = Page(book.title) { BookFinishes(book.bookId, client, holder, ui) }
            }, line)
        }
    }
    val counting = s.countingSinceDay?.let { stringResource(Res.string.settings_counting_since, statsDate(it, s.today)) }
        ?: stringResource(Res.string.settings_counting_next)
    WpText(counting,
        if (tv) 20f else 13f, c.text3, Modifier.padding(horizontal = if (tv) 22.dp else 4.dp), lineHeight = if (tv) 28f / 20f else 18f / 13f)
}

/** One book's history: each finish, which the reader can move or remove, and a way to add one. */
@Composable
private fun BookFinishes(bookId: String, client: WordPerchClient?, holder: StatsHolder, ui: SettingsUi) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    val s = holder.stats ?: return
    val book = s.books.firstOrNull { it.bookId == bookId } ?: return
    var editing by remember { mutableStateOf<Long?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val field = rememberTextFieldState()
    fun start(at: Long, day: Long) { editing = at; error = null; field.edit { replace(0, length, isoDate(day)) } }
    fun send(change: wordperch.reader.FinishChange) {
        val c2 = client ?: return
        busy = true
        scope.launch {
            runCatching { c2.changeFinish(change) }
                .onSuccess { editing = null; holder.load() }
                .onFailure { e ->
                    error = when ((e as? ApiException)?.code) {
                        "finish_exists" -> tr(Res.string.settings_finish_exists)
                        "invalid_finish" -> tr(Res.string.settings_finish_invalid)
                        "book_not_found" -> tr(Res.string.settings_finish_no_book)
                        else -> tr(Res.string.settings_finish_failed)
                    }
                }
            busy = false
        }
    }
    Group(null) {
        Option(stringResource(Res.string.settings_started), Trailing.Value(book.startedDay?.let { statsDate(it, s.today) } ?: stringResource(Res.string.settings_before_stats)))
        Option(stringResource(Res.string.settings_time_reading), Trailing.Value(readingTimeText(book.minutes)))
        ratingText(book.rating)?.let { Option(stringResource(Res.string.settings_your_rating), Trailing.Value(it)) }
    }
    Group(stringResource(Res.string.settings_finished), stringResource(Res.string.settings_finished_note)) {
        book.finishes.zip(book.finishDays).forEach { (at, day) ->
            Option(statsDate(day, s.today), Trailing.Action(stringResource(Res.string.settings_change)) { start(at, day) })
        }
        Option(stringResource(Res.string.settings_add_finish), Trailing.Action(stringResource(Res.string.settings_add)) { start(-1L, s.today) })
    }
    val at = editing ?: return
    val adding = at == -1L
    Group(if (adding) stringResource(Res.string.settings_add_finish) else stringResource(Res.string.settings_change_finish)) {
        Option(stringResource(Res.string.settings_date), Trailing.None, stringResource(Res.string.settings_date_note, isoDate(s.today)), below = {
            WpField(field, isoDate(s.today), Modifier.fillMaxWidth(), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Number)
        })
        Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton(stringResource(Res.string.common_save), {
                val day = parseStatsDate(field.text.toString())
                if (day == null || day > s.today) error = tr(Res.string.settings_date_invalid)
                else send(wordperch.reader.FinishChange(bookId, at.takeIf { !adding }, wordperch.reader.finishAtNoon(day)))
            }, enabled = !busy, compact = true)
            if (!adding) WpButton(stringResource(Res.string.common_remove), { send(wordperch.reader.FinishChange(bookId, at, null)) }, kind = ButtonKind.SECONDARY, enabled = !busy, compact = true)
            WpButton(stringResource(Res.string.common_cancel), { editing = null; error = null }, kind = ButtonKind.SECONDARY, compact = true)
        }
        error?.let {
            WpText(it, 13f, c.error, Modifier.padding(start = 16.dp, end = 16.dp, bottom = 14.dp).semantics { liveRegion = LiveRegionMode.Polite })
        }
    }
}

/* Your fonts (#144). */

/** "3 typefaces", for the row that opens them. Suspends while it picks the count's plural form. */
internal suspend fun fontCount(f: wordperch.reader.ReaderFonts): String {
    val n = f.families.size
    return if (n == 0) tr(Res.string.settings_fonts_none) else wordperch.ui.screens.i18n.plural(Res.plurals.settings_typefaces_count, n, count(n))
}

/** A size in bytes as a reader reads it: "840 KB", "12.4 MB". */
internal fun fontSize(bytes: Long): String = when {
    bytes < 1024 * 1024 -> "${((bytes + 1023) / 1024).coerceAtLeast(1)} KB" // i18n-ignore: a unit symbol
    else -> (bytes * 10 / (1024 * 1024)).let { tenths ->
        val locale = Words.locale ?: UiLocale("en")
        if (tenths % 10 == 0L) locale.number(tenths / 10) else locale.decimal(tenths / 10.0)
    } + " MB" // i18n-ignore: a unit symbol
}

/** What went wrong with a font, in words that say what to do. */
internal fun fontProblem(code: String?): String = when (code) {
    "font_too_large" -> tr(Res.string.settings_font_too_large)
    "font_unreadable" -> tr(Res.string.settings_font_unreadable)
    "font_collection" -> tr(Res.string.settings_font_collection)
    "font_limit" -> tr(Res.string.settings_font_limit)
    "font_not_found" -> tr(Res.string.settings_font_not_found)
    "invalid_font_name" -> tr(Res.string.settings_font_bad_name)
    else -> tr(Res.string.settings_font_failed)
}

@Composable
private fun TypefaceOption(look: ReaderLook, ui: SettingsUi, label: String = stringResource(Res.string.settings_typeface)) {
    val own = ReaderTypefaces.fonts?.families?.keys.orEmpty()
    val faces = listOf("newsreader" to "Newsreader", "inter" to "Inter") + own.map { "font:$it" to it } // i18n-ignore: typeface names
    Option(label, Trailing.Next(faces.firstOrNull { it.first == look.font }?.second ?: "Newsreader") { // i18n-ignore: a typeface's name
        ui.pick = Pick(label, faces, look.font) { look.typeface(it) }
    })
}

@Composable
private fun LayoutOption(look: ReaderLook, control: LayoutControl, ui: SettingsUi) {
    val stored = look.stored(control)
    Option(control.title, Trailing.Next(control.label(stored)) {
        ui.pick = Pick(control.title, control.presets.map { it.first to it.second }, control.choice(stored)) { look.set(control, it) }
    })
}

/** The reader's fonts: add, rename and remove them. On a TV, only a list, since a TV can't pick a file. */
@Composable
private fun ColumnScope.YourFonts(model: AppModel, ui: SettingsUi, look: ReaderLook) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    val client = model.client
    val display = model.session is Session.Display
    val fonts = ReaderTypefaces.fonts
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { ReaderTypefaces.refresh(model, display) }
    fun add() {
        val api = client ?: return
        scope.launch {
            val file = model.platform.pickFile(".ttf,.otf,.woff,.woff2,font/ttf,font/otf,font/woff,font/woff2") ?: return@launch
            if (file.size > wordperch.reader.ReaderFonts.MAX_FILE_BYTES) { ui.note = fontProblem("font_too_large"); return@launch }
            busy = true
            ui.note = tr(Res.string.settings_checking_font)
            ui.note = runCatching { api.addFont("", file) }.fold({ f ->
                ReaderTypefaces.refresh(model, display)
                tr(Res.string.settings_font_added, f.family, f.style)
            }) { e -> fontProblem((e as? ApiException)?.code) }
            busy = false
        }
    }
    val canAdd = !wp.isTv && !display && model.platform.canPickFiles && client != null
    Group(null, if (canAdd) stringResource(Res.string.settings_fonts_add_note)
        else stringResource(if (wp.isTv) Res.string.settings_fonts_elsewhere_tv else Res.string.settings_fonts_elsewhere_device)) {
        if (canAdd) Option(stringResource(Res.string.settings_add_font), Trailing.Action(if (busy) stringResource(Res.string.settings_adding) else stringResource(Res.string.settings_add)) { if (!busy) add() })
        fonts?.let { f ->
            val used = f.fonts.sumOf { it.size }
            Option(stringResource(Res.string.settings_font_room), Trailing.Value(stringResource(Res.string.settings_font_room_value, f.fonts.size, f.maxFonts, fontSize(used), fontSize(f.maxTotalBytes))))
        }
    }
    val families = fonts?.families.orEmpty()
    if (fonts != null && families.isEmpty()) {
        WpText(stringResource(Res.string.settings_no_fonts), 15f, c.text3, Modifier.padding(16.dp))
        return
    }
    if (families.isNotEmpty()) Group(stringResource(Res.string.settings_typefaces)) {
        for ((name, files) in families) {
            val scripts = files.flatMap { it.scripts }.distinct()
            val detail = listOf(if (files.size == 1) files[0].style else stringResource(Res.string.settings_font_styles, files.size)) + scripts.take(2)
            Option(name, Trailing.Next(detail.joinToString(", ")) { ui.page = Page(name) { FontFamilyPage(model, ui, look, name) } })
        }
    }
}

/** One typeface: a sample in it, its files, and renaming or removing it. */
@Composable
private fun ColumnScope.FontFamilyPage(model: AppModel, ui: SettingsUi, look: ReaderLook, start: String) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    val client = model.client
    val display = model.session is Session.Display
    var name by remember { mutableStateOf(start) }
    val files = ReaderTypefaces.fonts?.families?.get(name)
    LaunchedEffect(name) { ReaderTypefaces.load(model, display, name) }
    if (files == null) {
        WpText(stringResource(Res.string.settings_typeface_removed), 15f, c.text3, Modifier.padding(16.dp))
        return
    }
    val family = ReaderTypefaces.family(name)
    Column(Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = 0.06f)).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(stringResource(Res.string.settings_font_sample), 12f, c.text3, weight = FontWeight.SemiBold)
        WpText(if (files.any { "Han" in it.scripts }) stringResource(Res.string.settings_font_sample_han) else stringResource(Res.string.settings_preview_text), // i18n-ignore: a script code
            19f, c.reading, lineHeight = 1.4f, family = family ?: wp.book)
        if (family == null) WpText(stringResource(Res.string.settings_loading_typeface), 12f, c.text3)
    }
    val editable = !wp.isTv && !display && client != null
    Group(null) {
        val chosen = look.font == "font:$name"
        Option(if (chosen) stringResource(Res.string.settings_your_typeface) else stringResource(Res.string.settings_read_in, name), if (chosen) Trailing.Value(stringResource(Res.string.settings_on_this_device)) else Trailing.Action(stringResource(Res.string.settings_use)) { look.typeface("font:$name") },
            stringResource(if (wp.isTv) Res.string.settings_typeface_default_tv else Res.string.settings_typeface_default_device))
    }
    Group(stringResource(Res.string.settings_files)) {
        for (f in files) {
            val about = listOf(f.format.uppercase(), fontSize(f.size)) + listOfNotNull("variable".takeIf { f.variable })
            Option(if (f.italic && "italic" !in f.style.lowercase()) stringResource(Res.string.settings_font_style_italic, f.style) else f.style,
                if (editable) Trailing.Action(stringResource(Res.string.common_remove)) {
                    ui.confirm = Confirm(tr(Res.string.settings_remove_named_title, f.style), tr(Res.string.settings_remove_font_body, name, f.style), tr(Res.string.common_remove)) {
                        runCatching { client!!.removeFont(f.id) }.onFailure { ui.note = fontProblem((it as? ApiException)?.code) }
                        ReaderTypefaces.refresh(model, display)
                    }
                } else Trailing.Value(about.joinToString(", ")),
                about.joinToString(", ").takeIf { editable })
        }
    }
    if (!editable) return
    val field = rememberTextFieldState(name)
    var error by remember { mutableStateOf<String?>(null) }
    Group(stringResource(Res.string.settings_name), stringResource(Res.string.settings_rename_note)) {
        Option(stringResource(Res.string.settings_typeface_name), Trailing.None, below = {
            WpField(field, name, Modifier.fillMaxWidth(), icon = null)
        })
        Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton(stringResource(Res.string.settings_rename), {
                val to = field.text.toString().trim()
                if (to == name) return@WpButton
                scope.launch {
                    runCatching { client!!.renameFont(files.first().id, to) }
                        .onSuccess {
                            val wasChosen = look.font == "font:$name"
                            ReaderTypefaces.refresh(model, display)
                            if (wasChosen) look.typeface("font:$to")
                            name = to; error = null
                        }
                        .onFailure { error = fontProblem((it as? ApiException)?.code) }
                }
            }, compact = true)
        }
        error?.let { WpText(it, 13f, c.error, Modifier.padding(start = 16.dp, end = 16.dp, bottom = 14.dp).semantics { liveRegion = LiveRegionMode.Polite }) }
    }
}

/** This reader's jobs on the server and the server's own, as they run; a TV reads them for its reader (#150). */
@Composable
private fun ServerWork(model: AppModel) {
    val client = model.client
    val display = model.session is Session.Display
    var jobs by remember(client) { mutableStateOf<List<wordperch.client.ServerJob>?>(null) }
    LaunchedEffect(client, display) {
        while (client != null) {
            try {
                jobs = client.serverJobs(display)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Throwable) {
                // The last list stays until the server answers again.
            }
            kotlinx.coroutines.delay(5_000)
        }
    }
    val shown = jobs.orEmpty()
    if (shown.isEmpty()) {
        Option(stringResource(Res.string.settings_server_work), Trailing.Value(if (jobs == null) "…" else stringResource(Res.string.settings_nothing_running)),
            stringResource(Res.string.settings_server_work_note))
        return
    }
    shown.forEach { job ->
        val detail = if (job.state == "failed") stringResource(Res.string.settings_job_failed_note) else wordperch.ui.screens.setup.jobProgress(job)
        Option(job.title, Trailing.Value(wordperch.ui.screens.setup.jobState(job)), detail)
    }
}
