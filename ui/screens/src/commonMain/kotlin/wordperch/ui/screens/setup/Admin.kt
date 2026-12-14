package wordperch.ui.screens.setup

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.adminApiKeys
import wordperch.client.createAdminApiKey
import wordperch.client.revokeAdminApiKey
import wordperch.client.AdminHome
import wordperch.client.AdminHomeChange
import wordperch.client.AdminHomeDateInput
import wordperch.client.AdminHomeEdition
import wordperch.client.AdminOverview
import wordperch.client.adminHome
import wordperch.client.addAdminHomeDate
import wordperch.client.changeAdminHome
import wordperch.client.removeAdminHomeDate
import wordperch.client.AgentRuntimeStatus
import wordperch.client.HarnessReadiness
import wordperch.client.AgentImage
import wordperch.client.AgentRun
import wordperch.client.AgentRollbackRefused
import wordperch.client.rollBackAgentImage
import wordperch.client.EgressProxyStatus
import wordperch.client.EgressRefusal
import wordperch.client.agentRuntime
import wordperch.client.AdminPlugin
import wordperch.client.AdminReader
import wordperch.client.ReaderPermissions
import wordperch.client.GroupPermission
import wordperch.client.ReaderPermissionsPage
import wordperch.client.IdentitySetup
import wordperch.client.IdentitySetupChange
import wordperch.client.groupPermissions
import wordperch.client.identitySetup
import wordperch.client.passwordSignIn
import wordperch.client.readerSignInEmail
import wordperch.client.removeIdentitySetup
import wordperch.client.saveIdentitySetup
import wordperch.client.unlinkReaderOidc
import wordperch.client.useGroupPermissions
import wordperch.study.UsageSummary
import wordperch.ui.screens.settings.label
import wordperch.ui.screens.settings.used
import wordperch.client.changeReaderPermissions
import wordperch.client.readerPermissions
import wordperch.client.ApiException
import wordperch.client.FeedbackItem
import wordperch.client.ServerJob
import wordperch.client.adminServerJobs
import wordperch.client.controlJob
import wordperch.client.startBackup
import wordperch.client.LocalProviderGrant
import wordperch.client.LocalProviderGrantUpdate
import wordperch.client.PluginRefused
import wordperch.client.ReaderInvitation
import wordperch.client.ServerSettings
import wordperch.client.ReaderOpenCode
import wordperch.client.SourceReplacementPreview
import wordperch.client.WordPerchClient
import wordperch.client.activateReplacement
import wordperch.client.adminFeedback
import wordperch.client.adminJobAction
import wordperch.client.adminJobs
import wordperch.client.adminModels
import wordperch.client.adminOverview
import wordperch.client.PluginRegistry
import wordperch.client.PluginRegistryEntry
import wordperch.client.addPluginRegistry
import wordperch.client.adminPlugins
import wordperch.client.installFromRegistry
import wordperch.client.pluginRegistries
import wordperch.client.pluginRegistryListing
import wordperch.client.removePluginRegistry
import wordperch.client.adminReaders
import wordperch.client.approvePlugin
import wordperch.client.changeProviderGrant
import wordperch.client.changeServerSettings
import wordperch.client.configurePlugin
import wordperch.client.deleteMetadataSchedule
import wordperch.client.installPlugin
import wordperch.client.inviteReader
import wordperch.client.localProviderStatus
import wordperch.client.markFeedback
import wordperch.client.metadataSchedules
import wordperch.client.pauseMetadataSchedule
import wordperch.client.previewReplacement
import wordperch.client.providerGrants
import wordperch.client.removePlugin
import wordperch.client.replyFeedback
import wordperch.client.scheduleMetadata
import wordperch.client.serverSettings
import wordperch.client.setPluginEnabled
import wordperch.client.startMetadataBatch
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.DraftPrompt
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.LocalSheetDismiss
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.rememberDraftGuard
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSwitch
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Problem
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.failure
import wordperch.ui.screens.library.SectionLabel
import wordperch.ui.screens.reader.operationUuid
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.zIndex
import wordperch.client.AdminLibraries
import wordperch.client.AdminLibrary
import wordperch.client.LibraryKind
import wordperch.client.NewLibrary
import wordperch.client.adminLibraries
import wordperch.client.addLibrary
import wordperch.client.enableLibrary
import wordperch.client.orderLibraries
import wordperch.client.removeLibrary
import wordperch.client.setReaderAccounts
import wordperch.ui.kit.WpIconButton
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringArrayResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.LocalUiLocale
import wordperch.ui.screens.i18n.dayMonth
import wordperch.ui.screens.i18n.decimal
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.admin_add_a_library
import wordperch.ui.screens.resources.admin_add_group
import wordperch.ui.screens.resources.admin_add_library
import wordperch.ui.screens.resources.admin_add_library_none
import wordperch.ui.screens.resources.admin_admin_groups
import wordperch.ui.screens.resources.admin_admin_groups_help
import wordperch.ui.screens.resources.admin_all_libraries
import wordperch.ui.screens.resources.admin_api_keys_subtitle
import wordperch.ui.screens.resources.admin_back_up_now
import wordperch.ui.screens.resources.admin_backchannel_logout
import wordperch.ui.screens.resources.admin_backup_queued
import wordperch.ui.screens.resources.admin_backup_queued_note
import wordperch.ui.screens.resources.admin_claude_confirm
import wordperch.ui.screens.resources.admin_claude_not_offered
import wordperch.ui.screens.resources.admin_claude_question_code
import wordperch.ui.screens.resources.admin_claude_question_plan
import wordperch.ui.screens.resources.admin_claude_question_terms
import wordperch.ui.screens.resources.admin_claude_question_trust
import wordperch.ui.screens.resources.admin_claude_question_use
import wordperch.ui.screens.resources.admin_claude_readers
import wordperch.ui.screens.resources.admin_claude_readers_off
import wordperch.ui.screens.resources.admin_claude_readers_on
import wordperch.ui.screens.resources.admin_claude_readers_switch
import wordperch.ui.screens.resources.admin_client_id
import wordperch.ui.screens.resources.admin_client_secret
import wordperch.ui.screens.resources.admin_client_secret_kept
import wordperch.ui.screens.resources.admin_client_secret_public
import wordperch.ui.screens.resources.admin_codex_needs_reader
import wordperch.ui.screens.resources.admin_codex_not_offered
import wordperch.ui.screens.resources.admin_codex_off
import wordperch.ui.screens.resources.admin_codex_on
import wordperch.ui.screens.resources.admin_codex_on_you
import wordperch.ui.screens.resources.admin_codex_operator
import wordperch.ui.screens.resources.admin_codex_switch
import wordperch.ui.screens.resources.admin_codex_term_explain
import wordperch.ui.screens.resources.admin_codex_term_only_you
import wordperch.ui.screens.resources.admin_codex_term_plan
import wordperch.ui.screens.resources.admin_codex_term_vault
import wordperch.ui.screens.resources.admin_column_download
import wordperch.ui.screens.resources.admin_column_group
import wordperch.ui.screens.resources.admin_column_metadata
import wordperch.ui.screens.resources.admin_column_recent_runs
import wordperch.ui.screens.resources.admin_column_refused
import wordperch.ui.screens.resources.admin_column_result
import wordperch.ui.screens.resources.admin_column_upload
import wordperch.ui.screens.resources.admin_column_why
import wordperch.ui.screens.resources.admin_copy_key
import wordperch.ui.screens.resources.admin_disable
import wordperch.ui.screens.resources.admin_email_in_use
import wordperch.ui.screens.resources.admin_enable
import wordperch.ui.screens.resources.admin_find_free_models
import wordperch.ui.screens.resources.admin_free_model
import wordperch.ui.screens.resources.admin_free_model_help
import wordperch.ui.screens.resources.admin_free_model_placeholder
import wordperch.ui.screens.resources.admin_free_trade_off
import wordperch.ui.screens.resources.admin_group_download
import wordperch.ui.screens.resources.admin_group_intelligence
import wordperch.ui.screens.resources.admin_group_libraries
import wordperch.ui.screens.resources.admin_group_metadata
import wordperch.ui.screens.resources.admin_group_name_placeholder
import wordperch.ui.screens.resources.admin_group_upload
import wordperch.ui.screens.resources.admin_groups_saved
import wordperch.ui.screens.resources.admin_harness_image
import wordperch.ui.screens.resources.admin_identity_provider
import wordperch.ui.screens.resources.admin_image_recipe
import wordperch.ui.screens.resources.admin_image_unverified
import wordperch.ui.screens.resources.admin_invalid_email
import wordperch.ui.screens.resources.admin_invalid_group_permissions
import wordperch.ui.screens.resources.admin_issuer
import wordperch.ui.screens.resources.admin_issuer_url
import wordperch.ui.screens.resources.admin_job_for
import wordperch.ui.screens.resources.admin_job_percent_done
import wordperch.ui.screens.resources.admin_job_queued_at
import wordperch.ui.screens.resources.admin_job_state_at
import wordperch.ui.screens.resources.admin_jobs_attention
import wordperch.ui.screens.resources.admin_jobs_finished
import wordperch.ui.screens.resources.admin_jobs_open
import wordperch.ui.screens.resources.admin_jobs_open_empty
import wordperch.ui.screens.resources.admin_jobs_subtitle
import wordperch.ui.screens.resources.admin_kavita_passwords
import wordperch.ui.screens.resources.admin_kept_for_rollback
import wordperch.ui.screens.resources.admin_rollback_nothing
import wordperch.ui.screens.resources.admin_key_1_year
import wordperch.ui.screens.resources.admin_key_30_days
import wordperch.ui.screens.resources.admin_key_90_days
import wordperch.ui.screens.resources.admin_key_default_name
import wordperch.ui.screens.resources.admin_key_for
import wordperch.ui.screens.resources.admin_key_name_placeholder
import wordperch.ui.screens.resources.admin_key_no_expiry
import wordperch.ui.screens.resources.admin_key_revoked_note
import wordperch.ui.screens.resources.admin_key_shown_once
import wordperch.ui.screens.resources.admin_keys_empty
import wordperch.ui.screens.resources.admin_keys_ended
import wordperch.ui.screens.resources.admin_libraries_change_failed
import wordperch.ui.screens.resources.admin_libraries_empty
import wordperch.ui.screens.resources.admin_libraries_order_subtitle
import wordperch.ui.screens.resources.admin_library_already_added
import wordperch.ui.screens.resources.admin_library_books
import wordperch.ui.screens.resources.admin_library_connected
import wordperch.ui.screens.resources.admin_library_disabled
import wordperch.ui.screens.resources.admin_library_drag
import wordperch.ui.screens.resources.admin_library_invalid
import wordperch.ui.screens.resources.admin_library_linked_readers
import wordperch.ui.screens.resources.admin_library_move_down
import wordperch.ui.screens.resources.admin_library_move_up
import wordperch.ui.screens.resources.admin_library_name_help
import wordperch.ui.screens.resources.admin_library_name_placeholder
import wordperch.ui.screens.resources.admin_library_remove_confirm
import wordperch.ui.screens.resources.admin_library_remove_note
import wordperch.ui.screens.resources.admin_library_sign_in_here
import wordperch.ui.screens.resources.admin_library_unavailable
import wordperch.ui.screens.resources.admin_library_unreachable
import wordperch.ui.screens.resources.admin_library_unreachable_credential
import wordperch.ui.screens.resources.admin_make_a_key
import wordperch.ui.screens.resources.admin_make_key
import wordperch.ui.screens.resources.admin_network_access
import wordperch.ui.screens.resources.admin_not_now
import wordperch.ui.screens.resources.admin_oidc_issuer_mismatch
import wordperch.ui.screens.resources.admin_oidc_managed_by_environment
import wordperch.ui.screens.resources.admin_oidc_misconfigured
import wordperch.ui.screens.resources.admin_oidc_pkce_unsupported
import wordperch.ui.screens.resources.admin_oidc_required
import wordperch.ui.screens.resources.admin_oidc_secret_unavailable
import wordperch.ui.screens.resources.admin_oidc_unavailable
import wordperch.ui.screens.resources.admin_opencode_fixed
import wordperch.ui.screens.resources.admin_opencode_fixed_model
import wordperch.ui.screens.resources.admin_opencode_invalid_model
import wordperch.ui.screens.resources.admin_opencode_note
import wordperch.ui.screens.resources.admin_opencode_readers
import wordperch.ui.screens.resources.admin_opencode_switch
import wordperch.ui.screens.resources.admin_password_also
import wordperch.ui.screens.resources.admin_password_forced
import wordperch.ui.screens.resources.admin_password_only
import wordperch.ui.screens.resources.admin_password_recovery
import wordperch.ui.screens.resources.admin_password_sign_in_required
import wordperch.ui.screens.resources.admin_permissions_by_group
import wordperch.ui.screens.resources.admin_permissions_by_group_note
import wordperch.ui.screens.resources.admin_place_api_keys
import wordperch.ui.screens.resources.admin_place_jobs
import wordperch.ui.screens.resources.admin_place_sign_in
import wordperch.ui.screens.resources.admin_provider_button_name
import wordperch.ui.screens.resources.admin_provider_button_placeholder
import wordperch.ui.screens.resources.admin_provider_from_environment
import wordperch.ui.screens.resources.admin_provider_linked
import wordperch.ui.screens.resources.admin_provider_only
import wordperch.ui.screens.resources.admin_provider_removed
import wordperch.ui.screens.resources.admin_provider_saved
import wordperch.ui.screens.resources.admin_proxy_failed
import wordperch.ui.screens.resources.admin_proxy_failed_reason
import wordperch.ui.screens.resources.admin_proxy_label
import wordperch.ui.screens.resources.admin_proxy_not_running
import wordperch.ui.screens.resources.admin_proxy_note
import wordperch.ui.screens.resources.admin_proxy_restarted
import wordperch.ui.screens.resources.admin_proxy_restarted_reason
import wordperch.ui.screens.resources.admin_proxy_restarting
import wordperch.ui.screens.resources.admin_proxy_running
import wordperch.ui.screens.resources.admin_proxy_stopped
import wordperch.ui.screens.resources.admin_reader_accounts
import wordperch.ui.screens.resources.admin_reader_accounts_off
import wordperch.ui.screens.resources.admin_reader_accounts_on
import wordperch.ui.screens.resources.admin_reader_groups
import wordperch.ui.screens.resources.admin_reader_groups_help
import wordperch.ui.screens.resources.admin_redirect_uri
import wordperch.ui.screens.resources.admin_refusal_dial
import wordperch.ui.screens.resources.admin_refusal_dns
import wordperch.ui.screens.resources.admin_refusal_not_a_name
import wordperch.ui.screens.resources.admin_refusal_not_allowed
import wordperch.ui.screens.resources.admin_refusal_not_connect
import wordperch.ui.screens.resources.admin_refusal_private
import wordperch.ui.screens.resources.admin_refused
import wordperch.ui.screens.resources.admin_refused_reason
import wordperch.ui.screens.resources.admin_register_at_provider
import wordperch.ui.screens.resources.admin_remove_library
import wordperch.ui.screens.resources.admin_revoke
import wordperch.ui.screens.resources.admin_roll_back
import wordperch.ui.screens.resources.admin_rolled_back_previous
import wordperch.ui.screens.resources.admin_rolled_back_recipe
import wordperch.ui.screens.resources.admin_rolled_back_version
import wordperch.ui.screens.resources.admin_run_credentials
import wordperch.ui.screens.resources.admin_run_discarded
import wordperch.ui.screens.resources.admin_run_explain
import wordperch.ui.screens.resources.admin_run_failed
import wordperch.ui.screens.resources.admin_run_failed_reason
import wordperch.ui.screens.resources.admin_run_finished
import wordperch.ui.screens.resources.admin_run_finished_in
import wordperch.ui.screens.resources.admin_run_running
import wordperch.ui.screens.resources.admin_run_saved
import wordperch.ui.screens.resources.admin_run_sign_in
import wordperch.ui.screens.resources.admin_run_sign_out
import wordperch.ui.screens.resources.admin_run_start
import wordperch.ui.screens.resources.admin_run_status
import wordperch.ui.screens.resources.admin_save_groups
import wordperch.ui.screens.resources.admin_saved
import wordperch.ui.screens.resources.admin_set_by_groups
import wordperch.ui.screens.resources.admin_set_by_groups_none
import wordperch.ui.screens.resources.admin_set_by_hand
import wordperch.ui.screens.resources.admin_sign_in_email
import wordperch.ui.screens.resources.admin_sign_in_email_note
import wordperch.ui.screens.resources.admin_sign_in_subtitle
import wordperch.ui.screens.resources.admin_sign_in_with_kavita
import wordperch.ui.screens.resources.admin_this_library
import wordperch.ui.screens.resources.admin_unknown_site
import wordperch.ui.screens.resources.admin_unlink
import wordperch.ui.screens.resources.admin_unlinked
import wordperch.ui.screens.resources.admin_use_groups
import wordperch.ui.screens.resources.admin_your_keys
import wordperch.ui.screens.resources.admin_your_provider
import wordperch.ui.screens.resources.admin_add_a_registry
import wordperch.ui.screens.resources.admin_add_date
import wordperch.ui.screens.resources.admin_adding
import wordperch.ui.screens.resources.admin_add_registry
import wordperch.ui.screens.resources.admin_address
import wordperch.ui.screens.resources.admin_agent_programs
import wordperch.ui.screens.resources.admin_ago_days
import wordperch.ui.screens.resources.admin_ago_hours
import wordperch.ui.screens.resources.admin_ago_minutes
import wordperch.ui.screens.resources.admin_ago_one_hour
import wordperch.ui.screens.resources.admin_ago_one_minute
import wordperch.ui.screens.resources.admin_ai_running
import wordperch.ui.screens.resources.admin_ai_subtitle
import wordperch.ui.screens.resources.admin_ai_waiting
import wordperch.ui.screens.resources.admin_allow_install
import wordperch.ui.screens.resources.admin_allow_turn_on
import wordperch.ui.screens.resources.admin_allow_update
import wordperch.ui.screens.resources.admin_attention_connect
import wordperch.ui.screens.resources.admin_attention_disk_detail
import wordperch.ui.screens.resources.admin_attention_disk_full
import wordperch.ui.screens.resources.admin_attention_invite
import wordperch.ui.screens.resources.admin_attention_no_library
import wordperch.ui.screens.resources.admin_attention_no_library_detail
import wordperch.ui.screens.resources.admin_attention_no_readers
import wordperch.ui.screens.resources.admin_attention_no_readers_detail
import wordperch.ui.screens.resources.admin_attention_plugins_detail
import wordperch.ui.screens.resources.admin_attention_plugins_waiting
import wordperch.ui.screens.resources.admin_attention_review
import wordperch.ui.screens.resources.admin_at_time
import wordperch.ui.screens.resources.admin_back_to_reading
import wordperch.ui.screens.resources.admin_brand
import wordperch.ui.screens.resources.admin_browse
import wordperch.ui.screens.resources.admin_cancelling
import wordperch.ui.screens.resources.admin_cant_reach_server
import wordperch.ui.screens.resources.admin_cant_reach_server_sentence
import wordperch.ui.screens.resources.admin_cant_reach_wordperch
import wordperch.ui.screens.resources.admin_checking
import wordperch.ui.screens.resources.admin_choose_books
import wordperch.ui.screens.resources.admin_clear
import wordperch.ui.screens.resources.admin_column_ai_30_days
import wordperch.ui.screens.resources.admin_column_books
import wordperch.ui.screens.resources.admin_column_device
import wordperch.ui.screens.resources.admin_column_for
import wordperch.ui.screens.resources.admin_column_job
import wordperch.ui.screens.resources.admin_column_kind
import wordperch.ui.screens.resources.admin_column_may_schedule
import wordperch.ui.screens.resources.admin_column_may_use_model
import wordperch.ui.screens.resources.admin_column_message
import wordperch.ui.screens.resources.admin_column_next_run
import wordperch.ui.screens.resources.admin_column_progress
import wordperch.ui.screens.resources.admin_column_reader
import wordperch.ui.screens.resources.admin_column_session_ends
import wordperch.ui.screens.resources.admin_column_shows
import wordperch.ui.screens.resources.admin_column_sign_in
import wordperch.ui.screens.resources.admin_column_started
import wordperch.ui.screens.resources.admin_column_status
import wordperch.ui.screens.resources.admin_column_theme
import wordperch.ui.screens.resources.admin_column_tvs
import wordperch.ui.screens.resources.admin_column_when
import wordperch.ui.screens.resources.admin_connected
import wordperch.ui.screens.resources.admin_connected_to_kavita
import wordperch.ui.screens.resources.admin_connect_kavita
import wordperch.ui.screens.resources.admin_containers
import wordperch.ui.screens.resources.admin_containers_need_engine
import wordperch.ui.screens.resources.admin_containers_need_engine_reason
import wordperch.ui.screens.resources.admin_containers_no_program
import wordperch.ui.screens.resources.admin_covers_note
import wordperch.ui.screens.resources.admin_covers_note_count
import wordperch.ui.screens.resources.admin_covers_toggle
import wordperch.ui.screens.resources.admin_create_another
import wordperch.ui.screens.resources.admin_create_invite
import wordperch.ui.screens.resources.admin_creating
import wordperch.ui.screens.resources.admin_date_from
import wordperch.ui.screens.resources.admin_date_name
import wordperch.ui.screens.resources.admin_date_to
import wordperch.ui.screens.resources.admin_date_words
import wordperch.ui.screens.resources.admin_delete
import wordperch.ui.screens.resources.admin_deny
import wordperch.ui.screens.resources.admin_deny_remove
import wordperch.ui.screens.resources.admin_edition_calendar
import wordperch.ui.screens.resources.admin_edition_empty
import wordperch.ui.screens.resources.admin_edition_frozen
import wordperch.ui.screens.resources.admin_edition_model
import wordperch.ui.screens.resources.admin_engine_none
import wordperch.ui.screens.resources.admin_engine_rootful
import wordperch.ui.screens.resources.admin_engine_rootless
import wordperch.ui.screens.resources.admin_engine_virtual_machine
import wordperch.ui.screens.resources.admin_entry_from
import wordperch.ui.screens.resources.admin_entry_from_signed
import wordperch.ui.screens.resources.admin_entry_update_from
import wordperch.ui.screens.resources.admin_entry_update_from_signed
import wordperch.ui.screens.resources.admin_every_night
import wordperch.ui.screens.resources.admin_every_week
import wordperch.ui.screens.resources.admin_feedback_book
import wordperch.ui.screens.resources.admin_feedback_done
import wordperch.ui.screens.resources.admin_feedback_empty
import wordperch.ui.screens.resources.admin_feedback_idea
import wordperch.ui.screens.resources.admin_feedback_mark_done
import wordperch.ui.screens.resources.admin_feedback_mark_read
import wordperch.ui.screens.resources.admin_feedback_new
import wordperch.ui.screens.resources.admin_feedback_problem
import wordperch.ui.screens.resources.admin_feedback_read
import wordperch.ui.screens.resources.admin_feedback_reopen
import wordperch.ui.screens.resources.admin_feedback_replied
import wordperch.ui.screens.resources.admin_feedback_replied_held
import wordperch.ui.screens.resources.admin_feedback_subtitle
import wordperch.ui.screens.resources.admin_find_book
import wordperch.ui.screens.resources.admin_grant_model_access
import wordperch.ui.screens.resources.admin_grant_scheduling
import wordperch.ui.screens.resources.admin_grants_empty
import wordperch.ui.screens.resources.admin_harness_check_failed
import wordperch.ui.screens.resources.admin_harness_check_failed_reason
import wordperch.ui.screens.resources.admin_harness_check_waiting
import wordperch.ui.screens.resources.admin_harness_needs_engine
import wordperch.ui.screens.resources.admin_harness_not_installed
import wordperch.ui.screens.resources.admin_harness_ready
import wordperch.ui.screens.resources.admin_harness_update_available
import wordperch.ui.screens.resources.admin_health_cpu
import wordperch.ui.screens.resources.admin_health_disk
import wordperch.ui.screens.resources.admin_health_memory
import wordperch.ui.screens.resources.admin_health_percent
import wordperch.ui.screens.resources.admin_health_title
import wordperch.ui.screens.resources.admin_home_ai
import wordperch.ui.screens.resources.admin_home_ai_detail
import wordperch.ui.screens.resources.admin_home_ai_needs_model
import wordperch.ui.screens.resources.admin_home_date_added
import wordperch.ui.screens.resources.admin_home_dates_empty
import wordperch.ui.screens.resources.admin_home_freeze
import wordperch.ui.screens.resources.admin_home_freeze_detail
import wordperch.ui.screens.resources.admin_home_frozen
import wordperch.ui.screens.resources.admin_home_holidays
import wordperch.ui.screens.resources.admin_home_preview
import wordperch.ui.screens.resources.admin_home_subtitle
import wordperch.ui.screens.resources.admin_home_today
import wordperch.ui.screens.resources.admin_home_tomorrow
import wordperch.ui.screens.resources.admin_home_your_dates
import wordperch.ui.screens.resources.admin_installed
import wordperch.ui.screens.resources.admin_installing
import wordperch.ui.screens.resources.admin_install_plugin
import wordperch.ui.screens.resources.admin_invitation_for
import wordperch.ui.screens.resources.admin_invite_failed
import wordperch.ui.screens.resources.admin_invite_intro
import wordperch.ui.screens.resources.admin_invite_owner_again
import wordperch.ui.screens.resources.admin_invite_reader
import wordperch.ui.screens.resources.admin_invite_share
import wordperch.ui.screens.resources.admin_invite_too_many
import wordperch.ui.screens.resources.admin_invite_username
import wordperch.ui.screens.resources.admin_invite_username_help
import wordperch.ui.screens.resources.admin_invite_username_placeholder
import wordperch.ui.screens.resources.admin_job_all_readers
import wordperch.ui.screens.resources.admin_job_cancelled
import wordperch.ui.screens.resources.admin_job_done
import wordperch.ui.screens.resources.admin_job_download_denied
import wordperch.ui.screens.resources.admin_job_empty_edition
import wordperch.ui.screens.resources.admin_job_grant_required
import wordperch.ui.screens.resources.admin_job_kavita_unreachable
import wordperch.ui.screens.resources.admin_job_model_unavailable
import wordperch.ui.screens.resources.admin_job_partial
import wordperch.ui.screens.resources.admin_job_prepare_for
import wordperch.ui.screens.resources.admin_job_queued
import wordperch.ui.screens.resources.admin_job_recaps_for
import wordperch.ui.screens.resources.admin_jobs
import wordperch.ui.screens.resources.admin_jobs_empty
import wordperch.ui.screens.resources.admin_job_source_changed
import wordperch.ui.screens.resources.admin_job_starting
import wordperch.ui.screens.resources.admin_job_stopped
import wordperch.ui.screens.resources.admin_job_stopped_reason
import wordperch.ui.screens.resources.admin_job_waiting
import wordperch.ui.screens.resources.admin_kavita_at
import wordperch.ui.screens.resources.admin_kavita_connected_books
import wordperch.ui.screens.resources.admin_keep_it
import wordperch.ui.screens.resources.admin_lending
import wordperch.ui.screens.resources.admin_lending_note
import wordperch.ui.screens.resources.admin_lending_toggle
import wordperch.ui.screens.resources.admin_libraries_subtitle
import wordperch.ui.screens.resources.admin_limit_invalid
import wordperch.ui.screens.resources.admin_local_model_access
import wordperch.ui.screens.resources.admin_local_model_missing
import wordperch.ui.screens.resources.admin_local_not_ready
import wordperch.ui.screens.resources.admin_local_not_ready_reason
import wordperch.ui.screens.resources.admin_local_unreachable
import wordperch.ui.screens.resources.admin_model_offline
import wordperch.ui.screens.resources.admin_month_apr
import wordperch.ui.screens.resources.admin_month_aug
import wordperch.ui.screens.resources.admin_month_dec
import wordperch.ui.screens.resources.admin_month_feb
import wordperch.ui.screens.resources.admin_month_jan
import wordperch.ui.screens.resources.admin_month_jul
import wordperch.ui.screens.resources.admin_month_jun
import wordperch.ui.screens.resources.admin_month_mar
import wordperch.ui.screens.resources.admin_month_may
import wordperch.ui.screens.resources.admin_month_nov
import wordperch.ui.screens.resources.admin_month_oct
import wordperch.ui.screens.resources.admin_month_sep
import wordperch.ui.screens.resources.admin_name
import wordperch.ui.screens.resources.admin_name_help
import wordperch.ui.screens.resources.admin_name_invalid
import wordperch.ui.screens.resources.admin_name_placeholder
import wordperch.ui.screens.resources.admin_needs_a_look
import wordperch.ui.screens.resources.admin_needs_model_access
import wordperch.ui.screens.resources.admin_no_limit
import wordperch.ui.screens.resources.admin_no_readers
import wordperch.ui.screens.resources.admin_not_connected
import wordperch.ui.screens.resources.admin_nothing_needs_attention
import wordperch.ui.screens.resources.admin_no_tvs
import wordperch.ui.screens.resources.admin_offline_copies
import wordperch.ui.screens.resources.admin_offline_limit
import wordperch.ui.screens.resources.admin_offline_note
import wordperch.ui.screens.resources.admin_overview_running
import wordperch.ui.screens.resources.admin_overview_running_looks
import wordperch.ui.screens.resources.admin_owner_access
import wordperch.ui.screens.resources.admin_owner_name
import wordperch.ui.screens.resources.admin_owner_session_ended
import wordperch.ui.screens.resources.admin_paired_tvs
import wordperch.ui.screens.resources.admin_pause
import wordperch.ui.screens.resources.admin_paused
import wordperch.ui.screens.resources.admin_permission_new
import wordperch.ui.screens.resources.admin_permissions
import wordperch.ui.screens.resources.admin_permissions_all_libraries
import wordperch.ui.screens.resources.admin_permissions_all_libraries_detail
import wordperch.ui.screens.resources.admin_permissions_allowed
import wordperch.ui.screens.resources.admin_permissions_download
import wordperch.ui.screens.resources.admin_permissions_download_detail
import wordperch.ui.screens.resources.admin_permissions_each_day
import wordperch.ui.screens.resources.admin_permissions_each_month
import wordperch.ui.screens.resources.admin_permissions_intelligence
import wordperch.ui.screens.resources.admin_permissions_intelligence_detail
import wordperch.ui.screens.resources.admin_permissions_libraries
import wordperch.ui.screens.resources.admin_permissions_libraries_unlisted
import wordperch.ui.screens.resources.admin_permissions_limits
import wordperch.ui.screens.resources.admin_permissions_limits_note
import wordperch.ui.screens.resources.admin_permissions_metadata
import wordperch.ui.screens.resources.admin_permissions_metadata_detail
import wordperch.ui.screens.resources.admin_permissions_note
import wordperch.ui.screens.resources.admin_permissions_owner_again
import wordperch.ui.screens.resources.admin_permissions_upload
import wordperch.ui.screens.resources.admin_permissions_upload_detail
import wordperch.ui.screens.resources.admin_pin
import wordperch.ui.screens.resources.admin_pin_named
import wordperch.ui.screens.resources.admin_place_ai
import wordperch.ui.screens.resources.admin_place_feedback
import wordperch.ui.screens.resources.admin_place_home
import wordperch.ui.screens.resources.admin_place_libraries
import wordperch.ui.screens.resources.admin_place_overview
import wordperch.ui.screens.resources.admin_place_plugins
import wordperch.ui.screens.resources.admin_place_readers
import wordperch.ui.screens.resources.admin_place_settings
import wordperch.ui.screens.resources.admin_plugin_allowed
import wordperch.ui.screens.resources.admin_plugin_asks_to
import wordperch.ui.screens.resources.admin_plugin_awaiting_approval
import wordperch.ui.screens.resources.admin_plugin_deny_confirm
import wordperch.ui.screens.resources.admin_plugin_details
import wordperch.ui.screens.resources.admin_plugin_disabled
import wordperch.ui.screens.resources.admin_plugin_failed
import wordperch.ui.screens.resources.admin_plugin_installed_review
import wordperch.ui.screens.resources.admin_plugin_invalid
import wordperch.ui.screens.resources.admin_plugin_may
import wordperch.ui.screens.resources.admin_plugin_may_library_read
import wordperch.ui.screens.resources.admin_plugin_may_network
import wordperch.ui.screens.resources.admin_plugin_may_storage
import wordperch.ui.screens.resources.admin_plugin_may_text_read
import wordperch.ui.screens.resources.admin_plugin_needs_settings
import wordperch.ui.screens.resources.admin_plugin_no_access
import wordperch.ui.screens.resources.admin_plugin_remove_confirm
import wordperch.ui.screens.resources.admin_plugin_removed
import wordperch.ui.screens.resources.admin_plugin_removed_with_data
import wordperch.ui.screens.resources.admin_plugin_running
import wordperch.ui.screens.resources.admin_plugins_empty
import wordperch.ui.screens.resources.admin_plugin_settings
import wordperch.ui.screens.resources.admin_plugins_note
import wordperch.ui.screens.resources.admin_plugins_subtitle
import wordperch.ui.screens.resources.admin_plugin_status
import wordperch.ui.screens.resources.admin_plugin_status_problem
import wordperch.ui.screens.resources.admin_prepare_books
import wordperch.ui.screens.resources.admin_prepare_count
import wordperch.ui.screens.resources.admin_prepare_privacy
import wordperch.ui.screens.resources.admin_prepare_scheduled
import wordperch.ui.screens.resources.admin_prepare_sign_in
import wordperch.ui.screens.resources.admin_prepare_started
import wordperch.ui.screens.resources.admin_reader_removed
import wordperch.ui.screens.resources.admin_readers
import wordperch.ui.screens.resources.admin_readers_count
import wordperch.ui.screens.resources.admin_reader_signed_in
import wordperch.ui.screens.resources.admin_reader_signed_out
import wordperch.ui.screens.resources.admin_readers_subtitle
import wordperch.ui.screens.resources.admin_recover_note
import wordperch.ui.screens.resources.admin_refresh
import wordperch.ui.screens.resources.admin_registries
import wordperch.ui.screens.resources.admin_registries_intro
import wordperch.ui.screens.resources.admin_registry_added
import wordperch.ui.screens.resources.admin_registry_empty
import wordperch.ui.screens.resources.admin_registry_installed
import wordperch.ui.screens.resources.admin_registry_key
import wordperch.ui.screens.resources.admin_registry_name
import wordperch.ui.screens.resources.admin_registry_removed
import wordperch.ui.screens.resources.admin_registry_url
import wordperch.ui.screens.resources.admin_remove_delete_data
import wordperch.ui.screens.resources.admin_remove_named
import wordperch.ui.screens.resources.admin_rename
import wordperch.ui.screens.resources.admin_replace_activate
import wordperch.ui.screens.resources.admin_replace_address
import wordperch.ui.screens.resources.admin_replace_archives
import wordperch.ui.screens.resources.admin_replace_changed
import wordperch.ui.screens.resources.admin_replace_done
import wordperch.ui.screens.resources.admin_replace_generation
import wordperch.ui.screens.resources.admin_replace_intro
import wordperch.ui.screens.resources.admin_replace_kavita
import wordperch.ui.screens.resources.admin_replace_key
import wordperch.ui.screens.resources.admin_replace_key_placeholder
import wordperch.ui.screens.resources.admin_replace_needs_admin_key
import wordperch.ui.screens.resources.admin_replace_new_installation
import wordperch.ui.screens.resources.admin_replace_review
import wordperch.ui.screens.resources.admin_replace_review_new
import wordperch.ui.screens.resources.admin_replace_same_installation
import wordperch.ui.screens.resources.admin_replace_summary
import wordperch.ui.screens.resources.admin_replace_unverified
import wordperch.ui.screens.resources.admin_reply
import wordperch.ui.screens.resources.admin_reply_again
import wordperch.ui.screens.resources.admin_reply_chapter
import wordperch.ui.screens.resources.admin_reply_chapter_note
import wordperch.ui.screens.resources.admin_reply_placeholder
import wordperch.ui.screens.resources.admin_resume
import wordperch.ui.screens.resources.admin_retry
import wordperch.ui.screens.resources.admin_retrying
import wordperch.ui.screens.resources.admin_row_leads
import wordperch.ui.screens.resources.admin_row_pinned
import wordperch.ui.screens.resources.admin_row_sample_more
import wordperch.ui.screens.resources.admin_run_now
import wordperch.ui.screens.resources.admin_save_settings
import wordperch.ui.screens.resources.admin_schedule_count
import wordperch.ui.screens.resources.admin_scheduled_note
import wordperch.ui.screens.resources.admin_schedule_hint
import wordperch.ui.screens.resources.admin_schedule_nightly
import wordperch.ui.screens.resources.admin_schedule_weekly
import wordperch.ui.screens.resources.admin_search
import wordperch.ui.screens.resources.admin_secret_saved
import wordperch.ui.screens.resources.admin_send_reply
import wordperch.ui.screens.resources.admin_server
import wordperch.ui.screens.resources.admin_server_admin
import wordperch.ui.screens.resources.admin_server_running
import wordperch.ui.screens.resources.admin_server_settings
import wordperch.ui.screens.resources.admin_setting_required
import wordperch.ui.screens.resources.admin_settings_saved
import wordperch.ui.screens.resources.admin_showing
import wordperch.ui.screens.resources.admin_show_more
import wordperch.ui.screens.resources.admin_show_named
import wordperch.ui.screens.resources.admin_signing_in
import wordperch.ui.screens.resources.admin_sign_in_kavita_or_id
import wordperch.ui.screens.resources.admin_size_b
import wordperch.ui.screens.resources.admin_size_gb
import wordperch.ui.screens.resources.admin_size_kb
import wordperch.ui.screens.resources.admin_size_mb
import wordperch.ui.screens.resources.admin_size_tb
import wordperch.ui.screens.resources.admin_starting
import wordperch.ui.screens.resources.admin_stat_books
import wordperch.ui.screens.resources.admin_stat_books_uncounted
import wordperch.ui.screens.resources.admin_stat_disk
import wordperch.ui.screens.resources.admin_stat_plugins
import wordperch.ui.screens.resources.admin_stat_readers
import wordperch.ui.screens.resources.admin_stat_tvs
import wordperch.ui.screens.resources.admin_trusted_keys
import wordperch.ui.screens.resources.admin_turn_off
import wordperch.ui.screens.resources.admin_turn_on
import wordperch.ui.screens.resources.admin_tv_expires
import wordperch.ui.screens.resources.admin_tvs_count
import wordperch.ui.screens.resources.admin_unpair_note
import wordperch.ui.screens.resources.admin_unpin
import wordperch.ui.screens.resources.admin_unpin_named
import wordperch.ui.screens.resources.admin_update
import wordperch.ui.screens.resources.admin_updates
import wordperch.ui.screens.resources.admin_updates_daily
import wordperch.ui.screens.resources.admin_updates_manual
import wordperch.ui.screens.resources.admin_uptime
import wordperch.ui.screens.resources.admin_uptime_days
import wordperch.ui.screens.resources.admin_uptime_hours
import wordperch.ui.screens.resources.admin_uptime_minutes
import wordperch.ui.screens.resources.admin_usage
import wordperch.ui.screens.resources.admin_usage_ai
import wordperch.ui.screens.resources.admin_usage_cost
import wordperch.ui.screens.resources.admin_usage_cost_unknown
import wordperch.ui.screens.resources.admin_usage_last_day
import wordperch.ui.screens.resources.admin_usage_last_month
import wordperch.ui.screens.resources.admin_usage_private
import wordperch.ui.screens.resources.admin_usage_requests
import wordperch.ui.screens.resources.admin_usage_unconfirmed
import wordperch.ui.screens.resources.admin_usage_unconfirmed_label
import wordperch.ui.screens.resources.admin_version
import wordperch.ui.screens.resources.admin_waiting_for_approval
import wordperch.ui.screens.resources.admin_while_kavita_down
import wordperch.ui.screens.resources.admin_your_schedules
import wordperch.ui.screens.resources.ago_now
import wordperch.ui.screens.resources.ago_yesterday
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_close
import wordperch.ui.screens.resources.common_discard_changes
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.common_keep_editing
import wordperch.ui.screens.resources.common_loading
import wordperch.ui.screens.resources.common_off
import wordperch.ui.screens.resources.common_on
import wordperch.ui.screens.resources.admin_codex_voice_needs_plan
import wordperch.ui.screens.resources.admin_codex_voice_off
import wordperch.ui.screens.resources.admin_codex_voice_on
import wordperch.ui.screens.resources.admin_codex_voice_on_you
import wordperch.ui.screens.resources.common_remove
import wordperch.ui.screens.resources.common_save
import wordperch.ui.screens.resources.common_saving
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.date_day_month
import wordperch.ui.screens.resources.date_day_month_year
import wordperch.ui.screens.resources.weekdays_short
import wordperch.ui.screens.resources.admin_codex_voice_needs_operator
import wordperch.ui.screens.resources.admin_codex_voice_switch
import wordperch.ui.screens.resources.admin_codex_voice_term_allowance
import wordperch.ui.screens.resources.admin_codex_voice_term_microphone
import wordperch.ui.screens.resources.admin_codex_voice_term_no_audio
import wordperch.ui.screens.resources.admin_codex_voice_term_personal

/*
 * The server's own pages, for its owner, as the prototype's admin boards lay them out: a side bar of
 * places beside one page at a time. Only what the server really does is shown: its overview and
 * health, the Kavita connection, readers and their TVs with invitations, who may use the local AI
 * model, plugins, what readers sent, and the server's settings. A browser feature: phones, tablets
 * and TVs read; they don't administer.
 */

/** One of the side bar's places: [id] is its address, which stays the same in every language. */
private class AdminPlace(val id: String, val label: StringResource, val icon: WpIcon)

private val places = listOf(
    AdminPlace("", Res.string.admin_place_overview, WpIcons.layoutGrid),
    AdminPlace("libraries", Res.string.admin_place_libraries, WpIcons.libraryBig),
    AdminPlace("readers", Res.string.admin_place_readers, WpIcons.users),
    AdminPlace("sign-in", Res.string.admin_place_sign_in, WpIcons.shieldCheck),
    AdminPlace("home", Res.string.admin_place_home, WpIcons.house),
    AdminPlace("ai", Res.string.admin_place_ai, WpIcons.sparkles),
    AdminPlace("plugins", Res.string.admin_place_plugins, WpIcons.puzzle),
    AdminPlace("jobs", Res.string.admin_place_jobs, WpIcons.history),
    AdminPlace("keys", Res.string.admin_place_api_keys, WpIcons.lock),
    AdminPlace("feedback", Res.string.admin_place_feedback, WpIcons.messageCircle),
    AdminPlace("settings", Res.string.admin_place_settings, WpIcons.settings),
)

private fun placeLabel(page: String): StringResource = places.firstOrNull { it.id == page }?.label ?: Res.string.admin_place_overview

/** The admin page's name, for the browser's title. */
fun adminPageTitle(page: String): String = tr(placeLabel(page))

/** The admin pages' addresses, for the browser's address bar. */
val adminPages: List<String> = places.map { it.id }

/** A value from the server that keeps showing while it reloads. */
private class Live<T>(val value: T?, val problem: String?, val reload: () -> Unit)

@Composable
private fun <T> rememberLive(vararg keys: Any?, block: suspend () -> T): Live<T> {
    var round by remember(*keys) { mutableIntStateOf(0) }
    var value by remember(*keys) { mutableStateOf<T?>(null) }
    var problem by remember(*keys) { mutableStateOf<String?>(null) }
    LaunchedEffect(*keys, round) {
        try {
            value = block()
            problem = null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            problem = adminProblem(e)
        }
    }
    return Live(value, problem) { round++ }
}

private fun adminProblem(e: Throwable): String = when {
    e is PluginRefused -> e.detail
    e is AgentRollbackRefused -> e.detail?.let { it.trimEnd('.') + "." } ?: tr(Res.string.admin_rollback_nothing)
    e is ApiException && (e.status == 401 || e.status == 403) -> tr(Res.string.admin_owner_session_ended)
    e is ApiException && e.code == "codex_operator_reader_required" -> tr(Res.string.admin_codex_needs_reader)
    e is ApiException && e.code == "codex_voice_operator_required" -> tr(Res.string.admin_codex_voice_needs_operator)
    else -> failure(e).message
}

/**
 * The admin at [route]'s page. A browser without the owner's session gets the owner sign-in (or,
 * on an unclaimed server, setup) in its place, and the admin once that succeeds.
 */
@Composable
fun AdminScreen(model: AppModel, route: Route.Admin) {
    val client = model.client ?: return
    var round by remember { mutableIntStateOf(0) }
    val gate = rememberLive(client, round) { loadServerState(client) }
    val state = gate.value
    if (state != null && state.claimed && state.owner) {
        AdminShell(model, route.page.takeIf { it in adminPages } ?: "", state)
        return
    }
    // On a phone this route is inset only at the top, for the owner's sheets (AdminShell); the rest stays clear here.
    val safe = if (wp.isPhone) Modifier.windowInsetsPadding(
        (LocalSafeInsets.current ?: WindowInsets.safeDrawing).only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)) else Modifier
    Box(Modifier.fillMaxSize().then(safe)) {
        when {
            state == null && gate.problem != null -> Problem(WpIcons.serverOff, stringResource(Res.string.admin_cant_reach_server), gate.problem,
                primary = StateAction(stringResource(Res.string.common_try_again), gate.reload))
            state == null -> Unit
            else -> SetupScreen(model) { round++ }
        }
    }
}

/** What the open page shares with the side bar: the overview and the invite panel. */
private class AdminUi {
    var inviting by mutableStateOf(false)
    /** The reader whose permissions are open in the side panel. */
    var permissionsFor by mutableStateOf<AdminReader?>(null)
}

@Composable
private fun AdminShell(model: AppModel, page: String, state: ServerState) {
    val c = wp.colors
    val client = model.client ?: return
    val overview = rememberLive(client) { client.adminOverview() }
    val ui = remember { AdminUi() }
    val narrow = wp.isPhone
    val name = state.ownerName ?: (model.session as? Session.Reader)?.profile?.name ?: stringResource(Res.string.admin_owner_name)
    val go: (String) -> Unit = { model.reset(Route.Admin(it)) }
    Box(Modifier.fillMaxSize()) {
        // The prototype's warm light at the top left, behind the side bar.
        Box(Modifier.size(1100.dp).offset((-380).dp, (-520).dp).background(Brush.radialGradient(listOf(Color(0x405F4939), Color.Transparent))))
        if (narrow) {
            // The page keeps clear of the home indicator and cutouts; its sheets, outside it, reach the edges.
            Column(Modifier.fillMaxSize().windowInsetsPadding(
                (LocalSafeInsets.current ?: WindowInsets.safeDrawing).only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))) {
                PhonePlaces(page, overview.value, model.serverName, go) { leaveSetup(model) }
                Box(Modifier.weight(1f)) { PageBody(model, page, overview, ui, phone = true) }
            }
        } else {
            Row(Modifier.fillMaxSize()) {
                SideBar(page, overview.value, name, model.serverName, go) { leaveSetup(model) }
                Box(Modifier.weight(1f).fillMaxHeight()) { PageBody(model, page, overview, ui, phone = false) }
            }
        }
        if (ui.inviting) InvitePanel(model, ui) { ui.inviting = false }
        ui.permissionsFor?.let { reader -> key(reader.id) { PermissionsPanel(model, reader) { ui.permissionsFor = null } } }
    }
}

@Composable
private fun PageBody(model: AppModel, page: String, overview: Live<AdminOverview>, ui: AdminUi, phone: Boolean) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState())
            .padding(start = if (phone) 20.dp else 44.dp, end = if (phone) 20.dp else 48.dp, top = if (phone) 12.dp else 38.dp, bottom = 64.dp),
    ) {
        Column(Modifier.widthIn(max = 1100.dp).fillMaxWidth()) {
            when (page) {
                "libraries" -> LibrariesPage(model, overview)
                "readers" -> ReadersPage(model, ui)
                "sign-in" -> SignInPage(model)
                "ai" -> AiPage(model)
                "home" -> HomePage(model)
                "plugins" -> PluginsPage(model, overview)
                "feedback" -> FeedbackPage(model)
                "jobs" -> JobsPage(model)
                "keys" -> ApiKeysPage(model)
                "settings" -> SettingsPage(model, overview)
                else -> OverviewPage(model, overview, ui)
            }
        }
    }
}

/* The side bar. */

@Composable
private fun SideBar(page: String, overview: AdminOverview?, name: String, serverName: String, go: (String) -> Unit, back: () -> Unit) {
    val c = wp.colors
    val rule = c.hairline
    Column(
        Modifier.width(if (wp.device == wordperch.ui.tokens.Device.TABLET) 232.dp else 260.dp).fillMaxHeight()
            .background(Color.White.copy(alpha = 0.03f))
            .drawBehind { drawLine(rule, Offset(size.width - 0.5f, 0f), Offset(size.width - 0.5f, size.height), 1f) }
            .padding(start = 16.dp, end = 16.dp, top = 28.dp, bottom = 22.dp),
    ) {
        Column(Modifier.padding(start = 12.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText(stringResource(Res.string.admin_brand), 15f, c.text1, weight = FontWeight.SemiBold)
            WpText(overview?.let { stringResource(Res.string.admin_server_running, serverName, uptime(it.uptimeSeconds)) } ?: serverName, 12f, c.text3, maxLines = 1)
        }
        places.forEach { place ->
            val waiting = if (place.id == "plugins") overview?.pluginsWaiting ?: 0 else 0
            PlaceRow(stringResource(place.label), place.icon, place.id == page, waiting.takeIf { it > 0 }) { go(place.id) }
        }
        Spacer(Modifier.weight(1f))
        PlaceRow(stringResource(Res.string.admin_back_to_reading), WpIcons.bookOpen, false, null, back)
        Row(Modifier.padding(start = 12.dp, top = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            Initials(name)
            Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                WpText(name, 14f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(stringResource(Res.string.admin_server_admin), 12f, c.text3)
            }
        }
    }
}

@Composable
private fun PlaceRow(label: String, icon: WpIcon, on: Boolean, count: Int?, open: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(
        Modifier.fillMaxWidth().height(40.dp).clip(RoundedCornerShape(10.dp)).semantics { selected = on }
            .wpTap(i, open).background(if (on) Color.White.copy(alpha = 0.12f) else if (i.focused) Color.White.copy(alpha = 0.06f) else Color.Transparent)
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        WpIconView(icon, 18f, if (on) c.text1 else c.text2)
        WpText(label, 15f, if (on) c.text1 else c.text2, Modifier.weight(1f), weight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
        count?.let {
            val waiting = pluralStringResource(Res.plurals.admin_waiting_for_approval, it, it)
            Box(Modifier.heightIn(min = 20.dp).clip(CircleShape).background(c.control).padding(horizontal = 7.dp, vertical = 2.dp)
                .semantics { contentDescription = waiting }, contentAlignment = Alignment.Center) {
                WpText(number(it), 12f, c.text1, weight = FontWeight.SemiBold)
            }
        }
    }
}

@Composable
private fun Initials(name: String) {
    val initials = name.split(' ', '-', '.').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    Box(Modifier.size(30.dp).clip(CircleShape).background(wp.colors.avatar), contentAlignment = Alignment.Center) {
        WpText(initials, 12f, wp.colors.text1, weight = FontWeight.SemiBold)
    }
}

/** A narrow window: the places as a row of chips under the server's name. */
@Composable
private fun PhonePlaces(page: String, overview: AdminOverview?, serverName: String, go: (String) -> Unit, back: () -> Unit) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(stringResource(Res.string.admin_brand), 15f, c.text1, weight = FontWeight.SemiBold)
                WpText(overview?.let { stringResource(Res.string.admin_server_running, serverName, uptime(it.uptimeSeconds)) } ?: serverName, 12f, c.text3, maxLines = 1)
            }
            WpButton(stringResource(Res.string.admin_back_to_reading), back, kind = ButtonKind.SECONDARY, compact = true)
        }
        var expanded by remember(page) { mutableStateOf(false) }
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp)) {
            WpButton(stringResource(placeLabel(page)), { expanded = !expanded }, Modifier.fillMaxWidth(),
                icon = if (expanded) WpIcons.x else WpIcons.chevronDown, compact = true, kind = ButtonKind.SECONDARY)
            if (expanded) Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) {
                places.filter { it.id != page }.forEach { place ->
                    PlaceRow(stringResource(place.label), place.icon, false, null) { expanded = false; go(place.id) }
                }
            }
        }
    }
}

/* Pieces every page uses. */

@Composable
private fun PageHeader(title: String, subtitle: String?, action: (@Composable () -> Unit)? = null) {
    val c = wp.colors
    val words: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            WpText(title, if (wp.isPhone) 28f else 32f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold, letterSpacing = -0.5f)
            subtitle?.let { WpText(it, 16f, c.text3, lineHeight = 23f / 16f) }
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        // A phone held upright has no room beside the title, so the page's action sits under it. Turned
        // sideways it has the width but little height, so the action goes beside the title as on a tablet.
        if (wp.isPhone && maxWidth < 600.dp) {
            Column(Modifier.fillMaxWidth().padding(bottom = 28.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                words(Modifier.fillMaxWidth())
                action?.invoke()
            }
            return@BoxWithConstraints
        }
        Row(Modifier.fillMaxWidth().padding(bottom = if (wp.isPhone) 20.dp else 36.dp), horizontalArrangement = Arrangement.spacedBy(24.dp),
            verticalAlignment = Alignment.Top) {
            words(Modifier.weight(1f))
            action?.let { Box(Modifier.padding(top = if (wp.isPhone) 4.dp else 18.dp)) { it() } }
        }
    }
}

@Composable
private fun SectionLabel(text: String, modifier: Modifier = Modifier) =
    WpText(text, 14f, wp.colors.text2, modifier.padding(bottom = 10.dp).semantics { heading() }, weight = FontWeight.SemiBold)

/** A small round mark beside a status. */
@Composable
private fun Dot(tone: Color) = Box(Modifier.size(7.dp).clip(CircleShape).background(tone))

/** A card the admin uses for one thing that stands alone, such as the Kavita connection. */
@Composable
private fun Panel(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(wp.colors.fill2).padding(horizontal = 20.dp, vertical = 18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp), content = content)
}

@Composable
private fun Note(text: String?) {
    text ?: return
    WpText(text, 14f, wp.colors.text2, Modifier.padding(top = 10.dp).semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 20f / 14f)
}

/** A loading or failed page's stand-in. */
@Composable
private fun Pending(problem: String?, retry: () -> Unit) {
    if (problem == null) {
        WpText(stringResource(Res.string.common_loading), 15f, wp.colors.text3)
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(problem, 15f, wp.colors.text2, Modifier.weight(1f, fill = false))
        WpButton(stringResource(Res.string.common_try_again), retry, kind = ButtonKind.SECONDARY, compact = true)
    }
}

/** A table's column heads; [columns] pairs each name with its share of the width. */
@Composable
private fun TableHead(vararg columns: Pair<String, Float>) {
    val c = wp.colors
    val rule = c.hairline
    Row(Modifier.fillMaxWidth().height(36.dp).drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        columns.forEach { (name, share) -> WpText(name, 13f, c.text3, Modifier.weight(share), weight = FontWeight.Medium, maxLines = 1) }
    }
}

@Composable
private fun TableRow(content: @Composable RowScope.() -> Unit) {
    val rule = wp.colors.hairline
    Row(Modifier.fillMaxWidth().heightIn(min = 54.dp).drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 12.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically, content = content)
}

/** A switch that is its own control, for a table's cell. */
@Composable
private fun Toggle(on: Boolean, label: String, enabled: Boolean = true, set: (Boolean) -> Unit) {
    val i = rememberInteraction()
    val state = stringResource(if (on) Res.string.common_on else Res.string.common_off)
    Box(Modifier.semantics { contentDescription = label; stateDescription = state }
        .wpTap(i, { set(!on) }, role = Role.Switch, enabled = enabled)) { WpSwitch(on) }
}

/** Runs one change at a time and reports how it went. */
private class Actions(private val scope: kotlinx.coroutines.CoroutineScope) {
    var busy by mutableStateOf<String?>(null)
    var message by mutableStateOf<String?>(null)
    fun run(key: String, done: String? = null, block: suspend () -> Unit) {
        if (busy != null) return
        busy = key
        message = null
        scope.launch {
            try {
                block()
                message = done
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                message = adminProblem(e)
            }
            busy = null
        }
    }
}

@Composable
private fun rememberActions(): Actions {
    val scope = rememberCoroutineScope()
    return remember { Actions(scope) }
}

/* Overview. */

private class Attention(val title: String, val detail: String, val urgent: Boolean, val action: String?, val place: String?)

@Composable
private fun OverviewPage(model: AppModel, overview: Live<AdminOverview>, ui: AdminUi) {
    val c = wp.colors
    val value = overview.value
    val looks = value?.let { v ->
        buildList {
            if (v.kavitaOrigin == null) add(Attention(stringResource(Res.string.admin_attention_no_library),
                stringResource(Res.string.admin_attention_no_library_detail), true, stringResource(Res.string.admin_attention_connect), "libraries"))
            if (v.pluginsWaiting > 0) add(Attention(pluralStringResource(Res.plurals.admin_attention_plugins_waiting, v.pluginsWaiting, number(v.pluginsWaiting)),
                stringResource(Res.string.admin_attention_plugins_detail), false, stringResource(Res.string.admin_attention_review), "plugins"))
            if ((v.health.diskPercent ?: 0) >= 90) add(Attention(stringResource(Res.string.admin_attention_disk_full),
                stringResource(Res.string.admin_attention_disk_detail, bytes(v.health.diskUsedBytes), bytes(v.health.diskTotalBytes)), true, null, null))
            if (v.readers == 0 && v.kavitaOrigin != null) add(Attention(stringResource(Res.string.admin_attention_no_readers),
                stringResource(Res.string.admin_attention_no_readers_detail), false, stringResource(Res.string.admin_attention_invite), "invite"))
        }
    }
    PageHeader(stringResource(Res.string.admin_place_overview), when {
        looks == null -> null
        looks.isEmpty() -> stringResource(Res.string.admin_overview_running)
        else -> pluralStringResource(Res.plurals.admin_overview_running_looks, looks.size, number(looks.size))
    }) { WpButton(stringResource(Res.string.admin_refresh), overview.reload, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw) }
    if (value == null) { Pending(overview.problem, overview.reload); return }
    FinishSetupCard(model)
    Stats(listOf(
        (value.books?.let { number(it) } ?: "—") to
            stringResource(if (value.books == null) Res.string.admin_stat_books_uncounted else Res.string.admin_stat_books),
        number(value.readers) to pluralStringResource(Res.plurals.admin_stat_readers, value.readers),
        number(value.devices) to pluralStringResource(Res.plurals.admin_stat_tvs, value.devices),
        number(value.plugins) to pluralStringResource(Res.plurals.admin_stat_plugins, value.plugins),
        bytes(value.health.diskUsedBytes) to stringResource(Res.string.admin_stat_disk, bytes(value.health.diskTotalBytes)),
    ))
    val wide = !wp.isPhone && wp.device != wordperch.ui.tokens.Device.TABLET
    val needs: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
            SectionLabel(stringResource(Res.string.admin_needs_a_look), Modifier.padding(top = 4.dp))
            if (looks.isNullOrEmpty()) {
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.fill2).padding(horizontal = 18.dp, vertical = 20.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    WpIconView(WpIcons.circleCheck, 18f, c.text2)
                    WpText(stringResource(Res.string.admin_nothing_needs_attention), 16f, c.text1, weight = FontWeight.Medium)
                }
            } else looks.forEach { look ->
                Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).clip(RoundedCornerShape(14.dp)).background(c.fill2).padding(start = 18.dp, end = 16.dp, top = 12.dp, bottom = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Dot(if (look.urgent) c.error else c.text2)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        WpText(look.title, 16f, c.text1, weight = FontWeight.SemiBold)
                        WpText(look.detail, 14f, c.text3)
                    }
                    if (look.action != null && look.place != null) WpButton(look.action, {
                        if (look.place == "invite") { model.reset(Route.Admin("readers")); ui.inviting = true } else model.reset(Route.Admin(look.place))
                    }, kind = ButtonKind.SECONDARY, compact = true)
                }
            }
        }
    }
    if (wide) {
        Row(Modifier.fillMaxWidth().padding(top = 40.dp), horizontalArrangement = Arrangement.spacedBy(40.dp), verticalAlignment = Alignment.Top) {
            needs(Modifier.weight(1f))
            Health(value, model, Modifier.width(368.dp))
        }
    } else {
        Column(Modifier.padding(top = 32.dp), verticalArrangement = Arrangement.spacedBy(28.dp)) {
            needs(Modifier.fillMaxWidth())
            Health(value, model, Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun Stats(stats: List<Pair<String, String>>) {
    val c = wp.colors
    val rule = c.hairline
    if (wp.isPhone) {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            stats.chunked(2).forEach { pair ->
                Row(Modifier.fillMaxWidth()) {
                    pair.forEach { (value, label) ->
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText(value, 28f, c.text1, weight = FontWeight.SemiBold)
                            WpText(label, 13f, c.text3, maxLines = 2)
                        }
                    }
                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
        return
    }
    Row(Modifier.fillMaxWidth().height(96.dp)) {
        stats.forEachIndexed { n, (value, label) ->
            Column(
                Modifier.weight(1f).fillMaxHeight()
                    .drawBehind { if (n > 0) drawLine(rule, Offset(0f, 0f), Offset(0f, size.height), 1f) }
                    .padding(start = if (n > 0) 24.dp else 0.dp, top = 18.dp, end = 12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                WpText(value, 34f, c.text1, weight = FontWeight.SemiBold, letterSpacing = -0.5f, maxLines = 1)
                WpText(label, 14f, c.text3, maxLines = 2)
            }
        }
    }
}

@Composable
private fun Health(value: AdminOverview, model: AppModel, modifier: Modifier) {
    val c = wp.colors
    val rule = c.hairline
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    Column(modifier.clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(20.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        WpText(stringResource(Res.string.admin_health_title), 14f, c.text2, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        Meter(stringResource(Res.string.admin_health_cpu), value.health.cpuPercent)
        Meter(stringResource(Res.string.admin_health_memory), value.health.memoryPercent)
        Meter(stringResource(Res.string.admin_health_disk), value.health.diskPercent)
        Column(Modifier.fillMaxWidth().drawBehind { drawLine(rule, Offset(0f, 0f), Offset(size.width, 0f), 1f) }.padding(top = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)) {
            listOf(
                stringResource(Res.string.admin_version) to "WordPerch ${value.version}",
                "Kavita" to stringResource(if (value.kavitaOrigin != null) Res.string.admin_connected else Res.string.admin_not_connected),
                stringResource(Res.string.admin_uptime) to uptime(value.uptimeSeconds),
                stringResource(Res.string.admin_address) to host,
            ).forEach { (label, text) ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText(label, 14f, c.text3, Modifier.weight(1f))
                    WpText(text, 14f, c.text1, maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun Meter(label: String, percent: Int?) {
    percent ?: return
    val c = wp.colors
    val spoken = stringResource(Res.string.admin_health_percent, label, percent)
    Column(Modifier.fillMaxWidth().semantics { contentDescription = spoken }, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth()) {
            WpText(label, 14f, c.text1, Modifier.weight(1f))
            WpText("$percent%", 14f, c.text2)
        }
        Box(Modifier.fillMaxWidth().height(4.dp).clip(CircleShape).background(c.control)) {
            Box(Modifier.fillMaxWidth(percent.coerceIn(0, 100) / 100f).height(4.dp).clip(CircleShape).background(c.text1))
        }
    }
}

/* Libraries. */

@Composable
private fun LibrariesPage(model: AppModel, overview: Live<AdminOverview>) {
    val c = wp.colors
    var connected by remember { mutableStateOf<String?>(null) }
    val value = overview.value
    if (value == null) {
        PageHeader(stringResource(Res.string.admin_place_libraries), null)
        Pending(overview.problem, overview.reload)
        return
    }
    if (value.kavitaOrigin == null) {
        PageHeader(stringResource(Res.string.admin_place_libraries), stringResource(Res.string.admin_libraries_subtitle))
        Panel {
            WpText(stringResource(Res.string.admin_connect_kavita), 18f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            ConnectKavitaForm(model, { version -> connected = version; overview.reload() })
        }
        Note(connected?.let { stringResource(Res.string.admin_connected_to_kavita, it) })
        return
    }
    LibraryList(model)
    SectionLabel(stringResource(Res.string.admin_replace_kavita), Modifier.padding(top = 40.dp))
    ReplaceLibrary(model) { overview.reload() }
}

/*
 * The owner's libraries (#186). Kavita, the library readers sign in to, stays first; the others follow in the owner's
 * order, which readers see too. Drag a library by its handle, or use Move up and Move down; on TV only those two move
 * it, and nothing else changes there. Removing a library keeps what readers made with its books.
 */
@Composable
private fun LibraryList(model: AppModel) {
    val client = model.client ?: return
    val tv = wp.isTv
    val live = rememberLive(client) { client.adminLibraries() }
    var shown by remember { mutableStateOf<AdminLibraries?>(null) }
    LaunchedEffect(live.value) { live.value?.let { shown = it } }
    var adding by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    PageHeader(stringResource(Res.string.admin_place_libraries), stringResource(Res.string.admin_libraries_order_subtitle)) {
        if (!tv) WpButton(stringResource(Res.string.admin_add_library), { adding = true; problem = null }, icon = WpIcons.plus)
    }
    val all = shown
    if (all == null) { Pending(live.problem, live.reload); return }
    val first = all.libraries.filter { it.first }
    var others by remember { mutableStateOf(emptyList<AdminLibrary>()) }
    LaunchedEffect(all) { others = all.libraries.filterNot { it.first } }
    /** Sends a change; the list the server answers with is the one shown. */
    fun change(block: suspend () -> AdminLibraries) {
        if (busy) return
        busy = true
        problem = null
        scope.launch {
            try { shown = block() } catch (e: CancellationException) { throw e } catch (e: Throwable) {
                problem = tr(Res.string.admin_libraries_change_failed, adminProblem(e))
                others = all.libraries.filterNot { it.first }
                live.reload()
            }
            busy = false
        }
    }
    fun save(order: List<AdminLibrary>) {
        if (busy || order.map { it.id } == all.libraries.filterNot { it.first }.map { it.id }) return
        others = order
        change { client.orderLibraries(order.map { it.id }) }
    }
    if (adding) AddLibrary(model, all.kinds, { adding = false }) { shown = it; adding = false }
    // Dragging: the row held, and how far it has moved since it last changed places.
    var held by remember { mutableStateOf<String?>(null) }
    var moved by remember { mutableFloatStateOf(0f) }
    val heights = remember { mutableStateMapOf<String, Int>() }
    Column(Modifier.fillMaxWidth().padding(top = if (adding) 24.dp else 0.dp)) {
        first.forEach { library -> key(library.id) { LibraryRow(library, null, removing = false) } }
        others.forEachIndexed { i, library ->
            key(library.id) {
                val moves = LibraryMoves(
                    up = if (i > 0) { { save(others.toMutableList().apply { add(i - 1, removeAt(i)) }) } } else null,
                    down = if (i < others.lastIndex) { { save(others.toMutableList().apply { add(i + 1, removeAt(i)) }) } } else null,
                    toggle = { change { client.enableLibrary(library.id, library.state == "disabled") } },
                    remove = { removing = library.id },
                    accounts = if (library.accounts && !tv) { { change { client.setReaderAccounts(library.id, !library.readerAccounts) } } } else null,
                    drag = if (tv) null else Modifier.pointerInput(library.id) {
                        detectDragGestures(
                            onDragStart = { held = library.id; moved = 0f },
                            onDragEnd = { held = null; moved = 0f; save(others) },
                            onDragCancel = { held = null; moved = 0f; others = all.libraries.filterNot { it.first } },
                        ) { change, drag ->
                            change.consume()
                            moved += drag.y
                            val list = others
                            val at = list.indexOfFirst { it.id == library.id }
                            val next = list.getOrNull(at + 1)
                            val previous = list.getOrNull(at - 1)
                            if (next != null && moved > (heights[next.id] ?: 0) / 2f) {
                                moved -= heights[next.id] ?: 0
                                others = list.toMutableList().apply { add(at + 1, removeAt(at)) }
                            } else if (previous != null && moved < -(heights[previous.id] ?: 0) / 2f) {
                                moved += heights[previous.id] ?: 0
                                others = list.toMutableList().apply { add(at - 1, removeAt(at)) }
                            }
                        }
                    },
                )
                Box(Modifier.onSizeChanged { heights[library.id] = it.height }.zIndex(if (held == library.id) 1f else 0f)
                    .graphicsLayer { translationY = if (held == library.id) moved else 0f }) {
                    LibraryRow(library, moves, removing = removing == library.id, lifted = held == library.id,
                        confirm = { removing = null; change { client.removeLibrary(library.id) } }, cancel = { removing = null })
                }
            }
        }
    }
    if (others.isEmpty() && !tv) Note(stringResource(Res.string.admin_libraries_empty))
    ProblemLine(problem)
}

/** What a library beside the first can do. Null [up] or [down]: it can't move that way. Null [drag]: no handle. */
private class LibraryMoves(
    val up: (() -> Unit)?, val down: (() -> Unit)?, val toggle: () -> Unit, val remove: () -> Unit, val drag: Modifier?,
    /** Turns readers' own accounts on or off, for a library whose kind has them. */
    val accounts: (() -> Unit)? = null,
)

@Composable
private fun LibraryRow(
    library: AdminLibrary, moves: LibraryMoves?, removing: Boolean, lifted: Boolean = false,
    confirm: () -> Unit = {}, cancel: () -> Unit = {},
) {
    val c = wp.colors
    val tv = wp.isTv
    val phone = wp.isPhone
    val status = when (library.state) {
        "disabled" -> stringResource(Res.string.admin_library_disabled)
        "unavailable" -> stringResource(Res.string.admin_library_unavailable)
        else -> listOfNotNull(stringResource(Res.string.admin_library_connected),
            library.books?.let { pluralStringResource(Res.plurals.admin_library_books, it, number(it)) },
            if (library.readerAccounts) pluralStringResource(Res.plurals.admin_library_linked_readers, library.linkedReaders, number(library.linkedReaders))
            else null).joinToString(" · ")
    }
    val rule = c.hairline
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (lifted) c.fill2 else Color.Transparent)
        .drawBehind { if (!lifted) drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 8.dp, vertical = 14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            // The first library has no handle; the others keep their place in line with it.
            val drag = moves?.drag
            val dragLabel = stringResource(Res.string.admin_library_drag, library.name)
            if (!tv) Box(Modifier.size(24.dp, 40.dp).then(drag ?: Modifier).then(if (drag != null) Modifier.semantics {
                contentDescription = dragLabel
            } else Modifier), contentAlignment = Alignment.Center) {
                if (drag != null) WpIconView(WpIcons.gripVertical, 18f, c.text3)
            }
            Box(Modifier.size(40.dp).clip(RoundedCornerShape(10.dp)).background(c.fill2), contentAlignment = Alignment.Center) {
                WpIconView(WpIcons.libraryBig, 20f, c.text2)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    WpText(library.name, 16f, c.text1, Modifier.weight(1f, fill = false), weight = FontWeight.SemiBold, maxLines = 1)
                    if (library.first) WpText(stringResource(Res.string.admin_library_sign_in_here), 12f, c.text2,
                        Modifier.clip(RoundedCornerShape(6.dp)).background(c.control).padding(horizontal = 8.dp, vertical = 3.dp), maxLines = 1)
                }
                WpText("${library.kind} · ${library.location}", 14f, c.text3, maxLines = 1)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Dot(when (library.state) { "disabled" -> c.text3; "unavailable" -> c.error; else -> c.text1 })
                    WpText(status, 14f, c.text2, maxLines = 2)
                }
            }
            if (moves != null && !phone) LibraryActions(library, moves)
        }
        if (moves != null && phone) Row(Modifier.fillMaxWidth().padding(start = 38.dp)) { LibraryActions(library, moves) }
        moves?.accounts?.let { flip ->
            ReaderAccountsSwitch(library.name, library.readerAccounts, flip, Modifier.padding(start = if (phone) 38.dp else 92.dp))
        }
        if (removing) Panel(Modifier.padding(start = if (phone) 0.dp else 38.dp)) {
            WpText(stringResource(Res.string.admin_library_remove_confirm, library.name), 16f, c.text1, Modifier.semantics { heading() },
                weight = FontWeight.SemiBold)
            WpText(stringResource(Res.string.admin_library_remove_note), 15f, c.text2, lineHeight = 21f / 15f)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                WpButton(stringResource(Res.string.common_cancel), cancel, kind = ButtonKind.SECONDARY)
                WpButton(stringResource(Res.string.admin_remove_library), confirm, icon = WpIcons.trash2)
            }
        }
    }
}

@Composable
private fun LibraryActions(library: AdminLibrary, moves: LibraryMoves) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        MoveButton(WpIcons.arrowUp, stringResource(Res.string.admin_library_move_up, library.name), moves.up)
        MoveButton(WpIcons.arrowDown, stringResource(Res.string.admin_library_move_down, library.name), moves.down)
        if (!wp.isTv) {
            WpButton(stringResource(if (library.state == "disabled") Res.string.admin_enable else Res.string.admin_disable), moves.toggle,
                kind = ButtonKind.SECONDARY, compact = true)
            WpButton(stringResource(Res.string.common_remove), moves.remove, kind = ButtonKind.SECONDARY, compact = true)
        }
    }
}

/** Whether readers link their own accounts on a library that has them, or read it through the owner's. */
@Composable
private fun ReaderAccountsSwitch(name: String, on: Boolean, flip: () -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(modifier.fillMaxWidth().wpTap(i, flip, role = Role.Switch).padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(stringResource(Res.string.admin_reader_accounts), 15f, c.text1, weight = FontWeight.Medium)
            WpText(stringResource(if (on) Res.string.admin_reader_accounts_on else Res.string.admin_reader_accounts_off, name), 14f, c.text3,
                lineHeight = 19f / 14f)
        }
        WpSwitch(on)
    }
}

/** Move up or down, or an empty space where the library can't move further, so the buttons beside it stay put. */
@Composable
private fun MoveButton(icon: WpIcon, label: String, onClick: (() -> Unit)?) {
    if (onClick == null) Box(Modifier.size(wp.sizes.controlHeight.dp)) else WpIconButton(icon, label, onClick)
}

/** Adds a library of a kind this server has installed. Kavita isn't one: readers reach it through their own accounts. */
@Composable
private fun AddLibrary(model: AppModel, kinds: List<LibraryKind>, cancel: () -> Unit, added: (AdminLibraries) -> Unit) {
    val c = wp.colors
    var kind by remember { mutableStateOf(kinds.firstOrNull()) }
    // A library with accounts of its own lets each reader link theirs, unless the owner chooses to share their own.
    var ownAccounts by remember(kind) { mutableStateOf(kind?.accounts == true) }
    val name = rememberTextFieldState()
    val location = rememberTextFieldState()
    val credential = rememberTextFieldState()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    Panel {
        WpText(stringResource(Res.string.admin_add_a_library), 18f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        val chosen = kind
        if (chosen == null) {
            WpText(stringResource(Res.string.admin_add_library_none), 15f, c.text2, lineHeight = 21f / 15f)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                WpButton(stringResource(Res.string.common_close), cancel, kind = ButtonKind.SECONDARY)
            }
            return@Panel
        }
        if (kinds.size > 1) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            kinds.forEach { k -> WpChip(k.name, k.id == chosen.id, { kind = k; problem = null }) }
        }
        LabelledField(stringResource(Res.string.admin_name), name, stringResource(Res.string.admin_library_name_placeholder),
            help = stringResource(Res.string.admin_library_name_help))
        LabelledField(chosen.location, location, chosen.example)
        chosen.credential?.let { LabelledField(it, credential, it, secret = true) }
        val thisLibrary = stringResource(Res.string.admin_this_library)
        if (chosen.accounts) ReaderAccountsSwitch(name.text.toString().trim().ifEmpty { thisLibrary }, ownAccounts, { ownAccounts = !ownAccounts })
        ProblemLine(problem)
        val ready = name.text.isNotBlank() && location.text.isNotBlank() && (chosen.credential == null || credential.text.isNotBlank())
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
            WpButton(stringResource(Res.string.common_cancel), cancel, kind = ButtonKind.SECONDARY, enabled = !busy)
            WpButton(stringResource(if (busy) Res.string.admin_checking else Res.string.admin_add_library), {
                val client = model.client
                if (client != null && ready && !busy) scope.launch {
                    busy = true
                    problem = null
                    try {
                        added(client.addLibrary(NewLibrary(chosen.id, name.text.toString().trim(), location.text.toString().trim(),
                            credential.text.toString().takeIf { chosen.credential != null }, readerAccounts = chosen.accounts && ownAccounts)))
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Throwable) {
                        problem = when ((e as? ApiException)?.code) {
                            "library_unreachable" -> chosen.credential?.let { tr(Res.string.admin_library_unreachable_credential, it.lowercase()) }
                                ?: tr(Res.string.admin_library_unreachable)
                            "library_already_added" -> tr(Res.string.admin_library_already_added)
                            "invalid_library" -> tr(Res.string.admin_library_invalid)
                            else -> adminProblem(e)
                        }
                    }
                    busy = false
                }
            }, enabled = ready && !busy)
        }
    }
}

/** Moves WordPerch to a different Kavita: a review first, which leaves the current library active, then the switch. */
@Composable
private fun ReplaceLibrary(model: AppModel, replaced: () -> Unit) {
    val c = wp.colors
    var open by remember { mutableStateOf(false) }
    val origin = rememberTextFieldState()
    val key = rememberTextFieldState()
    var review by remember { mutableStateOf<SourceReplacementPreview?>(null) }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    var done by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    fun reset() {
        open = false; review = null; problem = null
        key.edit { replace(0, length, "") }
    }
    if (!open) {
        Panel {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                WpText(stringResource(Res.string.admin_replace_intro), 16f, c.text2, lineHeight = 1.4f)
                WpButton(stringResource(Res.string.admin_replace_review_new), { open = true; done = null }, kind = ButtonKind.SECONDARY)
            }
        }
        Note(done)
        return
    }
    Panel {
        val pending = review
        if (pending == null) {
            LabelledField(stringResource(Res.string.admin_replace_address), origin, "https://kavita.example.com")
            LabelledField(stringResource(Res.string.admin_replace_key), key, stringResource(Res.string.admin_replace_key_placeholder), secret = true)
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText(pluralStringResource(Res.plurals.admin_replace_summary, pending.availableLibraries, pending.origin, pending.version,
                    number(pending.availableLibraries)), 16f, c.text1, weight = FontWeight.SemiBold)
                WpText(stringResource(if (pending.matchesCurrentInstallation) Res.string.admin_replace_same_installation
                    else Res.string.admin_replace_new_installation), 15f, c.text2)
                WpText(stringResource(Res.string.admin_replace_generation, pending.currentGeneration, pending.nextGeneration), 15f, c.text2)
                WpText(stringResource(Res.string.admin_replace_archives, pending.archived.readers, pending.archived.titles, pending.archived.checkpoints),
                    15f, c.text2, lineHeight = 21f / 15f)
            }
        }
        ProblemLine(problem)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
            WpButton(stringResource(Res.string.common_cancel), { reset() }, kind = ButtonKind.SECONDARY, enabled = !busy)
            WpButton(stringResource(if (busy) Res.string.admin_checking else if (pending != null) Res.string.admin_replace_activate
                else Res.string.admin_replace_review), {
                val client = model.client
                if (client != null && !busy) scope.launch {
                    busy = true
                    problem = null
                    try {
                        if (pending == null) review = client.previewReplacement(origin.text.toString(), key.text.toString())
                        else {
                            val result = client.activateReplacement(pending.reviewId, key.text.toString())
                            origin.edit { replace(0, length, "") }
                            reset()
                            done = tr(Res.string.admin_replace_done, result.generation)
                            replaced()
                        }
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Throwable) {
                        problem = when {
                            e is ApiException && e.status == 409 -> { review = null; tr(Res.string.admin_replace_changed) }
                            e is ApiException && (e.status == 401 || e.code == "kavita_admin_required") -> tr(Res.string.admin_replace_needs_admin_key)
                            e is ApiException -> tr(Res.string.admin_replace_unverified)
                            else -> tr(Res.string.admin_cant_reach_wordperch)
                        }
                    }
                    busy = false
                }
            }, enabled = !busy && origin.text.isNotBlank() && key.text.isNotBlank())
        }
    }
}

/* Readers and devices. */

@Composable
private fun ReadersPage(model: AppModel, ui: AdminUi) {
    val c = wp.colors
    val client = model.client ?: return
    val readers = rememberLive(client, ui.inviting) { client.adminReaders() }
    // Totals only: counts and reported costs. What each reader asked about stays theirs.
    val totals = rememberLive(client, ui.permissionsFor) { client.readerUsage() }.value?.associateBy { it.reader }.orEmpty()
    val list = readers.value?.readers
    val devices = list.orEmpty().flatMap { r -> r.devices.map { it to r.name } }
    PageHeader(stringResource(Res.string.admin_place_readers), list?.let {
        stringResource(Res.string.admin_readers_subtitle, pluralStringResource(Res.plurals.admin_readers_count, it.size, number(it.size)),
            pluralStringResource(Res.plurals.admin_tvs_count, devices.size, number(devices.size)))
    }) {
        WpButton(stringResource(Res.string.admin_invite_reader), { ui.inviting = true }, icon = WpIcons.plus)
    }
    if (list == null) { Pending(readers.problem, readers.reload); return }
    SectionLabel(stringResource(Res.string.admin_readers))
    if (!wp.isPhone && list.isNotEmpty()) TableHead(stringResource(Res.string.admin_column_reader) to 2f, stringResource(Res.string.admin_column_status) to 1.4f,
        stringResource(Res.string.admin_column_sign_in) to 1.2f, stringResource(Res.string.admin_column_tvs) to .6f,
        stringResource(Res.string.admin_column_ai_30_days) to 1.2f, "" to 1.1f)
    if (list.isEmpty()) TableRow { WpText(stringResource(Res.string.admin_no_readers), 15f, c.text3) }
    list.forEach { reader ->
        val status = stringResource(if (!reader.active) Res.string.admin_reader_removed else if (reader.signedIn) Res.string.admin_reader_signed_in
            else Res.string.admin_reader_signed_out)
        if (wp.isPhone) TableRow {
            BoxWithConstraints(Modifier.fillMaxWidth()) {
                val details: @Composable (Modifier) -> Unit = { modifier ->
                    Column(modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        WpText(reader.name, 17f, c.text1, weight = FontWeight.SemiBold)
                        WpText("$status  ·  ${signInWith(reader)}  ·  ${pluralStringResource(Res.plurals.admin_tvs_count, reader.devices.size,
                            number(reader.devices.size))}", 14f, c.text2)
                        totals[reader.id]?.usage?.let { WpText(usageLine(it), 14f, c.text2) }
                    }
                }
                val permissions: @Composable (Modifier) -> Unit = { modifier ->
                    WpButton(stringResource(Res.string.admin_permissions), { ui.permissionsFor = reader }, modifier, kind = ButtonKind.SECONDARY, compact = true)
                }
                // Sideways, Permissions sits beside the reader so it stays on the short screen.
                if (maxWidth >= 600.dp) Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(16.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    details(Modifier.weight(1f))
                    permissions(Modifier)
                } else Column(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    details(Modifier.fillMaxWidth())
                    permissions(Modifier)
                }
            }
        } else TableRow {
            WpText(reader.name, 15f, c.text1, Modifier.weight(2f), weight = FontWeight.SemiBold, maxLines = 1)
            Row(Modifier.weight(1.4f), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Dot(if (!reader.active) c.text4 else if (reader.signedIn) c.text1 else c.text4)
                WpText(status, 15f, c.text2)
            }
            WpText(signInWith(reader), 15f, c.text2, Modifier.weight(1.2f), maxLines = 1)
            WpText(number(reader.devices.size), 15f, c.text2, Modifier.weight(.6f))
            WpText(totals[reader.id]?.usage?.let { shortUsage(it) } ?: "–", 15f, c.text2, Modifier.weight(1.2f), maxLines = 1)
            Box(Modifier.weight(1.1f), contentAlignment = Alignment.CenterEnd) {
                WpButton(stringResource(Res.string.admin_permissions), { ui.permissionsFor = reader }, kind = ButtonKind.SECONDARY, compact = true)
            }
        }
    }
    SectionLabel(stringResource(Res.string.admin_paired_tvs), Modifier.padding(top = 44.dp))
    if (!wp.isPhone && devices.isNotEmpty()) TableHead(stringResource(Res.string.admin_column_device) to 2f,
        stringResource(Res.string.admin_column_reader) to 1.4f, stringResource(Res.string.admin_column_session_ends) to 1f)
    if (devices.isEmpty()) TableRow { WpText(stringResource(Res.string.admin_no_tvs), 15f, c.text3) }
    devices.forEach { (device, reader) ->
        if (wp.isPhone) TableRow {
            Column(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(device.name, 17f, c.text1, weight = FontWeight.SemiBold)
                WpText(stringResource(Res.string.admin_tv_expires, reader, dateOf(device.expiresAt)), 14f, c.text2)
            }
        } else TableRow {
            Row(Modifier.weight(2f), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpIconView(WpIcons.tv, 16f, c.text2)
                WpText(device.name, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
            }
            WpText(reader, 15f, c.text2, Modifier.weight(1.4f), maxLines = 1)
            WpText(dateOf(device.expiresAt), 15f, c.text2, Modifier.weight(1f))
        }
    }
    WpText(stringResource(Res.string.admin_unpair_note), 13f, c.text3, Modifier.padding(top = 14.dp))
}

private fun signInWith(reader: AdminReader) = if (reader.oidcLinked) tr(Res.string.admin_sign_in_kavita_or_id) else "Kavita"

/** "37 requests" or "37 of 300", the owner's view of one reader's last 30 days. */
@Composable
private fun shortUsage(u: UsageSummary): String = used(u.month, u.limits.monthly).let { shown ->
    if (u.limits.monthly == null) pluralStringResource(Res.plurals.admin_usage_requests, u.month, shown) else shown
}

/** One reader's totals for the owner, in a sentence. */
@Composable
private fun usageLine(u: UsageSummary): String = listOfNotNull(
    stringResource(Res.string.admin_usage_ai, shortUsage(u)),
    u.costs.takeIf { it.isNotEmpty() }?.joinToString(", ") { it.label() },
    if (u.uncertain > 0) pluralStringResource(Res.plurals.admin_usage_unconfirmed, u.uncertain, u.uncertain) else null,
).joinToString("  ·  ")

private val dailyChoices = listOf(null, 10, 25, 50, 100)
private val monthlyChoices = listOf(null, 100, 300, 600, 1000)

/**
 * One reader's permissions, in the side panel: which of their Kavita libraries they see and what they may do.
 * Everything starts allowed; these only narrow what the Kavita account already allows. The server applies a
 * change from the reader's next request, on every device and paired TV.
 */
@Composable
private fun PermissionsPanel(model: AppModel, reader: AdminReader, close: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    val phone = wp.isPhone
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    val page = rememberLive(client) { client.readerPermissions(reader.id) }
    var draft by remember { mutableStateOf<ReaderPermissions?>(null) }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val loaded = page.value
    LaunchedEffect(loaded) { if (loaded != null && draft == null) draft = loaded.permissions }
    // One standard sheet (#74): scrim, one-step Back and Escape, safe area, focus kept inside on TV.
    WpModal(close, hold = busy) {
        val draftGuard = rememberDraftGuard(!busy && loaded != null && draft != null && draft != loaded.permissions)
        Column(
            Modifier.align(if (phone) Alignment.BottomCenter else Alignment.CenterEnd).then(if (phone) Modifier.fillMaxWidth().fillMaxHeight(.9f) else Modifier.width(512.dp).fillMaxHeight())
                .padding(if (phone) 0.dp else 16.dp).pullToDismiss(if (phone) LocalSheetDismiss.current else null)
                .clip(if (phone) RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp) else RoundedCornerShape(24.dp)).background(c.raised)
                .then(if (phone) Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)) else Modifier).padding(28.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    WpText(stringResource(Res.string.admin_permissions), 22f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                    WpText(reader.name, 15f, c.text2, maxLines = 1)
                }
                val i = rememberInteraction()
                val closeLabel = stringResource(Res.string.common_close)
                Box(Modifier.size(32.dp).clip(CircleShape).semantics { contentDescription = closeLabel }.wpTap(i, close).background(c.control),
                    contentAlignment = Alignment.Center) { WpIconView(WpIcons.x, 16f, c.text1) }
            }
            val current = draft
            if (loaded == null || current == null) {
                Pending(page.problem, page.reload)
                return@Column
            }
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                SectionLabel(stringResource(Res.string.admin_permissions_libraries))
                PermissionRow(stringResource(Res.string.admin_permissions_all_libraries), stringResource(Res.string.admin_permissions_all_libraries_detail),
                    current.libraries == null) { all ->
                    draft = current.copy(libraries = if (all) null else loaded.libraries.map { it.id })
                }
                val chosen = current.libraries
                if (chosen != null) loaded.libraries.forEach { library ->
                    PermissionRow(library.name, null, library.id in chosen) { on ->
                        draft = current.copy(libraries = if (on) chosen + library.id else chosen - library.id)
                    }
                }
                if (!loaded.librariesAvailable) WpText(stringResource(Res.string.admin_permissions_libraries_unlisted, reader.name),
                    13f, c.text3, Modifier.padding(top = 4.dp), lineHeight = 18f / 13f)
                SectionLabel(stringResource(Res.string.admin_permissions_allowed), Modifier.padding(top = 22.dp))
                PermissionRow(stringResource(Res.string.admin_permissions_download), stringResource(Res.string.admin_permissions_download_detail),
                    current.download) { draft = current.copy(download = it) }
                PermissionRow(stringResource(Res.string.admin_permissions_upload), stringResource(Res.string.admin_permissions_upload_detail),
                    current.upload) { draft = current.copy(upload = it) }
                PermissionRow(stringResource(Res.string.admin_permissions_metadata), stringResource(Res.string.admin_permissions_metadata_detail),
                    current.metadata) { draft = current.copy(metadata = it) }
                PermissionRow(stringResource(Res.string.admin_permissions_intelligence), stringResource(Res.string.admin_permissions_intelligence_detail),
                    current.intelligence) { draft = current.copy(intelligence = it) }
                if (current.intelligence) {
                    SectionLabel(stringResource(Res.string.admin_permissions_limits), Modifier.padding(top = 22.dp))
                    LimitChoice(stringResource(Res.string.admin_permissions_each_day), dailyChoices, current.dailyRequests) { draft = current.copy(dailyRequests = it) }
                    LimitChoice(stringResource(Res.string.admin_permissions_each_month), monthlyChoices, current.monthlyRequests) { draft = current.copy(monthlyRequests = it) }
                    WpText(stringResource(Res.string.admin_permissions_limits_note, reader.name),
                        13f, c.text3, Modifier.padding(top = 4.dp), lineHeight = 18f / 13f)
                    loaded.usage?.let { u ->
                        SectionLabel(stringResource(Res.string.admin_usage), Modifier.padding(top = 22.dp))
                        UsageFact(stringResource(Res.string.admin_usage_last_day), used(u.day, u.limits.daily))
                        UsageFact(stringResource(Res.string.admin_usage_last_month), used(u.month, u.limits.monthly))
                        if (u.costs.isNotEmpty()) UsageFact(stringResource(Res.string.admin_usage_cost), u.costs.joinToString(", ") { it.label() })
                        if (u.unpriced > 0) UsageFact(stringResource(Res.string.admin_usage_cost_unknown), number(u.unpriced))
                        if (u.uncertain > 0) UsageFact(stringResource(Res.string.admin_usage_unconfirmed_label), number(u.uncertain))
                        WpText(stringResource(Res.string.admin_usage_private, reader.name),
                            13f, c.text3, Modifier.padding(top = 4.dp), lineHeight = 18f / 13f)
                    }
                }
                WpText(stringResource(Res.string.admin_permissions_note, reader.name),
                    13f, c.text3, Modifier.padding(top = 14.dp), lineHeight = 18f / 13f)
                ReaderSignInSection(model, reader, loaded, page.reload) { fresh -> draft = fresh.permissions }
            }
            DraftPrompt(draftGuard, stringResource(Res.string.common_discard_changes), stringResource(Res.string.common_keep_editing), close)
            ProblemLine(problem ?: if (limitsValid(current)) null else stringResource(Res.string.admin_limit_invalid))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                WpButton(stringResource(Res.string.common_cancel), close, kind = ButtonKind.SECONDARY)
                WpButton(stringResource(if (busy) Res.string.common_saving else Res.string.common_save), {
                    if (!busy) scope.launch {
                        busy = true
                        problem = try {
                            client.changeReaderPermissions(reader.id, current)
                            close()
                            null
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: Throwable) {
                            if (e is ApiException && e.status == 403) tr(Res.string.admin_permissions_owner_again) else failure(e).message
                        }
                        busy = false
                    }
                }, enabled = !busy && current != loaded.permissions && limitsValid(current))
            }
        }
    }
}

/**
 * How a reader signs in with the owner's provider (#138): the email the owner expects, whether an account is linked,
 * and whether the provider's groups or the owner set their permissions.
 */
@Composable
private fun ReaderSignInSection(model: AppModel, reader: AdminReader, page: ReaderPermissionsPage, reload: () -> Unit,
                                changed: (ReaderPermissionsPage) -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    val actions = rememberActions()
    val email = remember(page.signInEmail) { TextFieldState(page.signInEmail.orEmpty()) }
    SectionLabel(stringResource(Res.string.admin_place_sign_in), Modifier.padding(top = 22.dp))
    when (page.setBy) {
        "groups" -> WpText(if (page.groups.isEmpty()) stringResource(Res.string.admin_set_by_groups_none, reader.name)
            else stringResource(Res.string.admin_set_by_groups, reader.name, page.groups.joinToString(", ")),
            13f, c.text3, Modifier.padding(horizontal = 4.dp), lineHeight = 18f / 13f)
        "owner" -> if (page.oidcLinked) Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically) {
            WpText(stringResource(Res.string.admin_set_by_hand), 13f, c.text3, Modifier.weight(1f), lineHeight = 18f / 13f)
            WpButton(stringResource(Res.string.admin_use_groups), { actions.run("groups") { changed(client.useGroupPermissions(reader.id)); reload() } },
                kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
        }
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(stringResource(Res.string.admin_sign_in_email), 16f, c.text1, weight = FontWeight.Medium)
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            val save = {
                actions.run("email", tr(Res.string.admin_saved)) {
                    changed(client.readerSignInEmail(reader.id, email.text.toString().trim().ifEmpty { null }))
                    reload()
                }
            }
            WpField(email, "name@example.com", Modifier.weight(1f), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Email, onDone = { save() })
            WpButton(stringResource(Res.string.common_save), { save() }, kind = ButtonKind.SECONDARY, compact = true,
                enabled = actions.busy == null && email.text.toString().trim() != page.signInEmail.orEmpty())
        }
        WpText(stringResource(Res.string.admin_sign_in_email_note, reader.name),
            13f, c.text3, lineHeight = 18f / 13f)
    }
    if (page.oidcLinked) Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically) {
        WpText(stringResource(Res.string.admin_provider_linked), 15f, c.text2, Modifier.weight(1f))
        WpButton(stringResource(Res.string.admin_unlink), { actions.run("unlink", tr(Res.string.admin_unlinked)) { changed(client.unlinkReaderOidc(reader.id)); reload() } },
            kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
    }
    actions.message?.let { WpText(it, 13f, c.text2, Modifier.padding(horizontal = 4.dp).semantics { liveRegion = LiveRegionMode.Polite }) }
}

/* Sign-in (#138). */

/** What a sign-in setup refusal means, for the owner. */
private fun signInSetupProblem(e: Throwable): String = when ((e as? ApiException)?.code) {
    "oidc_unavailable" -> tr(Res.string.admin_oidc_unavailable)
    "oidc_issuer_mismatch" -> tr(Res.string.admin_oidc_issuer_mismatch)
    "oidc_pkce_unsupported" -> tr(Res.string.admin_oidc_pkce_unsupported)
    "oidc_misconfigured" -> tr(Res.string.admin_oidc_misconfigured)
    "oidc_secret_unavailable" -> tr(Res.string.admin_oidc_secret_unavailable)
    "oidc_managed_by_environment" -> tr(Res.string.admin_oidc_managed_by_environment)
    "oidc_required" -> tr(Res.string.admin_oidc_required)
    "password_sign_in_required" -> tr(Res.string.admin_password_sign_in_required)
    "email_in_use" -> tr(Res.string.admin_email_in_use)
    "invalid_email" -> tr(Res.string.admin_invalid_email)
    "invalid_permissions" -> tr(Res.string.admin_invalid_group_permissions)
    else -> adminProblem(e)
}

@Composable
private fun SignInPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val live = rememberLive(client) { client.identitySetup() }
    var setup by remember { mutableStateOf<IdentitySetup?>(null) }
    LaunchedEffect(live.value) { live.value?.let { setup = it } }
    PageHeader(stringResource(Res.string.admin_place_sign_in), stringResource(Res.string.admin_sign_in_subtitle))
    val value = setup
    if (value == null) {
        Pending(live.problem, live.reload)
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
        ProviderSection(client, value) { setup = it }
        PasswordSection(client, value) { setup = it }
        if (value.source != null) GroupSection(client, value) { setup = it }
    }
}

@Composable
private fun ProviderSection(client: wordperch.client.WordPerchClient, setup: IdentitySetup, saved: (IdentitySetup) -> Unit) {
    val c = wp.colors
    val actions = rememberActions()
    var problem by remember { mutableStateOf<String?>(null) }
    Column {
        SectionLabel(stringResource(Res.string.admin_identity_provider))
        if (setup.source == "environment") {
            SettingLine(stringResource(Res.string.admin_name), setup.name.orEmpty())
            SettingLine(stringResource(Res.string.admin_issuer), setup.issuer.orEmpty())
            SettingLine(stringResource(Res.string.admin_client_id), setup.clientId.orEmpty())
            Note(stringResource(Res.string.admin_provider_from_environment))
            return@Column
        }
        val name = remember(setup) { TextFieldState(setup.name.orEmpty()) }
        val issuer = remember(setup) { TextFieldState(setup.issuer.orEmpty()) }
        val clientId = remember(setup) { TextFieldState(setup.clientId.orEmpty()) }
        val secret = remember(setup) { TextFieldState() }
        val admins = remember(setup) { TextFieldState(setup.adminGroups.joinToString(", ")) }
        val readers = remember(setup) { TextFieldState(setup.readerGroups.joinToString(", ")) }
        fun list(state: TextFieldState) = state.text.toString().split(',').map(String::trim).filter(String::isNotEmpty)
        Column(verticalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.padding(top = 8.dp).widthIn(max = 720.dp)) {
            AdminField(stringResource(Res.string.admin_provider_button_name), name, stringResource(Res.string.admin_provider_button_placeholder))
            AdminField(stringResource(Res.string.admin_issuer_url), issuer, "https://id.example.com/application/o/wordperch/")
            AdminField(stringResource(Res.string.admin_client_id), clientId, "wordperch") // i18n-ignore: an example client ID
            AdminField(stringResource(Res.string.admin_client_secret), secret,
                stringResource(if (setup.hasSecret) Res.string.admin_client_secret_kept else Res.string.admin_client_secret_public), secret = true)
            AdminField(stringResource(Res.string.admin_admin_groups), admins, stringResource(Res.string.admin_admin_groups_help))
            AdminField(stringResource(Res.string.admin_reader_groups), readers, stringResource(Res.string.admin_reader_groups_help))
        }
        WpText(stringResource(Res.string.admin_register_at_provider), 14f, c.text2, Modifier.padding(top = 18.dp))
        AddressLine(stringResource(Res.string.admin_redirect_uri), setup.redirectUri)
        AddressLine(stringResource(Res.string.admin_backchannel_logout), setup.logoutUri)
        ProblemLine(problem)
        actions.message?.let { Note(it) }
        Row(Modifier.fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
            if (setup.source == "admin") WpButton(stringResource(Res.string.common_remove), {
                problem = null
                actions.run("remove", tr(Res.string.admin_provider_removed)) {
                    try { saved(client.removeIdentitySetup()) } catch (e: ApiException) { problem = signInSetupProblem(e) }
                }
            }, kind = ButtonKind.SECONDARY, enabled = actions.busy == null)
            WpButton(stringResource(if (actions.busy == "save") Res.string.admin_checking else Res.string.common_save), {
                problem = null
                actions.run("save", tr(Res.string.admin_provider_saved, name.text.toString().trim())) {
                    try {
                        saved(client.saveIdentitySetup(IdentitySetupChange(issuer.text.toString().trim(), clientId.text.toString().trim(),
                            secret.text.toString().takeIf(String::isNotEmpty), name.text.toString().trim(), setup.roleClaim, list(admins), list(readers))))
                    } catch (e: ApiException) {
                        problem = signInSetupProblem(e)
                    }
                }
            }, enabled = actions.busy == null && issuer.text.isNotBlank() && clientId.text.isNotBlank() && name.text.isNotBlank())
        }
    }
}

@Composable
private fun PasswordSection(client: wordperch.client.WordPerchClient, setup: IdentitySetup, saved: (IdentitySetup) -> Unit) {
    val c = wp.colors
    val actions = rememberActions()
    var problem by remember { mutableStateOf<String?>(null) }
    Column {
        SectionLabel(stringResource(Res.string.admin_kavita_passwords))
        Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(14.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(stringResource(Res.string.admin_sign_in_with_kavita), 16f, c.text1, weight = FontWeight.Medium)
                val provider = setup.name ?: stringResource(Res.string.admin_your_provider)
                WpText(when {
                    setup.passwordSignInForced -> stringResource(Res.string.admin_password_forced)
                    setup.source == null -> stringResource(Res.string.admin_password_only)
                    setup.passwordSignIn -> stringResource(Res.string.admin_password_also, provider)
                    else -> stringResource(Res.string.admin_provider_only, provider)
                }, 13f, c.text3, lineHeight = 18f / 13f)
            }
            Toggle(setup.passwordSignIn, stringResource(Res.string.admin_sign_in_with_kavita), enabled = actions.busy == null && setup.source != null && !setup.passwordSignInForced) { on ->
                problem = null
                actions.run("password") {
                    try { saved(client.passwordSignIn(on)) } catch (e: ApiException) { problem = signInSetupProblem(e) }
                }
            }
        }
        if (!setup.passwordSignIn) Note(stringResource(Res.string.admin_password_recovery))
        ProblemLine(problem)
    }
}

@Composable
private fun GroupSection(client: wordperch.client.WordPerchClient, setup: IdentitySetup, saved: (IdentitySetup) -> Unit) {
    val c = wp.colors
    val actions = rememberActions()
    var problem by remember { mutableStateOf<String?>(null) }
    var draft by remember(setup.groups) { mutableStateOf(setup.groups) }
    val adding = rememberTextFieldState()
    Column {
        SectionLabel(stringResource(Res.string.admin_permissions_by_group))
        WpText(stringResource(Res.string.admin_permissions_by_group_note), 13f, c.text3, Modifier.padding(horizontal = 4.dp, vertical = 4.dp), lineHeight = 18f / 13f)
        if (draft.isNotEmpty() && wp.isPhone) draft.forEachIndexed { index, group ->
            fun set(change: GroupPermission) { draft = draft.toMutableList().also { it[index] = change } }
            Column(Modifier.fillMaxWidth().padding(top = 10.dp).clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 12.dp, vertical = 8.dp)) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        WpText(group.group, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                        WpText(groupLibraries(group), 13f, c.text3, maxLines = 1)
                    }
                    WpButton(stringResource(Res.string.common_remove), { draft = draft - group }, kind = ButtonKind.DIMMED, compact = true)
                }
                PermissionRow(stringResource(Res.string.admin_permissions_download), null, group.download) { set(group.copy(download = it)) }
                PermissionRow(stringResource(Res.string.admin_permissions_upload), null, group.upload) { set(group.copy(upload = it)) }
                PermissionRow(stringResource(Res.string.admin_permissions_metadata), null, group.metadata) { set(group.copy(metadata = it)) }
                PermissionRow(stringResource(Res.string.admin_permissions_intelligence), null, group.intelligence) { set(group.copy(intelligence = it)) }
            }
        } else if (draft.isNotEmpty()) {
            TableHead(stringResource(Res.string.admin_column_group) to 2f, stringResource(Res.string.admin_column_download) to 1f,
                stringResource(Res.string.admin_column_upload) to 1f, stringResource(Res.string.admin_column_metadata) to 1f,
                stringResource(Res.string.admin_permissions_intelligence) to 1f, "" to .6f)
            draft.forEachIndexed { index, group ->
                fun set(change: GroupPermission) { draft = draft.toMutableList().also { it[index] = change } }
                TableRow {
                    Column(Modifier.weight(2f)) {
                        WpText(group.group, 15f, c.text1, weight = FontWeight.Medium, maxLines = 1)
                        WpText(groupLibraries(group), 13f, c.text3, maxLines = 1)
                    }
                    Box(Modifier.weight(1f)) { Toggle(group.download, stringResource(Res.string.admin_group_download, group.group)) { set(group.copy(download = it)) } }
                    Box(Modifier.weight(1f)) { Toggle(group.upload, stringResource(Res.string.admin_group_upload, group.group)) { set(group.copy(upload = it)) } }
                    Box(Modifier.weight(1f)) { Toggle(group.metadata, stringResource(Res.string.admin_group_metadata, group.group)) { set(group.copy(metadata = it)) } }
                    Box(Modifier.weight(1f)) {
                        Toggle(group.intelligence, stringResource(Res.string.admin_group_intelligence, group.group)) { set(group.copy(intelligence = it)) }
                    }
                    Box(Modifier.weight(.6f), contentAlignment = Alignment.CenterEnd) {
                        val i = rememberInteraction()
                        val removeLabel = stringResource(Res.string.admin_remove_named, group.group)
                        Box(Modifier.size(32.dp).clip(CircleShape).semantics { contentDescription = removeLabel }
                            .wpTap(i, { draft = draft - group }).background(c.control), contentAlignment = Alignment.Center) { WpIconView(WpIcons.x, 14f, c.text2) }
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            val add = {
                val name = adding.text.toString().trim()
                if (name.isNotEmpty() && draft.none { it.group == name }) {
                    draft = draft + GroupPermission(name)
                    adding.clearText()
                }
            }
            WpField(adding, stringResource(Res.string.admin_group_name_placeholder), Modifier.weight(1f), icon = null, onDone = { add() })
            WpButton(stringResource(Res.string.admin_add_group), { add() }, kind = ButtonKind.SECONDARY, compact = true, enabled = adding.text.isNotBlank())
        }
        ProblemLine(problem)
        actions.message?.let { Note(it) }
        Row(Modifier.fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.End) {
            WpButton(stringResource(Res.string.admin_save_groups), {
                problem = null
                actions.run("groups", tr(Res.string.admin_groups_saved)) {
                    try { saved(client.groupPermissions(draft)) } catch (e: ApiException) { problem = signInSetupProblem(e) }
                }
            }, enabled = actions.busy == null && draft != setup.groups)
        }
    }
}

/** An address the owner copies into the provider: beside its label on a wide screen, under it on a phone, whole. */
/** "3 libraries", or "All libraries" for a group that isn't limited to some. */
@Composable
private fun groupLibraries(group: GroupPermission): String = group.libraries?.let {
    pluralStringResource(Res.plurals.admin_group_libraries, it.size, number(it.size))
} ?: stringResource(Res.string.admin_all_libraries)

@Composable
private fun AddressLine(label: String, value: String) {
    val c = wp.colors
    if (!wp.isPhone) return SettingLine(label, value)
    val rule = c.hairline
    Column(Modifier.fillMaxWidth().drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 4.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        WpText(label, 15f, c.text1, weight = FontWeight.Medium)
        WpText(value, 14f, c.text3, lineHeight = 20f / 14f)
    }
}

@Composable
private fun AdminField(label: String, state: TextFieldState, placeholder: String, secret: Boolean = false) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(label, 14f, wp.colors.text2, weight = FontWeight.Medium)
        WpField(state, placeholder, Modifier.fillMaxWidth(), icon = null, secret = secret)
    }
}

private fun limitsValid(p: ReaderPermissions): Boolean {
    val daily = p.dailyRequests
    val monthly = p.monthlyRequests
    return daily == null || monthly == null || daily <= monthly
}

@Composable
private fun LimitChoice(label: String, choices: List<Int?>, value: Int?, set: (Int?) -> Unit) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(label, 16f, c.text1, weight = FontWeight.Medium)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            // A limit set elsewhere (the API) sits in order among the usual ones, after "No limit".
            (listOf<Int?>(null) + (choices.filterNotNull() + listOfNotNull(value)).distinct().sorted()).forEach { n ->
                WpChip(n?.let { number(it) } ?: stringResource(Res.string.admin_no_limit), n == value, { set(n) }, fullTouch = true)
            }
        }
    }
}

@Composable
private fun UsageFact(label: String, value: String) {
    val c = wp.colors
    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        WpText(label, 15f, c.text2, Modifier.weight(1f))
        WpText(value, 15f, c.text1, weight = FontWeight.Medium)
    }
}

@Composable
private fun PermissionRow(label: String, description: String?, on: Boolean, set: (Boolean) -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val state = stringResource(if (on) Res.string.common_on else Res.string.common_off)
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).wpTap(i, { set(!on) }, role = Role.Switch)
            .semantics { stateDescription = state }.padding(horizontal = 4.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(label, 16f, c.text1, weight = FontWeight.Medium, maxLines = 1)
            description?.let { WpText(it, 13f, c.text3, lineHeight = 18f / 13f) }
        }
        WpSwitch(on)
    }
}

/** The invite panel, at the right over the page as the prototype draws it. */
@Composable
private fun InvitePanel(model: AppModel, ui: AdminUi, close: () -> Unit) {
    val c = wp.colors
    val name = rememberTextFieldState()
    var invitation by remember { mutableStateOf<ReaderInvitation?>(null) }
    var invited by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val phone = wp.isPhone
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    val valid = name.text.isNotBlank() && name.text.trim().length <= 80
    val create = {
        val client = model.client
        if (client != null && valid && !busy) scope.launch {
            busy = true
            problem = null
            invitation = null
            try {
                invitation = client.inviteReader(name.text.toString())
                invited = name.text.toString().trim()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                problem = when {
                    e is ApiException && e.status == 409 -> tr(Res.string.admin_invite_too_many)
                    e is ApiException && e.status == 403 -> tr(Res.string.admin_invite_owner_again)
                    e is ApiException -> tr(Res.string.admin_invite_failed)
                    else -> tr(Res.string.admin_cant_reach_server_sentence)
                }
            }
            busy = false
        }
    }
    // One standard sheet (#74): scrim, one-step Back and Escape, safe area, focus kept inside on TV.
    WpModal(close, hold = busy) {
        Column(
            Modifier.align(if (phone) Alignment.BottomCenter else Alignment.CenterEnd).then(if (phone) Modifier.fillMaxWidth() else Modifier.width(512.dp).fillMaxHeight())
                .padding(if (phone) 0.dp else 16.dp).pullToDismiss(if (phone) LocalSheetDismiss.current else null)
                .clip(if (phone) RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp) else RoundedCornerShape(24.dp)).background(c.raised)
                .then(if (phone) Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)) else Modifier).padding(28.dp),
            verticalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText(stringResource(Res.string.admin_invite_reader), 22f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
                val i = rememberInteraction()
                val closeLabel = stringResource(Res.string.common_close)
                Box(Modifier.size(32.dp).clip(CircleShape).semantics { contentDescription = closeLabel }.wpTap(i, close).background(c.control),
                    contentAlignment = Alignment.Center) { WpIconView(WpIcons.x, 16f, c.text1) }
            }
            WpText(stringResource(Res.string.admin_invite_intro), 15f, c.text3, lineHeight = 21f / 15f)
            LabelledField(stringResource(Res.string.admin_invite_username), name, stringResource(Res.string.admin_invite_username_placeholder), onDone = { create() },
                help = stringResource(Res.string.admin_invite_username_help))
            ProblemLine(problem)
            invitation?.let { inv ->
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpText(stringResource(Res.string.admin_invitation_for, invited), 13f, c.text2, weight = FontWeight.SemiBold)
                    Command(inv.code, prompt = false)
                    // The same code as a link: opening it fills the code into sign-in.
                    model.server?.let { server -> Command("$server/reader/?invite=${inv.code}", 12f, prompt = false) }
                    WpText(stringResource(Res.string.admin_invite_share, invited), 13f, c.text3, lineHeight = 18f / 13f)
                }
            }
            Spacer(Modifier.weight(1f, fill = !phone))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                WpButton(stringResource(if (invitation != null) Res.string.common_done else Res.string.common_cancel), close, kind = ButtonKind.SECONDARY)
                WpButton(stringResource(if (busy) Res.string.admin_creating else if (invitation != null) Res.string.admin_create_another
                    else Res.string.admin_create_invite), { create() }, enabled = valid && !busy)
            }
        }
    }
}

/* AI and X-Ray. */

@Composable
private fun AiPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val models = rememberLive(client) { client.adminModels() }
    var selection by remember(client) { mutableStateOf<String?>(null) }
    val target = selection ?: models.value?.firstOrNull()?.id
    val grants = rememberLive(client, target) { client.providerGrants(target) }
    val jobs = rememberLive(client) { client.adminJobs() }
    val runtime = rememberLive(client) { client.agentRuntime() }
    val actions = rememberActions()
    var list by remember(client, target) { mutableStateOf<List<LocalProviderGrant>?>(null) }
    LaunchedEffect(grants.value) { grants.value?.let { list = it } }
    // While anything runs, the table follows it.
    val working = (jobs.value?.running ?: 0) + (jobs.value?.queued ?: 0) > 0
    LaunchedEffect(working, jobs.value) { if (working) { kotlinx.coroutines.delay(4_000); jobs.reload() } }
    val summary = jobs.value?.let { j ->
        when {
            j.running > 0 -> stringResource(Res.string.admin_ai_running, j.running, j.queued)
            j.queued > 0 -> stringResource(Res.string.admin_ai_waiting, j.queued)
            else -> null
        }
    } ?: stringResource(Res.string.admin_ai_subtitle)
    PageHeader(stringResource(Res.string.admin_place_ai), summary) {
        WpButton(stringResource(Res.string.admin_refresh), { models.reload(); grants.reload(); jobs.reload(); runtime.reload() }, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw)
    }
    // Readers' own keys come first: on a fresh server they're how readers get answers at all (#207).
    OpenCodeReaders(client, model.platform::openUrl)
    Spacer(Modifier.height(36.dp))
    // Agent programs run only in containers, so their engine comes first: one calm status block.
    AgentContainers(runtime, client)
    Spacer(Modifier.height(36.dp))
    ClaudeReaders(client)
    Spacer(Modifier.height(36.dp))
    CodexOperator(client)
    Spacer(Modifier.height(36.dp))
    JobsTable(jobs, actions, client)
    Spacer(Modifier.height(36.dp))
    PrepareBooks(model, onStarted = jobs.reload)
    Spacer(Modifier.height(36.dp))
    SectionLabel(stringResource(Res.string.admin_local_model_access))
    val available = models.value.orEmpty()
    if (available.isNotEmpty()) {
        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (item in available) WpChip(if (item.status == "offline") stringResource(Res.string.admin_model_offline, item.label) else item.label,
                item.id == target, { if (actions.busy == null) selection = item.id })
        }
        Spacer(Modifier.height(14.dp))
    }
    val shown = list
    if (shown == null) { Pending(grants.problem, grants.reload); return }
    TableHead(stringResource(Res.string.admin_column_reader) to 2f, stringResource(Res.string.admin_column_may_use_model) to 1.3f,
        stringResource(Res.string.admin_column_may_schedule) to 1.3f)
    if (shown.isEmpty()) TableRow { WpText(stringResource(Res.string.admin_grants_empty), 15f, c.text3) }
    shown.forEach { grant ->
        fun change(update: LocalProviderGrantUpdate) = actions.run(grant.id) {
            val updated = client.changeProviderGrant(grant.id, update, target)
            list = list?.map { if (it.id == updated.id) updated else it }
        }
        TableRow {
            WpText(grant.name, 15f, c.text1, Modifier.weight(2f), weight = FontWeight.SemiBold, maxLines = 1)
            Box(Modifier.weight(1.3f)) {
                Toggle(grant.allowed, stringResource(Res.string.admin_grant_model_access, grant.name), actions.busy == null) {
                    change(LocalProviderGrantUpdate(allowed = it))
                }
            }
            Box(Modifier.weight(1.3f)) {
                if (grant.allowed) Toggle(grant.canSchedule, stringResource(Res.string.admin_grant_scheduling, grant.name), actions.busy == null) {
                    change(LocalProviderGrantUpdate(allowed = true, canSchedule = it))
                } else WpText(stringResource(Res.string.admin_needs_model_access), 14f, c.text4)
            }
        }
    }
    Note(actions.message)
    WpText(stringResource(Res.string.admin_scheduled_note), 13f, c.text3, Modifier.padding(top = 14.dp))
}

/** The container engine and the agent programs, read-only (#178). */
@Composable
private fun AgentContainers(status: Live<AgentRuntimeStatus>, client: WordPerchClient) {
    val c = wp.colors
    val actions = rememberActions()
    SectionLabel(stringResource(Res.string.admin_agent_programs))
    val value = status.value
    if (value == null) { Pending(status.problem, status.reload); return }
    SettingLine(stringResource(Res.string.admin_containers), containerEngine(value))
    value.warning?.let { WpText(it, 14f, c.text2, Modifier.padding(start = 4.dp, top = 12.dp, bottom = 12.dp), lineHeight = 20f / 14f) }
    for (harness in value.harnesses) SettingLine(harness.label, harnessState(harness))
    if (value.engine != null) SettingLine(stringResource(Res.string.admin_updates), updateSchedule(value))
    // Each program's image and the one kept from its last update, which the owner can go back to (#177).
    for (harness in value.harnesses) {
        harness.image?.let { ImageLine(stringResource(Res.string.admin_harness_image, harness.label), imageLine(it)) }
        harness.previous?.let { previous ->
            ImageLine(stringResource(Res.string.admin_kept_for_rollback), imageLine(previous)) {
                WpButton(stringResource(Res.string.admin_roll_back), {
                    actions.run(harness.id, rolledBackNote(harness.label, previous)) {
                        client.rollBackAgentImage(harness.id)
                        status.reload()
                    }
                }, kind = ButtonKind.SECONDARY, enabled = actions.busy == null && previous.verified, compact = true)
            }
        }
    }
    Note(actions.message)
    for (harness in value.harnesses) harnessCheckNote(harness)?.let {
        WpText(it, 14f, c.text2, Modifier.padding(start = 4.dp, top = 12.dp), lineHeight = 20f / 14f)
    }
    containersNote(value)?.let { WpText(it, 13f, c.text3, Modifier.padding(top = 14.dp, start = 4.dp), lineHeight = 18f / 13f) }
    RecentRuns(value.harnesses)
    EgressProxies(value.egress)
}

/** The newest runs across agent programs (#175): what each was for, when, and how it ended. Never whose it was. */
@Composable
private fun RecentRuns(harnesses: List<HarnessReadiness>) {
    val runs = recentRuns(harnesses)
    if (runs.isEmpty()) return
    val c = wp.colors
    Spacer(Modifier.height(18.dp))
    // On a phone the start time sits under the run, so nothing is cut short.
    val phone = wp.isPhone
    val recent = stringResource(Res.string.admin_column_recent_runs)
    val outcome = stringResource(Res.string.admin_column_result)
    if (phone) TableHead(recent to 1.3f, outcome to 1f)
    else TableHead(recent to 1.6f, stringResource(Res.string.admin_column_started) to 1f, outcome to 1.8f)
    for ((label, run) in runs) TableRow {
        val result = if (run.outcome == "failed" || run.outcome == "refused") c.text1 else c.text2
        if (phone) {
            androidx.compose.foundation.layout.Column(Modifier.weight(1.3f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(runKind(label, run.kind), 15f, c.text1, maxLines = 1)
                WpText(startedAgo(run.startedAt), 13f, c.text3, maxLines = 1)
            }
            WpText(runResult(run), 15f, result, Modifier.weight(1f), maxLines = 3)
        } else {
            WpText(runKind(label, run.kind), 15f, c.text1, Modifier.weight(1.6f), maxLines = 1)
            WpText(startedAgo(run.startedAt), 15f, c.text2, Modifier.weight(1f), maxLines = 1)
            WpText(runResult(run), 15f, result, Modifier.weight(1.8f), maxLines = 2)
        }
    }
}

/** The newest runs across every program, at most [limit], each with its program's label. */
internal fun recentRuns(harnesses: List<HarnessReadiness>, limit: Int = 6): List<Pair<String, AgentRun>> =
    harnesses.flatMap { h -> h.runs.map { h.label to it } }.sortedByDescending { it.second.startedAt }.take(limit)

/** "Claude · Explain", "Claude · Sign-in check", … */
internal fun runKind(label: String, kind: String): String = "$label · " + tr(when (kind) {
    "status" -> Res.string.admin_run_status
    "sign_in" -> Res.string.admin_run_sign_in
    "sign_out" -> Res.string.admin_run_sign_out
    "explain" -> Res.string.admin_run_explain
    "credentials" -> Res.string.admin_run_credentials
    else -> Res.string.admin_run_start
})

/** "Finished in 4 s", "Running", "Stopped", "Failed: …" or "Refused: …". A refreshed sign-in is "Saved". */
internal fun runResult(run: AgentRun): String {
    val reason = run.reason?.trimEnd('.')
    if (run.kind == "credentials" && run.outcome == "completed") return tr(Res.string.admin_run_saved)
    return when (run.outcome) {
        "discarded" -> tr(Res.string.admin_run_discarded)
        "running" -> tr(Res.string.admin_run_running)
        "completed" -> run.seconds?.takeIf { it >= 1 }?.let { tr(Res.string.admin_run_finished_in, shownNumber(it)) } ?: tr(Res.string.admin_run_finished)
        "stopped" -> tr(Res.string.admin_job_stopped)
        "refused" -> reason?.let { tr(Res.string.admin_refused_reason, it) } ?: tr(Res.string.admin_refused)
        else -> reason?.let { tr(Res.string.admin_run_failed_reason, it) } ?: tr(Res.string.admin_run_failed)
    }
}

/**
 * Each agent program's network proxy (#176): whether it runs and what it let through or refused, then the most
 * recent refusals. The proxy never sees what a request carries, so neither does this.
 */
@Composable
private fun EgressProxies(proxies: List<EgressProxyStatus>) {
    if (proxies.isEmpty()) return
    val c = wp.colors
    Spacer(Modifier.height(28.dp))
    SectionLabel(stringResource(Res.string.admin_network_access))
    for (proxy in proxies) SettingLine(stringResource(Res.string.admin_proxy_label, proxy.label), egressState(proxy))
    for (proxy in proxies) egressNote(proxy)?.let {
        WpText(it, 14f, c.text2, Modifier.padding(start = 4.dp, top = 12.dp), lineHeight = 20f / 14f)
    }
    val refusals = recentRefusals(proxies)
    if (refusals.isEmpty()) return
    Spacer(Modifier.height(18.dp))
    TableHead(stringResource(Res.string.admin_column_refused) to 2f, stringResource(Res.string.admin_column_for) to 1f,
        stringResource(Res.string.admin_column_why) to 1.6f)
    for ((label, refusal) in refusals) TableRow {
        WpText(refusalTarget(refusal), 15f, c.text1, Modifier.weight(2f), maxLines = 1)
        WpText(label, 15f, c.text2, Modifier.weight(1f), maxLines = 1)
        WpText(refusalReason(refusal.reason), 15f, c.text2, Modifier.weight(1.6f), maxLines = 2)
    }
    WpText(stringResource(Res.string.admin_proxy_note),
        13f, c.text3, Modifier.padding(top = 14.dp, start = 4.dp), lineHeight = 18f / 13f)
}

/** "Running · 12 allowed, 2 refused", "Starts when first needed", "Restarting" or "Not running". */
internal fun egressState(proxy: EgressProxyStatus): String = when (proxy.state) {
    "running" -> tr(Res.string.admin_proxy_running, shownNumber(proxy.admitted), shownNumber(proxy.refused))
    "stopped" -> tr(Res.string.admin_proxy_stopped)
    "restarting" -> tr(Res.string.admin_proxy_restarting)
    else -> tr(Res.string.admin_proxy_not_running)
}

/** One sentence when the server had to restart a proxy, or couldn't start it. */
@Composable
internal fun egressNote(proxy: EgressProxyStatus): String? = egressNote(proxy) { resource, n, args -> pluralStringResource(resource, n, *args) }

/** [egressNote], with its restarts counted by [count]. */
internal inline fun egressNote(proxy: EgressProxyStatus, count: Counted): String? {
    val problem = proxy.problem?.trimEnd('.')
    return when {
        proxy.state == "failed" -> problem?.let { tr(Res.string.admin_proxy_failed_reason, proxy.label, it) }
            ?: tr(Res.string.admin_proxy_failed, proxy.label)
        proxy.restarts > 0 -> problem?.let {
            count(Res.plurals.admin_proxy_restarted_reason, proxy.restarts, arrayOf<Any>(proxy.restarts, proxy.label, it.replaceFirstChar(Char::lowercase)))
        } ?: count(Res.plurals.admin_proxy_restarted, proxy.restarts, arrayOf<Any>(proxy.restarts, proxy.label))
        else -> null
    }
}

/** The newest refusals across every proxy, at most [limit], each with its program's label. */
internal fun recentRefusals(proxies: List<EgressProxyStatus>, limit: Int = 6): List<Pair<String, EgressRefusal>> =
    proxies.flatMap { proxy -> proxy.refusals.map { proxy.label to it } }
        .sortedByDescending { it.second.at.orEmpty() }
        .take(limit)

internal fun refusalTarget(refusal: EgressRefusal): String =
    (refusal.host ?: tr(Res.string.admin_unknown_site)) + (refusal.port?.takeIf { it != "443" }?.let { ":$it" } ?: "")

/** The proxy's reason, in words. */
internal fun refusalReason(reason: String?): String = when (reason) {
    "not-allowed" -> tr(Res.string.admin_refusal_not_allowed)
    "port", "not-connect" -> tr(Res.string.admin_refusal_not_connect)
    "private-address" -> tr(Res.string.admin_refusal_private)
    "not-a-name", "bad-target" -> tr(Res.string.admin_refusal_not_a_name)
    "dns" -> tr(Res.string.admin_refusal_dns)
    "dial" -> tr(Res.string.admin_refusal_dial)
    null -> tr(Res.string.admin_refused)
    else -> tr(Res.string.admin_refused_reason, reason.replace('-', ' '))
}

/** An image's line, with an optional action at its end. On a phone the details sit under the label, whole. */
@Composable
private fun ImageLine(label: String, value: String, action: (@Composable () -> Unit)? = null) {
    val c = wp.colors
    val rule = c.hairline
    val line = Modifier.fillMaxWidth().heightIn(min = 48.dp)
        .drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 4.dp, vertical = 8.dp)
    if (wp.isPhone) {
        androidx.compose.foundation.layout.Column(line, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText(label, 15f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                action?.invoke()
            }
            WpText(value, 14f, c.text3, lineHeight = 20f / 14f)
        }
        return
    }
    Row(line, horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(label, 15f, c.text1, weight = FontWeight.Medium)
        WpText(value, 15f, c.text3, Modifier.weight(1f), maxLines = 2, align = androidx.compose.ui.text.style.TextAlign.End)
        action?.invoke()
    }
}

/**
 * "2.3.0 · recipe r2 · sha256:1a2b3c4d5e6f": the version and recipe an image was built from and the start of its
 * content digest, or that it no longer matches its record.
 */
internal fun imageLine(image: AgentImage): String {
    val digest = "sha256:" + image.digest.removePrefix("sha256:").take(12)
    if (!image.verified) return tr(Res.string.admin_image_unverified, digest)
    return listOfNotNull(image.version, image.revision?.let { tr(Res.string.admin_image_recipe, it) }, digest).joinToString(" · ")
}

/** What a rollback did, in one sentence. */
internal fun rolledBackNote(label: String, image: AgentImage): String {
    val version = image.version ?: return tr(Res.string.admin_rolled_back_previous, label)
    return image.revision?.let { tr(Res.string.admin_rolled_back_recipe, label, version, it) } ?: tr(Res.string.admin_rolled_back_version, label, version)
}

/**
 * "Podman (rootless)", "Docker (rootful)", "Docker Desktop (virtual machine)", "Podman (virtual machine)" or
 * "Not available". An engine in the user's own virtual machine is never called rootful: its root is not this
 * computer's (#179).
 */
internal fun containerEngine(status: AgentRuntimeStatus): String = status.engine?.let {
    when {
        it.virtualMachine -> tr(Res.string.admin_engine_virtual_machine, if (it.kind == "podman") "Podman" else "Docker Desktop") // i18n-ignore: product names
        else -> tr(if (it.rootless) Res.string.admin_engine_rootless else Res.string.admin_engine_rootful, if (it.kind == "podman") "Podman" else "Docker")
    }
} ?: tr(Res.string.admin_engine_none)

internal fun harnessState(harness: HarnessReadiness): String = when (harness.state) {
    "ready" -> tr(Res.string.admin_harness_ready)
    "update_available" -> tr(Res.string.admin_harness_update_available)
    "not_installed" -> tr(Res.string.admin_harness_not_installed)
    else -> tr(Res.string.admin_harness_needs_engine)
}

/** How agent programs are kept up to date (#154). */
internal fun updateSchedule(status: AgentRuntimeStatus): String =
    tr(if (status.updates == "manual") Res.string.admin_updates_manual else Res.string.admin_updates_daily)

/** One sentence when the last update check of [harness] failed or is waiting; the working version stays in place. */
internal fun harnessCheckNote(harness: HarnessReadiness): String? {
    val check = harness.lastCheck ?: return null
    return when (check.outcome) {
        "failed" -> check.reasons.firstOrNull()?.let { tr(Res.string.admin_harness_check_failed_reason, harness.label, it.trimEnd('.')) }
            ?: tr(Res.string.admin_harness_check_failed, harness.label)
        "waiting_for_idle" -> tr(Res.string.admin_harness_check_waiting, harness.label)
        else -> null
    }
}

/** One sentence when no agent program can run, so the owner knows what still works. */
internal fun containersNote(status: AgentRuntimeStatus): String? = when {
    status.harnesses.any { it.state == "ready" || it.state == "update_available" } -> null
    // The server's own words for a missing engine say no more than the note does.
    status.engine == null -> status.unavailable?.takeIf { it != "Needs Docker or Podman on your server" }
        ?.let { tr(Res.string.admin_containers_need_engine_reason, it) } ?: tr(Res.string.admin_containers_need_engine)
    else -> tr(Res.string.admin_containers_no_program)
}

/** Why a job stopped, in words. */
internal fun jobReason(reason: String?): String = when (reason) {
    null -> tr(Res.string.admin_job_stopped)
    "source_changed_reselect" -> tr(Res.string.admin_job_source_changed)
    "provider_not_found", "provider_unavailable" -> tr(Res.string.admin_job_model_unavailable)
    "provider_grant_required" -> tr(Res.string.admin_job_grant_required)
    "empty_edition" -> tr(Res.string.admin_job_empty_edition)
    "library_unavailable", "reader_unavailable" -> tr(Res.string.admin_job_kavita_unreachable)
    "download_denied" -> tr(Res.string.admin_job_download_denied)
    else -> tr(Res.string.admin_job_stopped_reason, reason.replace('_', ' '))
}

/** Why the server's own model can't take work, in one sentence. */
internal fun localModelProblem(reason: String?): String = when (reason) {
    null -> tr(Res.string.admin_local_not_ready)
    "local_provider_unreachable" -> tr(Res.string.admin_local_unreachable)
    "local_provider_model_missing" -> tr(Res.string.admin_local_model_missing)
    else -> tr(Res.string.admin_local_not_ready_reason, jobReason(reason).lowercase())
}

/** A job's progress, in words, for the table. */
internal fun jobProgress(state: String, done: Int, total: Int, reason: String?): String = when (state) {
    "queued" -> tr(Res.string.admin_job_waiting)
    "running" -> if (total > 0) "${(done * 100 / total).coerceIn(0, 99)}%" else tr(Res.string.admin_job_starting)
    "succeeded" -> tr(Res.string.admin_job_done)
    "partial" -> tr(Res.string.admin_job_partial, done, total)
    "cancelled" -> tr(Res.string.admin_job_cancelled)
    else -> jobReason(reason)
}

/** Each recipe's job, by the book it's for. */
private val recipes = mapOf("chapter_summary" to Res.string.admin_job_recaps_for)

@OptIn(kotlin.time.ExperimentalTime::class)
private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

/**
 * How long ago [at] was. Outside composition, so the one minute and one hour have their own sentences; every other
 * count is two or more.
 */
internal fun startedAgo(at: Long, now: Long = nowSeconds()): String {
    val s = (now - at).coerceAtLeast(0)
    return when {
        s < 60 -> tr(Res.string.ago_now)
        s < 120 -> tr(Res.string.admin_ago_one_minute)
        s < 3600 -> tr(Res.string.admin_ago_minutes, s / 60)
        s < 7200 -> tr(Res.string.admin_ago_one_hour)
        s < 86_400 -> tr(Res.string.admin_ago_hours, s / 3600)
        s < 2 * 86_400 -> tr(Res.string.ago_yesterday)
        else -> tr(Res.string.admin_ago_days, s / 86_400)
    }
}

/** Every reader's jobs, newest work first, each with the one thing that can be done to it. */
@Composable
private fun JobsTable(jobs: Live<wordperch.client.AdminJobs>, actions: Actions, client: WordPerchClient) {
    val c = wp.colors
    SectionLabel(stringResource(Res.string.admin_jobs))
    val value = jobs.value
    if (value == null) { Pending(jobs.problem, jobs.reload); return }
    if (value.jobs.isNotEmpty()) TableHead(stringResource(Res.string.admin_column_job) to 2.4f, stringResource(Res.string.admin_column_for) to 1f,
        stringResource(Res.string.admin_column_progress) to 1.6f, stringResource(Res.string.admin_column_started) to 1f, "" to 0.8f)
    if (value.jobs.isEmpty()) TableRow { WpText(stringResource(Res.string.admin_jobs_empty), 15f, c.text3) }
    value.jobs.forEach { job ->
        TableRow {
            WpText(stringResource(recipes[job.recipe] ?: Res.string.admin_job_prepare_for, job.title), 15f, c.text1, Modifier.weight(2.4f),
                weight = FontWeight.SemiBold, maxLines = 2)
            WpText(if (job.visibility == "shared") stringResource(Res.string.admin_job_all_readers) else job.reader, 14f, c.text2, Modifier.weight(1f), maxLines = 1)
            WpText(jobProgress(job.state, job.completedStages, job.totalStages, job.reason), 14f,
                if (job.state in setOf("failed", "blocked")) c.text1 else c.text2, Modifier.weight(1.6f), maxLines = 2)
            WpText(if (job.state == "queued") stringResource(Res.string.admin_job_queued) else startedAgo(job.createdAt), 14f, c.text3, Modifier.weight(1f), maxLines = 1)
            Box(Modifier.weight(0.8f)) {
                when (job.state) {
                    "queued", "running" -> WpButton(stringResource(if (actions.busy == job.id) Res.string.admin_cancelling else Res.string.common_cancel), {
                        actions.run(job.id) { try { client.adminJobAction(job.id, retry = false) } finally { jobs.reload() } }
                    }, kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
                    "failed", "blocked", "partial", "cancelled" -> WpButton(stringResource(if (actions.busy == job.id) Res.string.admin_retrying else Res.string.admin_retry), {
                        actions.run(job.id) { try { client.adminJobAction(job.id, retry = true) } finally { jobs.reload() } }
                    }, kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
                }
            }
        }
    }
    Note(actions.message)
}

private val runTimes = listOf("01:00", "03:00", "05:00")

/**
 * Choose books, across as many pages as the library has, and prepare their recaps now or on a
 * schedule. The server runs this as the signed-in reader, within what the owner allowed them.
 */
@Composable
private fun PrepareBooks(model: AppModel, onStarted: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    SectionLabel(stringResource(Res.string.admin_prepare_books))
    if (model.session !is Session.Reader) {
        WpText(stringResource(Res.string.admin_prepare_sign_in), 15f, c.text3)
        return
    }
    val status = rememberLive(client) { client.localProviderStatus() }
    val allowed = status.value
    if (allowed == null) { Pending(status.problem, status.reload); return }
    if (!allowed.enabled || !allowed.ready) {
        WpText(localModelProblem(allowed.reason), 15f, c.text3)
        return
    }
    val query = rememberTextFieldState()
    var books by remember { mutableStateOf<List<wordperch.client.ShelfBook>>(emptyList()) }
    var cursor by remember { mutableStateOf<String?>(null) }
    var total by remember { mutableStateOf<Int?>(null) }
    var loading by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val chosen = remember { mutableStateOf(mapOf<String, String>()) }
    var mode by remember { mutableStateOf("now") }
    var time by remember { mutableStateOf(runTimes[1]) }
    var day by remember { mutableIntStateOf(7) }
    val actions = rememberActions()
    val scope = rememberCoroutineScope()
    fun load(more: Boolean) {
        if (loading) return
        loading = true
        scope.launch {
            try {
                val page = client.shelf(cursor = if (more) cursor else null, query = query.text.toString().trim(), sort = "title")
                books = if (more) books + page.books else page.books
                cursor = page.nextCursor
                total = page.total
                problem = null
            } catch (e: CancellationException) { throw e } catch (e: Throwable) { problem = adminProblem(e) }
            loading = false
        }
    }
    LaunchedEffect(Unit) { load(false) }
    Panel {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            WpField(query, stringResource(Res.string.admin_find_book), Modifier.weight(1f), onDone = { load(false) }, height = 44.dp, radius = 10.dp, textSize = 15f)
            WpButton(stringResource(Res.string.admin_search), { load(false) }, kind = ButtonKind.SECONDARY, compact = true)
        }
        problem?.let { WpText(it, 14f, c.text2) }
        Column {
            books.forEach { book ->
                val on = book.id in chosen.value
                val i = rememberInteraction()
                Row(Modifier.fillMaxWidth().heightIn(min = 44.dp)
                    .semantics(mergeDescendants = true) { toggleableState = androidx.compose.ui.state.ToggleableState(on) }
                    .wpTap(i, { chosen.value = if (on) chosen.value - book.id else chosen.value + (book.id to book.title) }, role = Role.Checkbox)
                    .padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(20.dp).clip(RoundedCornerShape(5.dp)).background(if (on) c.primary else c.control), contentAlignment = Alignment.Center) {
                        if (on) WpIconView(WpIcons.check, 14f, c.textOnPrimary)
                    }
                    WpText(book.title, 15f, c.text1, Modifier.weight(1f), maxLines = 1)
                    book.author?.let { WpText(it, 14f, c.text3, maxLines = 1) }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText(total?.let { stringResource(Res.string.admin_showing, books.size, it) } ?: if (loading) stringResource(Res.string.common_loading) else "",
                13f, c.text3, Modifier.weight(1f))
            if (cursor != null) WpButton(stringResource(if (loading) Res.string.common_loading else Res.string.admin_show_more), { load(true) },
                kind = ButtonKind.SECONDARY, compact = true, enabled = !loading)
        }
    }
    Spacer(Modifier.height(18.dp))
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpChip(stringResource(Res.string.admin_run_now), mode == "now", { mode = "now" })
        if (allowed.canSchedule) {
            WpChip(stringResource(Res.string.admin_every_night), mode == "daily", { mode = "daily" })
            WpChip(stringResource(Res.string.admin_every_week), mode == "weekly", { mode = "weekly" })
        }
    }
    if (!allowed.canSchedule) WpText(stringResource(Res.string.admin_schedule_hint), 13f, c.text3, Modifier.padding(top = 8.dp))
    if (mode != "now") {
        Row(Modifier.padding(top = 12.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            runTimes.forEach { t -> WpChip(stringResource(Res.string.admin_at_time, t.trimStart('0')), time == t, { time = t }) }
        }
        if (mode == "weekly") Row(Modifier.padding(top = 8.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            stringArrayResource(Res.array.weekdays_short).forEachIndexed { n, d -> WpChip(d, day == n + 1, { day = n + 1 }) }
        }
    }
    val count = chosen.value.size
    val label = when {
        count == 0 -> stringResource(Res.string.admin_choose_books)
        mode == "now" -> pluralStringResource(Res.plurals.admin_prepare_count, count, count)
        else -> pluralStringResource(Res.plurals.admin_schedule_count, count, count)
    }
    Row(Modifier.padding(top = 18.dp), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpButton(if (actions.busy == "prepare") stringResource(Res.string.admin_starting) else label, {
            val items = chosen.value.keys.map { wordperch.client.MetadataSelection(it) }
            actions.run("prepare", if (mode == "now") tr(Res.string.admin_prepare_started) else tr(Res.string.admin_prepare_scheduled, time.trimStart('0'))) {
                if (mode == "now") client.startMetadataBatch(wordperch.client.MetadataBatchInput(operationUuid(), items, "chapter_summary", "en", "private", true))
                else client.scheduleMetadata(wordperch.client.MetadataScheduleInput(items, mode, time, day.takeIf { mode == "weekly" },
                    model.platform.zoneId(), "chapter_summary", "en", "private", true))
                chosen.value = emptyMap()
                onStarted()
            }
        }, enabled = count > 0 && actions.busy == null)
        if (count > 0) WpButton(stringResource(Res.string.admin_clear), { chosen.value = emptyMap() }, kind = ButtonKind.SECONDARY, compact = true)
    }
    Note(actions.message)
    WpText(stringResource(Res.string.admin_prepare_privacy), 13f, c.text3, Modifier.padding(top = 10.dp))
    Schedules(client)
}

@Composable
private fun Schedules(client: WordPerchClient) {
    val c = wp.colors
    val schedules = rememberLive(client) { client.metadataSchedules() }
    val actions = rememberActions()
    val list = schedules.value ?: return
    if (list.isEmpty()) return
    Spacer(Modifier.height(28.dp))
    SectionLabel(stringResource(Res.string.admin_your_schedules))
    TableHead(stringResource(Res.string.admin_column_when) to 1.6f, stringResource(Res.string.admin_column_books) to 1f,
        stringResource(Res.string.admin_column_next_run) to 1.4f, "" to 1.4f)
    val weekDays = stringArrayResource(Res.array.weekdays_short)
    list.forEach { s ->
        TableRow {
            val at = s.localTime.trimStart('0')
            val whenText = if (s.rule == "weekly") stringResource(Res.string.admin_schedule_weekly, weekDays.getOrNull((s.dayOfWeek ?: 1) - 1) ?: "", at)
                else stringResource(Res.string.admin_schedule_nightly, at)
            WpText(whenText, 15f, c.text1, Modifier.weight(1.6f), weight = FontWeight.SemiBold, maxLines = 1)
            WpText(number(s.items.size), 14f, c.text2, Modifier.weight(1f))
            WpText(if (s.paused) stringResource(Res.string.admin_paused) else s.nextRunLocal?.replace('T', ' ')?.take(16) ?: "—", 14f, c.text2,
                Modifier.weight(1.4f), maxLines = 1)
            Row(Modifier.weight(1.4f), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpButton(stringResource(if (s.paused) Res.string.admin_resume else Res.string.admin_pause), {
                    actions.run(s.id) { try { client.pauseMetadataSchedule(s, !s.paused) } finally { schedules.reload() } }
                }, kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
                WpButton(stringResource(Res.string.admin_delete), {
                    actions.run(s.id) { try { client.deleteMetadataSchedule(s.id) } finally { schedules.reload() } }
                }, kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
            }
        }
    }
    Note(actions.message)
}


/* Plugins. */

private val pluginStatus = mapOf(
    "ACTIVE" to Res.string.admin_plugin_running, "AWAITING_APPROVAL" to Res.string.admin_plugin_awaiting_approval,
    "NEEDS_SETTINGS" to Res.string.admin_plugin_needs_settings, "DISABLED" to Res.string.admin_plugin_disabled,
    "FAILED" to Res.string.admin_plugin_failed, "INVALID" to Res.string.admin_plugin_invalid,
)

/** What each permission lets a plugin do, in words an owner can judge. */
private fun describe(permission: String): String = when {
    permission == "library:read" -> tr(Res.string.admin_plugin_may_library_read)
    permission == "storage" -> tr(Res.string.admin_plugin_may_storage)
    permission == "text:read" -> tr(Res.string.admin_plugin_may_text_read)
    permission.startsWith("network:") -> tr(Res.string.admin_plugin_may_network, permission.removePrefix("network:"))
    else -> permission
}

@Composable
private fun PluginsPage(model: AppModel, overview: Live<AdminOverview>) {
    val c = wp.colors
    val client = model.client ?: return
    val plugins = rememberLive(client) { client.adminPlugins() }
    val actions = rememberActions()
    var open by remember { mutableStateOf<String?>(null) }
    var removing by remember { mutableStateOf<String?>(null) }
    fun act(key: String, done: String? = null, block: suspend () -> Unit) = actions.run(key, done) {
        try { block() } finally { plugins.reload(); overview.reload() }
    }
    val pick = AdminHooks.pickFile
    PageHeader(stringResource(Res.string.admin_place_plugins), stringResource(Res.string.admin_plugins_subtitle)) {
        if (pick != null) WpButton(stringResource(if (actions.busy == "install") Res.string.admin_installing else Res.string.admin_install_plugin), {
            act("install", tr(Res.string.admin_plugin_installed_review)) {
                val jar = pick(".jar,application/java-archive") ?: return@act
                client.installPlugin(jar)
            }
        }, kind = ButtonKind.SECONDARY, icon = WpIcons.plus, enabled = actions.busy == null)
    }
    val list = plugins.value
    if (list == null) { Pending(plugins.problem, plugins.reload); return }
    Note(actions.message)
    Column(Modifier.fillMaxWidth().padding(top = if (actions.message != null) 14.dp else 0.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (list.isEmpty()) Panel { WpText(stringResource(Res.string.admin_plugins_empty), 15f, c.text2) }
        list.forEach { plugin ->
            PluginCard(plugin, open == plugin.id, removing == plugin.id, actions.busy != null,
                toggleOpen = { open = if (open == plugin.id) null else plugin.id },
                approve = { act(plugin.id, tr(Res.string.admin_plugin_allowed, plugin.name)) { client.approvePlugin(plugin) } },
                setOn = { on -> act(plugin.id) { client.setPluginEnabled(plugin.id, on) } },
                save = { values -> act(plugin.id, tr(Res.string.admin_settings_saved)) { client.configurePlugin(plugin.id, values) } },
                remove = {
                    if (removing != plugin.id) removing = plugin.id
                    else { removing = null; act(plugin.id, tr(Res.string.admin_plugin_removed, plugin.name)) { client.removePlugin(plugin.id) } }
                },
                removeAll = { removing = null; act(plugin.id, tr(Res.string.admin_plugin_removed_with_data, plugin.name)) { client.removePlugin(plugin.id, deleteData = true) } },
                keep = { removing = null },
            )
        }
    }
    WpText(stringResource(Res.string.admin_plugins_note), 13f, c.text3, Modifier.padding(top = 16.dp))
    PluginRegistries(model) { plugins.reload(); overview.reload() }
}

/**
 * Registries the owner trusts (#95): each is a static index at an https address, and the public keys whose signatures
 * WordPerch accepts for its packages. Browsing one shows each package's publisher, signature, fit and permissions;
 * installing approves exactly those permissions.
 */
@Composable
private fun PluginRegistries(model: AppModel, changed: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    val registries = rememberLive(client) { client.pluginRegistries() }
    val actions = rememberActions()
    var open by remember { mutableStateOf<String?>(null) }
    var adding by remember { mutableStateOf(false) }
    val label = rememberTextFieldState()
    val url = rememberTextFieldState()
    val key = rememberTextFieldState()
    SectionLabel(stringResource(Res.string.admin_registries), Modifier.padding(top = 32.dp))
    WpText(stringResource(Res.string.admin_registries_intro), 14f, c.text2, Modifier.padding(bottom = 12.dp), lineHeight = 20f / 14f)
    val list = registries.value
    if (list == null) { Pending(registries.problem, registries.reload); return }
    Note(actions.message)
    Column(Modifier.fillMaxWidth().padding(top = if (actions.message != null) 14.dp else 0.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        for (registry in list.registries) RegistryCard(model, registry, open == registry.id, actions.busy != null,
            toggle = { open = if (open == registry.id) null else registry.id },
            remove = { actions.run("remove-${registry.id}", tr(Res.string.admin_registry_removed, registry.label)) {
                try { client.removePluginRegistry(registry.id) } finally { registries.reload() }
            } },
            installed = changed,
        )
        if (adding) Panel {
            WpField(label, stringResource(Res.string.admin_registry_name), Modifier.fillMaxWidth(), icon = null)
            WpField(url, stringResource(Res.string.admin_registry_url), Modifier.fillMaxWidth(), icon = null)
            WpField(key, stringResource(Res.string.admin_registry_key), Modifier.fillMaxWidth(), icon = null)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton(stringResource(Res.string.common_cancel), { adding = false }, kind = ButtonKind.SECONDARY, compact = true)
                WpButton(stringResource(if (actions.busy == "add") Res.string.admin_adding else Res.string.admin_add_registry), {
                    actions.run("add", tr(Res.string.admin_registry_added)) {
                        client.addPluginRegistry(label.text.toString(), url.text.toString(), listOf(key.text.toString().trim()))
                        adding = false
                        for (field in listOf(label, url, key)) field.edit { replace(0, length, "") }
                        registries.reload()
                    }
                }, compact = true, enabled = actions.busy == null)
            }
        } else WpButton(stringResource(Res.string.admin_add_a_registry), { adding = true }, kind = ButtonKind.SECONDARY, icon = WpIcons.plus, compact = true)
    }
}

@Composable
private fun RegistryCard(model: AppModel, registry: PluginRegistry, open: Boolean, busy: Boolean, toggle: () -> Unit, remove: () -> Unit, installed: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.fill2).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(registry.label, 17f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(registry.url, 13f, c.text3, maxLines = 1)
                WpText(pluralStringResource(Res.plurals.admin_trusted_keys, registry.keys.size, registry.keys.joinToString { it.id }), 13f, c.text3, maxLines = 1)
            }
            WpButton(stringResource(if (open) Res.string.common_close else Res.string.admin_browse), toggle, kind = ButtonKind.SECONDARY, compact = true)
            val i = rememberInteraction()
            val removeLabel = stringResource(Res.string.admin_remove_named, registry.label)
            Box(Modifier.size(36.dp).clip(CircleShape).semantics { contentDescription = removeLabel }.wpTap(i, remove, enabled = !busy)
                .background(c.control), contentAlignment = Alignment.Center) { WpIconView(WpIcons.trash2, 16f, c.text1) }
        }
        if (open) {
            val listing = rememberLive(client, registry.id) { client.pluginRegistryListing(registry.id) }
            val actions = rememberActions()
            val entries = listing.value
            if (entries == null) Pending(listing.problem, listing.reload)
            else {
                Note(actions.message)
                if (entries.plugins.isEmpty()) WpText(stringResource(Res.string.admin_registry_empty), 14f, c.text3)
                entries.plugins.forEach { entry ->
                    RegistryEntryRow(entry, actions.busy != null) {
                        actions.run(entry.id, tr(Res.string.admin_registry_installed, entry.name, entry.version)) {
                            try { client.installFromRegistry(registry.id, entry) } finally { listing.reload(); installed() }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun RegistryEntryRow(entry: PluginRegistryEntry, busy: Boolean, install: () -> Unit) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(c.control).padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(entry.name, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                val have = entry.installed?.takeIf { it != entry.version }
                val signedBy = entry.signedBy
                WpText(when {
                    have == null && signedBy == null -> stringResource(Res.string.admin_entry_from, entry.version, entry.publisher)
                    have == null -> stringResource(Res.string.admin_entry_from_signed, entry.version, entry.publisher, signedBy.orEmpty())
                    signedBy == null -> stringResource(Res.string.admin_entry_update_from, entry.version, have, entry.publisher)
                    else -> stringResource(Res.string.admin_entry_update_from_signed, entry.version, have, entry.publisher, signedBy)
                }, 13f, c.text3, maxLines = 4, lineHeight = 18f / 13f)
            }
            when (entry.action) {
                "install" -> WpButton(stringResource(Res.string.admin_allow_install), install, compact = true, enabled = !busy)
                "update" -> WpButton(stringResource(if (entry.newPermissions.isEmpty()) Res.string.admin_update else Res.string.admin_allow_update), install,
                    compact = true, enabled = !busy)
                "installed" -> WpText(stringResource(Res.string.admin_installed), 14f, c.text2)
                else -> Unit
            }
        }
        if (entry.description.isNotBlank()) WpText(entry.description, 14f, c.text2, lineHeight = 20f / 14f)
        entry.problem?.let { WpText(it, 14f, c.error, lineHeight = 20f / 14f) }
        if (entry.permissions.isEmpty()) WpText(stringResource(Res.string.admin_plugin_no_access), 14f, c.text3)
        else entry.permissions.forEach { p ->
            val new = p in entry.newPermissions
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                WpIconView(if (new) WpIcons.circleAlert else WpIcons.check, 14f, if (new) c.text1 else c.text3)
                WpText(if (new) stringResource(Res.string.admin_permission_new, describe(p)) else describe(p), 14f, if (new) c.text1 else c.text2,
                    weight = if (new) FontWeight.SemiBold else FontWeight.Normal)
            }
        }
    }
}

@Composable
private fun PluginCard(
    plugin: AdminPlugin, open: Boolean, removing: Boolean, busy: Boolean,
    toggleOpen: () -> Unit, approve: () -> Unit, setOn: (Boolean) -> Unit, save: (Map<String, String>) -> Unit, remove: () -> Unit,
    removeAll: () -> Unit, keep: () -> Unit,
) {
    val c = wp.colors
    val waiting = plugin.status == "AWAITING_APPROVAL"
    val on = plugin.status != "DISABLED"
    val runnable = plugin.status != "INVALID" && !waiting
    val broken = plugin.status == "FAILED" || plugin.status == "INVALID"
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.fill2).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(42.dp).clip(RoundedCornerShape(10.dp)).background(c.control), contentAlignment = Alignment.Center) {
                WpIconView(WpIcons.puzzle, 20f, c.text1)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    WpText(plugin.name, 17f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                    WpText(listOf(plugin.version, plugin.author).filter { it.isNotBlank() }.joinToString(", "), 13f, c.text3, maxLines = 1)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Dot(when { broken -> c.error; plugin.status == "ACTIVE" -> c.text1; else -> c.text3 })
                    val status = pluginStatus[plugin.status]?.let { stringResource(it) } ?: plugin.status
                    WpText(plugin.problem?.let { stringResource(Res.string.admin_plugin_status_problem, status, it) }
                        ?: stringResource(Res.string.admin_plugin_status, status), 14f, if (broken) c.error else c.text3, maxLines = 2)
                }
            }
            if (waiting) {
                WpButton(stringResource(Res.string.admin_deny), remove, kind = ButtonKind.SECONDARY, compact = true, enabled = !busy)
                WpButton(stringResource(Res.string.admin_allow_turn_on), approve, compact = true, enabled = !busy)
            } else {
                WpButton(stringResource(if (open) Res.string.common_close else if (plugin.settings.isNotEmpty()) Res.string.admin_plugin_settings
                    else Res.string.admin_plugin_details), toggleOpen, kind = ButtonKind.SECONDARY, compact = true)
                if (runnable) WpButton(stringResource(if (on) Res.string.admin_turn_off else Res.string.admin_turn_on), { setOn(!on) },
                    kind = ButtonKind.SECONDARY, compact = true, enabled = !busy)
                val i = rememberInteraction()
                val removeLabel = stringResource(Res.string.admin_remove_named, plugin.name)
                Box(Modifier.size(36.dp).clip(CircleShape).semantics { contentDescription = removeLabel }.wpTap(i, remove, enabled = !busy)
                    .background(c.control), contentAlignment = Alignment.Center) { WpIconView(WpIcons.trash2, 16f, c.text1) }
            }
        }
        if (waiting || open) {
            Column(Modifier.padding(start = 56.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (plugin.description.isNotBlank()) WpText(plugin.description, 14f, c.text2, lineHeight = 20f / 14f)
                if (plugin.permissions.isNotEmpty()) {
                    WpText(stringResource(if (waiting) Res.string.admin_plugin_asks_to else Res.string.admin_plugin_may), 13f, c.text2, weight = FontWeight.SemiBold)
                    plugin.permissions.forEach { p ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                            WpIconView(if (waiting) WpIcons.circleAlert else WpIcons.check, 14f, c.text3)
                            WpText(describe(p), 14f, c.text2)
                        }
                    }
                } else WpText(stringResource(Res.string.admin_plugin_no_access), 14f, c.text3)
                if (open && plugin.settings.isNotEmpty()) PluginSettings(plugin, busy, save)
            }
        }
        if (removing) {
            Row(Modifier.fillMaxWidth().padding(start = 56.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText(stringResource(if (waiting) Res.string.admin_plugin_deny_confirm else Res.string.admin_plugin_remove_confirm, plugin.name),
                    14f, c.text1, Modifier.weight(1f))
                WpButton(stringResource(Res.string.admin_keep_it), keep, kind = ButtonKind.SECONDARY, compact = true)
                if (!waiting) WpButton(stringResource(Res.string.admin_remove_delete_data), removeAll, kind = ButtonKind.SECONDARY, compact = true, enabled = !busy)
                WpButton(stringResource(if (waiting) Res.string.admin_deny_remove else Res.string.common_remove), if (waiting) removeAll else remove,
                    compact = true, enabled = !busy)
            }
        }
    }
}

@Composable
private fun PluginSettings(plugin: AdminPlugin, busy: Boolean, save: (Map<String, String>) -> Unit) {
    val c = wp.colors
    val texts = remember(plugin.id) {
        plugin.settings.filter { it.spec.type != "BOOLEAN" }.associate { it.spec.key to TextFieldState(if (it.spec.type == "SECRET") "" else it.value.orEmpty()) }
    }
    val flags = remember(plugin.id) {
        mutableStateOf(plugin.settings.filter { it.spec.type == "BOOLEAN" }.associate { it.spec.key to (it.value == "true") })
    }
    Column(Modifier.fillMaxWidth().padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        WpText(stringResource(Res.string.admin_plugin_settings), 13f, c.text2, weight = FontWeight.SemiBold)
        plugin.settings.forEach { setting ->
            val spec = setting.spec
            if (spec.type == "BOOLEAN") {
                val value = flags.value[spec.key] == true
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        WpText(spec.label, 15f, c.text1, weight = FontWeight.Medium)
                        if (spec.help.isNotBlank()) WpText(spec.help, 13f, c.text3)
                    }
                    Toggle(value, spec.label) { flags.value = flags.value + (spec.key to it) }
                }
            } else {
                val state = texts.getValue(spec.key)
                LabelledField(if (spec.required && !setting.isSet) stringResource(Res.string.admin_setting_required, spec.label) else spec.label, state,
                    if (spec.type == "SECRET" && setting.isSet) stringResource(Res.string.admin_secret_saved) else "", secret = spec.type == "SECRET",
                    help = spec.help.ifBlank { null })
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            WpButton(stringResource(Res.string.admin_save_settings), {
                val values = texts.mapValues { it.value.text.toString() }.filterValues { it.isNotEmpty() } + flags.value.mapValues { it.value.toString() }
                save(values)
            }, kind = ButtonKind.SECONDARY, enabled = !busy)
        }
    }
}

/* Feedback. */

private val feedbackKinds = mapOf("idea" to Res.string.admin_feedback_idea, "problem" to Res.string.admin_feedback_problem, "book" to Res.string.admin_feedback_book)

/** What readers sent from Settings, newest unread first. Nothing leaves the server. */
@Composable
private fun FeedbackPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val feedback = rememberLive(client) { client.adminFeedback() }
    val actions = rememberActions()
    val items = feedback.value?.items
    PageHeader(stringResource(Res.string.admin_place_feedback), items?.let { list ->
        stringResource(Res.string.admin_feedback_subtitle, list.count { it.state == "new" })
    })
    if (items == null) { Pending(feedback.problem, feedback.reload); return }
    fun mark(item: FeedbackItem, state: String) = actions.run(item.id) {
        try { client.markFeedback(item.id, state) } finally { feedback.reload() }
    }
    if (items.isNotEmpty()) TableHead(stringResource(Res.string.admin_column_reader) to 1.2f, stringResource(Res.string.admin_column_kind) to 1f,
        stringResource(Res.string.admin_column_message) to 3f, stringResource(Res.string.admin_column_status) to 1.8f)
    if (items.isEmpty()) TableRow { WpText(stringResource(Res.string.admin_feedback_empty), 15f, c.text3) }
    items.forEach { item ->
        TableRow {
            Column(Modifier.weight(1.2f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(item.reader, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(dateOf(item.createdAt), 13f, c.text3)
            }
            WpText((feedbackKinds[item.kind]?.let { stringResource(it) } ?: item.kind) + (item.bookTitle?.let { ": $it" } ?: ""), 14f, c.text2, Modifier.weight(1f), maxLines = 2)
            Column(Modifier.weight(3f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(item.body, 15f, c.text1, lineHeight = 21f / 15f)
                item.diagnostics?.let { WpText(it, 13f, c.text3) }
                item.reply?.let { r ->
                    WpText(item.replyUpTo?.let { stringResource(Res.string.admin_feedback_replied_held, it, r) }
                        ?: stringResource(Res.string.admin_feedback_replied, r), 13f, c.text2, lineHeight = 18f / 13f)
                }
                FeedbackReplyBox(item, enabled = actions.busy == null) { body, upTo ->
                    actions.run(item.id + "-reply") { try { client.replyFeedback(item.id, body, upTo) } finally { feedback.reload() } }
                }
            }
            Row(Modifier.weight(1.8f), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Dot(when (item.state) { "new" -> c.text1; else -> c.text4 })
                WpText(stringResource(when (item.state) {
                    "new" -> Res.string.admin_feedback_new
                    "read" -> Res.string.admin_feedback_read
                    else -> Res.string.admin_feedback_done
                }), 14f, c.text2)
                Spacer(Modifier.weight(1f))
                val free = actions.busy == null
                if (item.state == "new") WpButton(stringResource(Res.string.admin_feedback_mark_read), { mark(item, "read") }, kind = ButtonKind.SECONDARY,
                    compact = true, enabled = free)
                if (item.state != "done") WpButton(stringResource(Res.string.admin_feedback_mark_done), { mark(item, "done") }, kind = ButtonKind.SECONDARY,
                    compact = true, enabled = free)
                else WpButton(stringResource(Res.string.admin_feedback_reopen), { mark(item, "new") }, kind = ButtonKind.DIMMED, compact = true, enabled = free)
            }
        }
    }
    Note(actions.message)
}

/**
 * The admin's answer to one reader. About a book, it can say how far into the book it talks about,
 * so it waits in the reader's Inbox until they get there.
 */
@Composable
private fun FeedbackReplyBox(item: FeedbackItem, enabled: Boolean, send: (String, Int?) -> Unit) {
    val c = wp.colors
    var open by remember(item.id) { mutableStateOf(false) }
    if (!open) {
        WpButton(stringResource(if (item.reply == null) Res.string.admin_reply else Res.string.admin_reply_again), { open = true }, kind = ButtonKind.DIMMED, compact = true, enabled = enabled)
        return
    }
    val words = androidx.compose.foundation.text.input.rememberTextFieldState()
    val chapter = androidx.compose.foundation.text.input.rememberTextFieldState()
    Column(Modifier.fillMaxWidth().padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        wordperch.ui.kit.WpField(words, stringResource(Res.string.admin_reply_placeholder, item.reader), Modifier.fillMaxWidth(), icon = null, lines = 3,
            autoFocus = true)
        if (item.bookId != null) {
            wordperch.ui.kit.WpField(chapter, stringResource(Res.string.admin_reply_chapter), Modifier.width(260.dp), icon = null)
            WpText(stringResource(Res.string.admin_reply_chapter_note), 13f, c.text3)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val body = words.text.toString().trim()
            val upTo = chapter.text.toString().trim().toIntOrNull()?.takeIf { it in 1..999 }
            WpButton(stringResource(Res.string.admin_send_reply), { send(body, upTo); open = false }, compact = true, enabled = enabled && body.isNotEmpty())
            WpButton(stringResource(Res.string.common_cancel), { open = false }, kind = ButtonKind.SECONDARY, compact = true)
        }
    }
}

/* Jobs (#150). */

@Composable
private fun JobsPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val jobs = rememberLive(client) { client.adminServerJobs() }
    val actions = rememberActions()
    // The list follows the server while the page is open; the work itself carries on without it.
    LaunchedEffect(client) {
        while (true) {
            kotlinx.coroutines.delay(3_000)
            jobs.reload()
        }
    }
    val list = jobs.value
    val backingUp = list?.any { it.kind == "backup" && jobOpen(it) } == true
    PageHeader(stringResource(Res.string.admin_place_jobs), stringResource(Res.string.admin_jobs_subtitle)) {
        WpButton(stringResource(if (backingUp) Res.string.admin_backup_queued else Res.string.admin_back_up_now), {
            actions.run("backup", tr(Res.string.admin_backup_queued_note)) {
                try { client.startBackup() } finally { jobs.reload() }
            }
        }, kind = ButtonKind.SECONDARY, icon = WpIcons.download, enabled = actions.busy == null && list != null && !backingUp)
    }
    if (list == null) { Pending(jobs.problem, jobs.reload); return }
    val act: (ServerJob, String) -> Unit = { job, action ->
        actions.run(job.id + action) { try { client.controlJob(job.id, action) } finally { jobs.reload() } }
    }
    val failed = list.filter { it.state == "failed" }
    val open = list.filter(::jobOpen)
    val finished = list.filter { it.state == "done" || it.state == "cancelled" }
    Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
        if (failed.isNotEmpty()) JobSection(stringResource(Res.string.admin_jobs_attention), failed, actions.busy == null, act)
        JobSection(stringResource(Res.string.admin_jobs_open), open, actions.busy == null, act,
            empty = stringResource(Res.string.admin_jobs_open_empty))
        if (finished.isNotEmpty()) JobSection(stringResource(Res.string.admin_jobs_finished), finished, actions.busy == null, act)
    }
    Note(actions.message)
}

@Composable
private fun JobSection(label: String, jobs: List<ServerJob>, enabled: Boolean, act: (ServerJob, String) -> Unit, empty: String? = null) {
    val c = wp.colors
    Column {
        SectionLabel(label)
        if (jobs.isEmpty()) {
            empty?.let { WpText(it, 15f, c.text3, lineHeight = 21f / 15f) }
            return@Column
        }
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2)) {
            jobs.forEachIndexed { i, job ->
                if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(c.hairline))
                key(job.id) { JobRow(job, enabled, act) }
            }
        }
    }
}

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun JobRow(job: ServerJob, enabled: Boolean, act: (ServerJob, String) -> Unit) {
    val c = wp.colors
    val failed = job.state == "failed"
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(job.title, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
                val finishedAt = job.finishedAt
                val line = listOfNotNull(job.reader?.let { stringResource(Res.string.admin_job_for, it) }, when {
                    finishedAt != null && !jobOpen(job) -> stringResource(Res.string.admin_job_state_at, jobState(job), dateOf(finishedAt))
                    job.state == "queued" -> stringResource(Res.string.admin_job_queued_at, dateOf(job.createdAt))
                    else -> null
                }).joinToString(" · ")
                if (line.isNotEmpty()) WpText(line, 13f, c.text3, maxLines = 1)
            }
            Row(Modifier.padding(top = 3.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Dot(when (job.state) { "running" -> c.position; "failed" -> c.error; "queued" -> c.text2; else -> c.text4 })
                WpText(jobState(job), 14f, if (failed) c.error else c.text2)
            }
        }
        if (jobOpen(job)) jobFraction(job)?.let { fraction ->
            val done = stringResource(Res.string.admin_job_percent_done, number((fraction * 100).toInt()))
            Box(Modifier.fillMaxWidth().height(4.dp).clip(CircleShape).background(c.control)
                .semantics { contentDescription = done }) {
                Box(Modifier.fillMaxWidth(fraction).height(4.dp).clip(CircleShape).background(if (job.state == "running") c.position else c.text3))
            }
        }
        if (jobOpen(job)) jobProgress(job)?.let { WpText(it, 13f, c.text2) }
        if (failed) job.advice?.let { WpText(it, 14f, c.text1, lineHeight = 20f / 14f) }
        if (job.actions.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            job.actions.forEach { action ->
                WpButton(jobActionLabel(action, job), { act(job, action) },
                    kind = if (action == "resume") ButtonKind.SECONDARY else ButtonKind.DIMMED, compact = true, enabled = enabled)
            }
        }
    }
}

/* API keys (#149). */

/** How long a new key lasts, in days; null never runs out. */
private val keyLifetimes = listOf<Pair<StringResource, Int?>>(Res.string.admin_key_30_days to 30, Res.string.admin_key_90_days to 90,
    Res.string.admin_key_1_year to 365, Res.string.admin_key_no_expiry to null)

/**
 * The owner's API keys: each carries the admin scope, so a script can read the overview, readers and jobs, start a
 * backup and change the everyday settings. It can't run setup, make keys or act as a reader. The secret shows once.
 */
@Composable
private fun ApiKeysPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val keys = rememberLive(client) { client.adminApiKeys() }
    val actions = rememberActions()
    var made by remember { mutableStateOf<wordperch.client.ApiKeyCreated?>(null) }
    var lifetime by remember { mutableStateOf<Int?>(90) }
    val label = androidx.compose.foundation.text.input.rememberTextFieldState()
    PageHeader(stringResource(Res.string.admin_place_api_keys), stringResource(Res.string.admin_api_keys_subtitle))
    Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
        made?.let { created ->
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpText(stringResource(Res.string.admin_key_for, created.key.label), 16f, c.text1, weight = FontWeight.SemiBold)
                WpText(stringResource(Res.string.admin_key_shown_once), 14f, c.text2, lineHeight = 20f / 14f)
                WpText(created.secret, 14f, c.text1, maxLines = 2)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpButton(stringResource(Res.string.admin_copy_key), { model.platform.share(created.secret) }, kind = ButtonKind.SECONDARY, compact = true)
                    WpButton(stringResource(Res.string.common_done), { made = null }, kind = ButtonKind.DIMMED, compact = true)
                }
            }
        }
        Column {
            SectionLabel(stringResource(Res.string.admin_make_a_key))
            Column(Modifier.padding(horizontal = 4.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                wordperch.ui.kit.WpField(label, stringResource(Res.string.admin_key_name_placeholder), Modifier.width(360.dp), icon = null)
                Row(Modifier.horizontalScroll(androidx.compose.foundation.rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((name, days) in keyLifetimes) wordperch.ui.kit.WpChip(stringResource(name), days == lifetime, { lifetime = days })
                }
                WpButton(stringResource(Res.string.admin_make_key), {
                    val name = label.text.toString().trim().ifEmpty { tr(Res.string.admin_key_default_name) }.take(60)
                    actions.run("make") {
                        try {
                            made = client.createAdminApiKey(wordperch.client.ApiKeyInput(name, listOf("admin"), expiresInDays = lifetime))
                            label.edit { replace(0, length, "") }
                        } finally { keys.reload() }
                    }
                }, kind = ButtonKind.SECONDARY, icon = WpIcons.lock, enabled = actions.busy == null)
                Note(actions.message)
            }
        }
        val list = keys.value?.keys
        if (list == null) Pending(keys.problem, keys.reload)
        else {
            val live = list.filter { it.revokedAt == null && !it.expired }
            Column {
                SectionLabel(stringResource(Res.string.admin_your_keys))
                if (live.isEmpty()) WpText(stringResource(Res.string.admin_keys_empty), 15f, c.text3, lineHeight = 21f / 15f)
                else Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2)) {
                    live.forEachIndexed { i, item ->
                        if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(c.hairline))
                        key(item.id) {
                            ApiKeyRow(item) {
                                actions.run("revoke" + item.id, tr(Res.string.admin_key_revoked_note, item.label)) { try { client.revokeAdminApiKey(item.id) } finally { keys.reload() } }
                            }
                        }
                    }
                }
            }
            val ended = list.filter { it.revokedAt != null || it.expired }
            if (ended.isNotEmpty()) Column {
                SectionLabel(stringResource(Res.string.admin_keys_ended))
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2)) {
                    ended.forEachIndexed { i, item ->
                        if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(c.hairline))
                        key(item.id) { ApiKeyRow(item, null) }
                    }
                }
            }
        }
    }
}

@Composable
private fun ApiKeyRow(key: wordperch.client.ApiKey, revoke: (() -> Unit)?) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(key.label, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(apiKeyLine(key) { dateOf(it) }, 13f, c.text3, maxLines = 2)
            }
            revoke?.let { WpButton(stringResource(Res.string.admin_revoke), it, kind = ButtonKind.DIMMED, compact = true) }
        }
        for (use in key.recent.take(3)) WpText("${use.method} ${use.path} · ${use.status} · ${dateOf(use.at)}", 13f,
            if (use.status >= 400) c.error else c.text2, maxLines = 1)
    }
}

/* Settings. */

/**
 * How much the server keeps of prepared books, so readers go on reading while Kavita is down (#93). Least recently
 * read go first beyond it, never a book a reader is in the middle of.
 */
@Composable
private fun OfflineCopies(client: wordperch.client.WordPerchClient, settings: Live<ServerSettings>) {
    val c = wp.colors
    val actions = rememberActions()
    var chosen by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { chosen = it.offlineCacheGb ?: 5 } }
    Column {
        SectionLabel(stringResource(Res.string.admin_while_kavita_down))
        val gb = chosen
        if (gb == null) Pending(settings.problem, settings.reload)
        else Column(Modifier.padding(horizontal = 4.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            WpText(stringResource(Res.string.admin_offline_copies), 15f, c.text1, weight = FontWeight.Medium)
            val used = settings.value?.offlineCacheUsed ?: 0L
            WpText(stringResource(Res.string.admin_offline_note, gbLabel(used), gb), 13f, c.text3, lineHeight = 18f / 13f)
            Row(Modifier.horizontalScroll(androidx.compose.foundation.rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (size in listOf(1, 2, 5, 10, 20, 50, 100)) wordperch.ui.kit.WpChip(stringResource(Res.string.admin_offline_limit, size), size == gb, {
                    if (size == gb || actions.busy != null) return@WpChip
                    chosen = size
                    actions.run("offline") {
                        try {
                            chosen = client.changeServerSettings(ServerSettings(offlineCacheGb = size)).offlineCacheGb ?: size
                            settings.reload()
                        } catch (e: Throwable) {
                            chosen = gb
                            throw e
                        }
                    }
                })
            }
            Note(actions.message)
        }
    }
}

/** "1.4 GB", "320 MB". */
@Composable
private fun gbLabel(bytes: Long): String {
    val locale = LocalUiLocale.current
    if (bytes < 1_000_000_000) return stringResource(Res.string.admin_size_mb, locale.number(bytes / 1_000_000))
    val tenths = bytes / 100_000_000
    return stringResource(Res.string.admin_size_gb, if (tenths % 10 == 0L) locale.number(tenths / 10) else locale.decimal(tenths / 10.0))
}

/**
 * The open questions the owner reviews before readers may connect their own Claude plan (#155), from
 * `providers.md#claude-subscription`. WordPerch can't answer them for the owner.
 */
internal val claudeReaderQuestions: List<String> get() = listOf(
    Res.string.admin_claude_question_terms, Res.string.admin_claude_question_code, Res.string.admin_claude_question_plan,
    Res.string.admin_claude_question_use, Res.string.admin_claude_question_trust,
).map { tr(it) }

/**
 * AI and X-Ray → Readers' own Claude plans (#155): off until the owner turns it on, and only after confirming the open
 * questions. Turning it off hides Claude everywhere and stops its tasks; readers' sign-ins stay until they sign out.
 */
@Composable
private fun ClaudeReaders(client: WordPerchClient) {
    val c = wp.colors
    val settings = rememberLive(client) { client.serverSettings() }
    val actions = rememberActions()
    var on by remember { mutableStateOf<Boolean?>(null) }
    var confirming by remember { mutableStateOf(false) }
    LaunchedEffect(settings.value) { settings.value?.let { on = it.claudeReaders ?: false } }
    fun set(next: Boolean) = actions.run("claude") {
        on = client.changeServerSettings(ServerSettings(claudeReaders = next)).claudeReaders ?: next
        confirming = false
        settings.reload()
    }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SectionLabel(stringResource(Res.string.admin_claude_readers))
        val now = on
        if (now == null) { Pending(settings.problem, settings.reload); return@Column }
        val offered = settings.value?.claudeOffered == true
        val state = stringResource(if (now) Res.string.common_on else Res.string.common_off)
        Row(Modifier.fillMaxWidth().semantics { stateDescription = state },
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(stringResource(Res.string.admin_claude_readers_switch), 15f, c.text1, weight = FontWeight.Medium)
                WpText(stringResource(when {
                    !offered -> Res.string.admin_claude_not_offered
                    now -> Res.string.admin_claude_readers_on
                    else -> Res.string.admin_claude_readers_off
                }), 13f, c.text3, lineHeight = 18f / 13f)
            }
            Toggle(now || confirming, stringResource(Res.string.admin_claude_readers_switch), actions.busy == null && (offered || now)) { next ->
                when {
                    !next -> { confirming = false; if (now) set(false) }
                    else -> confirming = true
                }
            }
        }
        // The open questions are always in view, so the owner sees what they agreed to.
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (question in claudeReaderQuestions) WpText("· $question", 13f, c.text2, lineHeight = 18f / 13f)
        }
        if (confirming && !now) androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpButton(stringResource(Res.string.admin_claude_confirm), { set(true) },
                enabled = actions.busy == null)
            WpButton(stringResource(Res.string.admin_not_now), { confirming = false }, kind = ButtonKind.SECONDARY)
        }
        Note(actions.message)
    }
}

/**
 * AI → OpenCode for readers (#207): whether readers may connect OpenCode, which runs their requests with a service they
 * connect, their own OpenRouter key first, and the free model those keys use while Free models only is on. Off on a
 * fresh server.
 */
@Composable
private fun OpenCodeReaders(client: WordPerchClient, open: (String) -> Unit) {
    val c = wp.colors
    val settings = rememberLive(client) { client.serverSettings() }
    val actions = rememberActions()
    val saved = settings.value?.readerOpenCode
    var on by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { on = it.readerOpenCode?.on ?: false } }
    val freeModel = rememberTextFieldState()
    LaunchedEffect(saved) { saved?.let { freeModel.edit { replace(0, length, it.freeModel.orEmpty()) } } }
    var problem by remember { mutableStateOf<String?>(null) }
    // The switch changes only itself; Save keeps the free model.
    fun change(next: Boolean?) {
        val change = if (next != null) ReaderOpenCode(on = next) else ReaderOpenCode(freeModel = freeModel.text.toString().trim())
        problem = null
        val before = on
        if (next != null) on = next
        actions.run("opencode", if (next == null) tr(Res.string.admin_saved) else null) {
            try {
                on = client.changeServerSettings(ServerSettings(readerOpenCode = change)).readerOpenCode?.on ?: next
                settings.reload()
            } catch (e: Throwable) {
                on = before
                if ((e as? ApiException)?.code == "invalid_settings") {
                    problem = tr(Res.string.admin_opencode_invalid_model)
                    return@run
                }
                throw e
            }
        }
    }
    Column {
        SectionLabel(stringResource(Res.string.admin_opencode_readers))
        val now = on
        if (now == null || saved == null) { Pending(settings.problem, settings.reload); return@Column }
        val fixed = saved.fixed == true
        val i = rememberInteraction()
        val rule = c.hairline
        val state = stringResource(if (now) Res.string.common_on else Res.string.common_off)
        Row(
            Modifier.fillMaxWidth().semantics { stateDescription = state }
                .wpTap(i, { change(!now) }, role = Role.Switch, enabled = actions.busy == null && !fixed)
                .drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
                .padding(horizontal = 4.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(stringResource(Res.string.admin_opencode_switch), 15f, c.text1, weight = FontWeight.Medium)
                WpText(stringResource(Res.string.admin_opencode_note), 13f, c.text3, lineHeight = 18f / 13f)
            }
            WpSwitch(now)
        }
        if (fixed) {
            Spacer(Modifier.height(10.dp))
            WpText(saved.freeModel?.let { stringResource(Res.string.admin_opencode_fixed_model, it) } ?: stringResource(Res.string.admin_opencode_fixed),
                13f, c.text3)
        } else {
            Spacer(Modifier.height(10.dp))
            WpText(FREE_TRADE_OFF, 13f, c.text2, Modifier.fillMaxWidth(), lineHeight = 18f / 13f)
            Spacer(Modifier.height(16.dp))
            WpText(stringResource(Res.string.admin_free_model), 14f, c.text2, weight = FontWeight.Medium)
            Spacer(Modifier.height(4.dp))
            WpText(stringResource(Res.string.admin_free_model_help), 13f, c.text3, lineHeight = 18f / 13f)
            Spacer(Modifier.height(10.dp))
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpField(freeModel, stringResource(Res.string.admin_free_model_placeholder), Modifier.fillMaxWidth(), icon = null)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(if (actions.busy == "opencode") Res.string.common_saving else Res.string.common_save), { change(null) },
                        enabled = actions.busy == null && freeModel.text.isNotBlank())
                    WpButton(stringResource(Res.string.admin_find_free_models), { open(FREE_MODELS_PAGE) }, kind = ButtonKind.SECONDARY, icon = WpIcons.externalLink)
                }
            }
        }
        problem?.let { Spacer(Modifier.height(8.dp)); WpText(it, 13f, c.error, Modifier.fillMaxWidth()) }
        Note(actions.message)
    }
}

/** What free models cost a reader instead of money (#207), said in Admin and on every reader's key. */
internal val FREE_TRADE_OFF: String get() = tr(Res.string.admin_free_trade_off)
/** OpenRouter's catalog, showing only models that cost nothing. */
internal const val FREE_MODELS_PAGE = "https://openrouter.ai/models?max_price=0"

/** Settings → Lending (#100): whether readers may lend books to each other. Turning it off ends every loan. */
@Composable
private fun Lending(client: WordPerchClient, settings: Live<ServerSettings>) {
    val c = wp.colors
    val actions = rememberActions()
    var on by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { on = it.lending ?: true } }
    Column {
        SectionLabel(stringResource(Res.string.admin_lending))
        val now = on
        if (now == null) { Pending(settings.problem, settings.reload); return@Column }
        val i = rememberInteraction()
        val rule = c.hairline
        val state = stringResource(if (now) Res.string.common_on else Res.string.common_off)
        Row(
            Modifier.fillMaxWidth().semantics { stateDescription = state }
                .wpTap(i, {
                    val next = !now
                    on = next
                    actions.run("lending") {
                        try {
                            on = client.changeServerSettings(ServerSettings(lending = next)).lending ?: next
                            settings.reload()
                        } catch (e: Throwable) {
                            on = now
                            throw e
                        }
                    }
                }, role = Role.Switch, enabled = actions.busy == null)
                .drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
                .padding(horizontal = 4.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(stringResource(Res.string.admin_lending_toggle), 15f, c.text1, weight = FontWeight.Medium)
                WpText(stringResource(Res.string.admin_lending_note), 13f, c.text3, lineHeight = 18f / 13f)
            }
            WpSwitch(now)
        }
        Note(actions.message)
    }
}

/**
 * AI and X-Ray → The operator's ChatGPT plan through Codex (#170): off until the owner turns it on. Turning it on
 * from this browser makes the reader signed in here the operator, the only one who can use it; the terms points
 * stay in view beside it. Turning it off stops the route at once.
 */
@Composable
private fun CodexOperator(client: WordPerchClient) {
    val c = wp.colors
    val settings = rememberLive(client) { client.serverSettings() }
    val actions = rememberActions()
    var on by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { on = it.codexOperator ?: false } }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SectionLabel(stringResource(Res.string.admin_codex_operator))
        val now = on
        if (now == null) { Pending(settings.problem, settings.reload); return@Column }
        val offered = settings.value?.codexOffered == true
        val state = stringResource(if (now) Res.string.common_on else Res.string.common_off)
        val switch = stringResource(Res.string.admin_codex_switch)
        Row(Modifier.fillMaxWidth().semantics { stateDescription = state },
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(switch, 15f, c.text1, weight = FontWeight.Medium)
                WpText(when {
                    !offered -> stringResource(Res.string.admin_codex_not_offered)
                    now -> settings.value?.codexOperatorName?.let { stringResource(Res.string.admin_codex_on, it) }
                        ?: stringResource(Res.string.admin_codex_on_you)
                    else -> stringResource(Res.string.admin_codex_off)
                }, 13f, c.text3, lineHeight = 18f / 13f)
            }
            Toggle(now, switch, actions.busy == null && (offered || now)) { next ->
                actions.run("codex") {
                    on = client.changeServerSettings(ServerSettings(codexOperator = next)).codexOperator ?: next
                    settings.reload()
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (point in CODEX_TERMS) WpText("· $point", 13f, c.text2, lineHeight = 18f / 13f)
        }
        // The voice is a separate choice, only ever the operator's, so it needs the plan on first.
        val voice = settings.value?.codexVoice == true
        val voiceState = stringResource(if (voice) Res.string.common_on else Res.string.common_off)
        Row(Modifier.fillMaxWidth().padding(top = 8.dp).semantics { stateDescription = voiceState },
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(CODEX_VOICE_SWITCH, 15f, c.text1, weight = FontWeight.Medium)
                WpText(when {
                    !now -> stringResource(Res.string.admin_codex_voice_needs_plan)
                    voice -> settings.value?.codexOperatorName?.let { stringResource(Res.string.admin_codex_voice_on, it) }
                        ?: stringResource(Res.string.admin_codex_voice_on_you)
                    else -> stringResource(Res.string.admin_codex_voice_off)
                }, 13f, c.text3, lineHeight = 18f / 13f)
            }
            Toggle(voice, CODEX_VOICE_SWITCH, actions.busy == null && (now || voice)) { next ->
                actions.run("codex-voice") {
                    client.changeServerSettings(ServerSettings(codexVoice = next))
                    settings.reload()
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (point in CODEX_VOICE_TERMS) WpText("· $point", 13f, c.text2, lineHeight = 18f / 13f)
        }
        Note(actions.message)
    }
}

internal val CODEX_VOICE_SWITCH: String get() = tr(Res.string.admin_codex_voice_switch)

/** What turning the operator's voice on means, from the record of OpenAI's terms (providers.md, #170). */
internal val CODEX_VOICE_TERMS: List<String> get() = listOf(
    Res.string.admin_codex_voice_term_personal, Res.string.admin_codex_voice_term_microphone, Res.string.admin_codex_voice_term_no_audio,
    Res.string.admin_codex_voice_term_allowance,
).map { tr(it) }

/** What the owner agrees to by turning the Codex route on, from the record of OpenAI's terms (providers.md, #170). */
internal val CODEX_TERMS: List<String> get() = listOf(
    Res.string.admin_codex_term_plan, Res.string.admin_codex_term_only_you, Res.string.admin_codex_term_explain, Res.string.admin_codex_term_vault,
).map { tr(it) }

@Composable
private fun SettingsPage(model: AppModel, overview: Live<AdminOverview>) {
    val c = wp.colors
    val client = model.client ?: return
    val settings = rememberLive(client) { client.serverSettings() }
    val actions = rememberActions()
    var covers by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { covers = it.signInCovers ?: true } }
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    val value = overview.value
    PageHeader(stringResource(Res.string.admin_server_settings), listOfNotNull(host, value?.let { "WordPerch ${it.version}" }).joinToString(", "))
    val wide = !wp.isPhone && wp.device != wordperch.ui.tokens.Device.TABLET
    val left: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier, verticalArrangement = Arrangement.spacedBy(32.dp)) {
            Column {
                SectionLabel(stringResource(Res.string.admin_server))
                ServerNameLine(model, client)
                SettingLine(stringResource(Res.string.admin_address), model.server.orEmpty())
                SettingLine(stringResource(Res.string.admin_version), value?.let { "WordPerch ${it.version}" } ?: "…")
                SettingLine("Kavita", value?.let { it.kavitaOrigin ?: stringResource(Res.string.admin_not_connected) } ?: "…")
            }
            Column {
                SectionLabel(stringResource(Res.string.admin_signing_in))
                val on = covers
                if (on == null) Pending(settings.problem, settings.reload)
                else {
                    val i = rememberInteraction()
                    val rule = c.hairline
                    val state = stringResource(if (on) Res.string.common_on else Res.string.common_off)
                    Row(
                        Modifier.fillMaxWidth().semantics { stateDescription = state }
                            .wpTap(i, {
                                val next = !on
                                covers = next
                                actions.run("covers") {
                                    try {
                                        covers = client.changeServerSettings(ServerSettings(signInCovers = next)).signInCovers ?: next
                                        overview.reload()
                                    } catch (e: Throwable) {
                                        covers = on
                                        throw e
                                    }
                                }
                            }, role = Role.Switch, enabled = actions.busy == null)
                            .drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
                            .padding(horizontal = 4.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText(stringResource(Res.string.admin_covers_toggle), 15f, c.text1, weight = FontWeight.Medium)
                            WpText(value?.let { stringResource(Res.string.admin_covers_note_count, it.signInCovers) } ?: stringResource(Res.string.admin_covers_note),
                                13f, c.text3, lineHeight = 18f / 13f)
                        }
                        WpSwitch(on)
                    }
                    Note(actions.message)
                }
            }
            OfflineCopies(client, settings)
            Lending(client, settings)
        }
    }
    val right: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier) {
            SectionLabel(stringResource(Res.string.admin_owner_access))
            WpText(stringResource(Res.string.admin_recover_note), 14f, c.text3,
                Modifier.padding(bottom = 12.dp), lineHeight = 20f / 14f)
            Command(RECOVER_COMMAND, size = 13f)
        }
    }
    if (wide) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(28.dp)) {
            left(Modifier.weight(1f))
            right(Modifier.weight(1.12f))
        }
    } else {
        Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
            left(Modifier.fillMaxWidth())
            right(Modifier.fillMaxWidth())
        }
    }
}

/** The server's name, which every device shows: changed here by the owner. */
@Composable
private fun ServerNameLine(model: AppModel, client: WordPerchClient) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    var editing by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    if (!editing) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.weight(1f)) { SettingLine(stringResource(Res.string.admin_name), model.serverName) }
            WpButton(stringResource(Res.string.admin_rename), { editing = true; problem = null }, kind = ButtonKind.DIMMED, compact = true)
        }
        return
    }
    val name = rememberTextFieldState(model.serverName)
    fun save() {
        val wanted = name.text.toString().trim()
        scope.launch {
            try {
                val saved = client.changeServerSettings(ServerSettings(name = wanted)).name ?: wanted
                model.nameServer(saved)
                editing = false
            } catch (e: Throwable) {
                problem = if ((e as? ApiException)?.code == "invalid_settings") tr(Res.string.admin_name_invalid) else failure(e).message
            }
        }
    }
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        LabelledField(stringResource(Res.string.admin_name), name, stringResource(Res.string.admin_name_placeholder), onDone = { save() },
            help = stringResource(Res.string.admin_name_help))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton(stringResource(Res.string.common_save), { save() }, compact = true, enabled = name.text.isNotBlank())
            WpButton(stringResource(Res.string.common_cancel), { editing = false }, kind = ButtonKind.DIMMED, compact = true)
        }
        problem?.let { WpText(it, 13f, c.text2) }
    }
}

@Composable
private fun SettingLine(label: String, value: String) {
    val c = wp.colors
    val rule = c.hairline
    Row(Modifier.fillMaxWidth().height(48.dp).drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(label, 15f, c.text1, weight = FontWeight.Medium)
        WpText(value, 15f, c.text3, Modifier.weight(1f), maxLines = 1, align = androidx.compose.ui.text.style.TextAlign.End)
    }
}

/* Words for numbers. */

/** How long the server has run: "3 days", "5 hours", "12 min". */
@Composable
internal fun uptime(seconds: Long): String {
    val days = (seconds / 86_400).toInt()
    if (days >= 1) return pluralStringResource(Res.plurals.admin_uptime_days, days, days)
    val hours = (seconds / 3_600).toInt()
    if (hours >= 1) return pluralStringResource(Res.plurals.admin_uptime_hours, hours, hours)
    val minutes = maxOf(1, (seconds / 60).toInt())
    return pluralStringResource(Res.plurals.admin_uptime_minutes, minutes, minutes)
}

private val sizeUnits = listOf(Res.string.admin_size_b, Res.string.admin_size_kb, Res.string.admin_size_mb, Res.string.admin_size_gb, Res.string.admin_size_tb)

/** A size in the interface's language: "320 MB", "1.4 GB". */
@Composable
internal fun bytes(value: Long?): String {
    value ?: return "—"
    val locale = LocalUiLocale.current
    var n = value.toDouble()
    var unit = 0
    while (n >= 1000 && unit < sizeUnits.lastIndex) { n /= 1000; unit++ }
    val shown = if (n >= 10 || unit == 0) locale.number(kotlin.math.round(n).toLong()) else locale.decimal(n)
    return stringResource(sizeUnits[unit], shown)
}

/** Short month names for dates made outside composition. */
private val months = listOf(
    Res.string.admin_month_jan, Res.string.admin_month_feb, Res.string.admin_month_mar, Res.string.admin_month_apr,
    Res.string.admin_month_may, Res.string.admin_month_jun, Res.string.admin_month_jul, Res.string.admin_month_aug,
    Res.string.admin_month_sep, Res.string.admin_month_oct, Res.string.admin_month_nov, Res.string.admin_month_dec,
)

/** A day from Unix seconds (or milliseconds), in UTC and the interface's language: "Dec 10, 2026" or "10 dic 2026". */
internal fun dateOf(at: Long): String {
    val (year, month, day) = civilDay(at)
    return tr(Res.string.date_day_month_year, tr(months[month - 1]), day, year)
}

/** The same day without its year, for a date that is near: "Dec 10" or "10 dic". */
internal fun dayOf(at: Long): String {
    val (_, month, day) = civilDay(at)
    return tr(Res.string.date_day_month, tr(months[month - 1]), day)
}

/** Year, month (1 to 12) and day of Unix seconds (or milliseconds), in UTC. */
private fun civilDay(at: Long): Triple<Long, Int, Int> {
    val seconds = if (at > 100_000_000_000L) at / 1000 else at
    // Howard Hinnant's days-to-civil.
    val z = seconds.floorDiv(86_400L) + 719_468
    val era = z.floorDiv(146_097L)
    val doe = z - era * 146_097
    val yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365
    val doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
    val mp = (5 * doy + 2) / 153
    val day = doy - (153 * mp + 2) / 5 + 1
    val month = if (mp < 10) mp + 3 else mp - 9
    val year = yoe + era * 400 + if (month <= 2) 1 else 0
    return Triple(year, month.toInt(), day.toInt())
}

/* Home (#99): the household edition's themed rows. */

/** "Dec 15" from an ISO date, for the owner's previews. */
@Composable
internal fun homeDay(iso: String): String {
    val parts = iso.split('-').mapNotNull { it.toIntOrNull() }
    if (parts.size != 3) return iso
    return dayMonth(parts[1], parts[2])
}

/** The words the owner typed for a date, split on commas: at most eight. */
internal fun homeWords(text: String): List<String> = text.split(',').map { it.trim() }.filter { it.isNotEmpty() }.distinctBy { it.lowercase() }.take(8)

private val isoDate = Regex("\\d{4}-\\d{2}-\\d{2}")

@Composable
private fun HomePage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val live = rememberLive(client) { client.adminHome() }
    val actions = rememberActions()
    var home by remember(client) { mutableStateOf<AdminHome?>(null) }
    LaunchedEffect(live.value) { live.value?.let { home = it } }
    PageHeader(stringResource(Res.string.admin_place_home), stringResource(Res.string.admin_home_subtitle)) {
        WpButton(stringResource(Res.string.admin_refresh), { live.reload() }, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw)
    }
    val value = home ?: run { Pending(live.problem, live.reload); return }
    fun change(key: String, update: AdminHomeChange) = actions.run(key) { home = client.changeAdminHome(update) }
    Panel {
        HomeSwitch(stringResource(Res.string.admin_home_ai),
            stringResource(if (value.aiAvailable) Res.string.admin_home_ai_detail else Res.string.admin_home_ai_needs_model),
            value.ai, value.aiAvailable && actions.busy == null) { change("ai", AdminHomeChange(ai = it)) }
        HomeSwitch(stringResource(Res.string.admin_home_freeze), value.frozen?.let { stringResource(Res.string.admin_home_frozen, homeDay(it)) }
            ?: stringResource(Res.string.admin_home_freeze_detail), value.frozen != null, actions.busy == null) { change("freeze", AdminHomeChange(frozen = it)) }
    }
    Spacer(Modifier.height(36.dp))
    var showToday by remember { mutableStateOf(false) }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(stringResource(Res.string.admin_home_preview), Modifier.weight(1f))
        WpChip(stringResource(Res.string.admin_home_today), showToday, { showToday = true })
        WpChip(stringResource(Res.string.admin_home_tomorrow), !showToday, { showToday = false })
    }
    HomeEditionPreview(if (showToday) value.today else value.tomorrow, value.frozen != null)
    Spacer(Modifier.height(36.dp))
    SectionLabel(stringResource(Res.string.admin_home_holidays))
    TableHead(stringResource(Res.string.admin_column_theme) to 2f, stringResource(Res.string.admin_column_when) to 1.3f,
        stringResource(Res.string.admin_column_shows) to 0.7f, "" to 0.8f)
    value.themes.forEach { t ->
        TableRow {
            Row(Modifier.weight(2f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText(t.title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                if (t.showing && !t.off) WpText(stringResource(Res.string.admin_home_today), 13f, c.text3)
            }
            WpText(t.window, 14f, c.text2, Modifier.weight(1.3f), maxLines = 1)
            Box(Modifier.weight(0.7f)) {
                Toggle(!t.off, stringResource(Res.string.admin_show_named, t.title), actions.busy == null) { on -> change(t.id, if (on) AdminHomeChange(turnOn = t.id) else AdminHomeChange(turnOff = t.id)) }
            }
            Box(Modifier.weight(0.8f)) { PinButton(t.id, t.title, value.pinned, actions.busy == null) { change("pin", it) } }
        }
    }
    Spacer(Modifier.height(36.dp))
    SectionLabel(stringResource(Res.string.admin_home_your_dates))
    if (value.dates.isEmpty()) WpText(stringResource(Res.string.admin_home_dates_empty), 14f, c.text3, lineHeight = 20f / 14f)
    value.dates.forEach { d ->
        TableRow {
            Column(Modifier.weight(2f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(d.title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(d.words.joinToString(", "), 13f, c.text3, maxLines = 1)
            }
            WpText(if (d.starts == d.ends) homeDay(d.starts) else "${homeDay(d.starts)} – ${homeDay(d.ends)}", 14f, c.text2, Modifier.weight(1.3f), maxLines = 1)
            Box(Modifier.weight(0.7f)) {
                Toggle(!d.off, stringResource(Res.string.admin_show_named, d.title), actions.busy == null) { on -> change(d.id, if (on) AdminHomeChange(turnOn = d.id) else AdminHomeChange(turnOff = d.id)) }
            }
            Row(Modifier.weight(0.8f), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PinButton(d.id, d.title, value.pinned, actions.busy == null) { change("pin", it) }
                WpButton(stringResource(Res.string.common_remove), { actions.run("remove-${d.id}") { home = client.removeAdminHomeDate(d.id) } }, kind = ButtonKind.DIMMED, compact = true, enabled = actions.busy == null)
            }
        }
    }
    AddHomeDate(actions.busy == null) { input -> actions.run("add-date", tr(Res.string.admin_home_date_added, input.title)) { home = client.addAdminHomeDate(input) } }
    Note(actions.message)
}

@Composable
private fun HomeSwitch(label: String, detail: String, on: Boolean, enabled: Boolean, set: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(label, 15f, wp.colors.text1, weight = FontWeight.SemiBold)
            WpText(detail, 14f, wp.colors.text3, lineHeight = 20f / 14f)
        }
        Toggle(on, label, enabled, set)
    }
}

@Composable
private fun PinButton(id: String, title: String, pinned: String?, enabled: Boolean, change: (AdminHomeChange) -> Unit) {
    val mine = pinned == id
    val spoken = stringResource(if (mine) Res.string.admin_unpin_named else Res.string.admin_pin_named, title)
    WpButton(stringResource(if (mine) Res.string.admin_unpin else Res.string.admin_pin), { change(AdminHomeChange(pin = if (mine) "" else id)) },
        Modifier.semantics { contentDescription = spoken },
        kind = if (mine) ButtonKind.SECONDARY else ButtonKind.DIMMED, compact = true, enabled = enabled)
}

/** One day's themed rows as every reader's Home will start from them. */
@Composable
private fun HomeEditionPreview(edition: AdminHomeEdition, frozen: Boolean) {
    val c = wp.colors
    WpText(homeDay(edition.day) + " · " + stringResource(when {
        frozen -> Res.string.admin_edition_frozen
        edition.source == "model" -> Res.string.admin_edition_model
        else -> Res.string.admin_edition_calendar
    }), 14f, c.text3, Modifier.padding(bottom = 8.dp))
    if (edition.rows.isEmpty()) {
        WpText(stringResource(Res.string.admin_edition_empty), 14f, c.text3)
        return
    }
    edition.rows.forEach { r ->
        TableRow {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    c.accent(r.accent)?.let { Dot(it) }
                    WpText(r.title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                    if (r.pinned) WpText(stringResource(Res.string.admin_row_pinned), 13f, c.text3)
                    else if (r.lead) WpText(stringResource(Res.string.admin_row_leads), 13f, c.text3)
                }
                WpText(r.why, 14f, c.text2, maxLines = 1)
                val sample = r.sample.joinToString(", ")
                WpText(if (r.books > r.sample.size) stringResource(Res.string.admin_row_sample_more, sample, r.books - r.sample.size) else sample,
                    13f, c.text3, maxLines = 1)
            }
        }
    }
}

@Composable
private fun AddHomeDate(enabled: Boolean, add: (AdminHomeDateInput) -> Unit) {
    val title = rememberTextFieldState()
    val starts = rememberTextFieldState()
    val ends = rememberTextFieldState()
    val words = rememberTextFieldState()
    val phone = wp.isPhone
    Column(Modifier.fillMaxWidth().padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        wordperch.ui.kit.WpField(title, stringResource(Res.string.admin_date_name), Modifier.fillMaxWidth(), icon = null)
        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            wordperch.ui.kit.WpField(starts, stringResource(Res.string.admin_date_from), if (phone) Modifier.fillMaxWidth() else Modifier.width(200.dp), icon = null)
            wordperch.ui.kit.WpField(ends, stringResource(Res.string.admin_date_to), if (phone) Modifier.fillMaxWidth() else Modifier.width(200.dp), icon = null)
        }
        wordperch.ui.kit.WpField(words, stringResource(Res.string.admin_date_words), Modifier.fillMaxWidth(), icon = null)
        val from = starts.text.toString().trim()
        val to = ends.text.toString().trim().ifEmpty { from }
        val ready = title.text.trim().length in 2..40 && isoDate.matches(from) && isoDate.matches(to) && homeWords(words.text.toString()).isNotEmpty()
        WpButton(stringResource(Res.string.admin_add_date), {
            add(AdminHomeDateInput(title.text.toString().trim(), from, to, homeWords(words.text.toString())))
            listOf(title, starts, ends, words).forEach { it.clearText() }
        }, compact = true, enabled = enabled && ready, icon = WpIcons.plus)
    }
}
