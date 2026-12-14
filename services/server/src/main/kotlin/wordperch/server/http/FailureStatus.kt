package wordperch.server.http

import io.ktor.http.HttpStatusCode

/** Failure codes that deliberately answer 401, which clients treat as an expired WordPerch session. */
internal val signInReasons = setOf("sign_in_required")

/**
 * The HTTP status for a `ReaderFailure` code, or null for a code nobody mapped. StatusPages answers null with 401;
 * `ReaderFailureStatusTest` fails when a code the server throws is missing here.
 */
internal fun readerFailureStatus(reason: String): HttpStatusCode? = when (reason) {
    "reader_admission_closed", "invitation_invalid_or_expired", "invitation_expired", "invitation_for_another_account", "owner_required",
    "checkpoint_reader_changed", "kavita_admin_required", "study_prompt_consent_required", "provider_grant_required",
    "study_schedule_grant_required", "remote_provider_consent_required", "curator_grant_required",
    "spoiler_consent_required", "audio_ticket_denied", "book_private", "passage_out_of_reach" -> HttpStatusCode.Forbidden
    "invitation_limit", "display_pairing_pending", "operation_reused", "card_review_changed",
    "intelligence_conflict", "enrichment_conflict", "schedule_changed", "metadata_job_not_retryable", "metadata_job_fenced",
    "screen_revision_changed", "clarification_expired", "reading_goals_changed", "finish_exists", "copy_not_linked" -> HttpStatusCode.Conflict
    "display_pairing_limit", "local_provider_busy", "too_many_bookmarks", "too_many_push_devices" -> HttpStatusCode.TooManyRequests
    "book_not_found", "copy_not_found", "decision_not_found", "list_not_found", "image_not_found", "page_not_found", "display_pairing_invalid", "display_not_found", "checkpoint_recovery_missing", "checkpoint_recovery_invalid", "study_job_not_found",
    "shared_session_missing", "study_note_not_found", "study_note_revision_not_found", "provider_reader_not_found", "provider_not_found",
    "enrichment_not_found", "metadata_batch_not_found", "metadata_job_not_found", "metadata_schedule_not_found",
    "assistant_turn_not_found", "audio_ticket_invalid", "series_not_found", "author_not_found", "note_not_found", "note_revision_not_found", "suggestion_not_found", "bookmark_not_found", "feedback_not_found", "push_device_not_found",
    "credential_not_found", "credential_slot_not_found", "intelligence_receipt_not_found", "ai_task_not_found",
    "ai_thread_not_found" -> HttpStatusCode.NotFound
    // The reader stopped this AI task from Activity or the chat while its request waited (#212).
    "ai_task_stopped", "ai_thread_busy" -> HttpStatusCode.Conflict
    "intelligence_limit_daily", "intelligence_limit_monthly", "intelligence_limit_spend" -> HttpStatusCode.TooManyRequests
    // Comparing with a reader's own account (#67): it needs their confirmation, happens once per request, and the
    // combined spend bound can leave nothing for it.
    "intelligence_confirmation_required", "intelligence_comparison_used" -> HttpStatusCode.Conflict
    "intelligence_comparison_limit" -> HttpStatusCode.TooManyRequests
    // Spend bounds outside the range, or bounds for a provider that reports no cost (#17).
    "intelligence_spend_invalid" -> HttpStatusCode.UnprocessableEntity
    "credential_required", "book_not_prepared" -> HttpStatusCode.Conflict
    "download_denied", "oidc_reader_inactive" -> HttpStatusCode.Forbidden
    "edition_selection_required", "edition_requires_prepare", "kavita_origin_already_bound",
    "upstream_identity_changed", "source_changed", "source_review_expired",
    "source_review_target_changed", "source_not_configured", "reading_writer_busy", "reading_writer_expired",
    "reading_revision_changed", "reading_batch_conflict", "reading_batch_too_early", "checkpoint_recovery_conflict", "study_prompt_needs_reading", "study_note_needs_result", "display_command_conflict", "display_command_expired",
    "shared_writer_conflict", "shared_writer_busy", "shared_checkpoint_conflict", "study_note_changed", "display_not_reading", "display_not_on", "note_changed" -> HttpStatusCode.Conflict
    "installation_key_required", "invalid_kavita_ca", "reader_unavailable", "catalog_not_ready", "provider_unavailable", "local_provider_unavailable", "transcription_unavailable", "push_relay_off" -> HttpStatusCode.ServiceUnavailable
    "invalid_kavita_origin", "invalid_display_request", "invalid_checkpoint_recovery", "ungrounded_study_prompt", "ungrounded_enrichment", "invalid_shared_command", "invalid_study_note_change",
    "invalid_enrichment_edit", "invalid_enrichment_export", "invalid_enrichment_import", "unsupported_metadata_bundle",
    "invalid_metadata_batch", "invalid_metadata_schedule", "invalid_assistant_turn", "invalid_clarification_choice",
    "invalid_card_grade", "invalid_dictation_audio", "empty_dictation_transcript" -> HttpStatusCode.UnprocessableEntity
    "invalid_catalog_cursor", "invalid_export", "invalid_note", "invalid_bookmark", "invalid_word", "invalid_xray", "invalid_ai_thread", "ai_thread_mode_unsupported", "ai_model_required", "invalid_markup", "invalid_list", "invalid_preferences", "invalid_goals", "invalid_finish", "invalid_feedback", "invalid_push_device", "invalid_push_endpoint", "invalid_question", "invalid_anchor", "invalid_epub", "unsupported_epub", "unsupported_epub_encryption",
    "epub_text_limit", "epub_size_limit", "incomplete_epub", "invalid_pdf", "unsupported_pdf_encryption", "pdf_text_limit", "invalid_comic", "comic_page_limit", "unsupported_comic_archive", "invalid_fb2", "unsupported_kindle_book", "unsupported_ebook_drm", "not_a_pdf", "invalid_page_request", "invalid_reading_batch", "invalid_study_schedule", "invalid_credential" -> HttpStatusCode.UnprocessableEntity
    // A chat turn's book tools (#215): a malformed query or card, another book or a reader with AI off, a spent budget.
    "invalid_query", "invalid_card" -> HttpStatusCode.UnprocessableEntity
    "book_not_in_turn", "permission_denied" -> HttpStatusCode.Forbidden
    "turn_budget_used" -> HttpStatusCode.TooManyRequests
    // The Highlights view's search and filters (#143).
    "invalid_highlight_query" -> HttpStatusCode.UnprocessableEntity
    "display_client_incompatible" -> HttpStatusCode.UpgradeRequired
    // Archive import and shelf or notebook paging reject a malformed request body or cursor.
    "invalid_archive", "invalid_catalog_query" -> HttpStatusCode.UnprocessableEntity
    // Read-to-place needs a saved place; study work is fenced by a newer source, owner or model profile.
    "reading_place_required", "source_changed_reselect", "study_job_fenced", "study_profile_changed" -> HttpStatusCode.Conflict
    // A chapter is completed only once it has been read through (#181).
    "chapter_not_read" -> HttpStatusCode.Conflict
    "invalid_completion" -> HttpStatusCode.UnprocessableEntity
    // The owner's other libraries (#186).
    "invalid_library", "library_unreachable", "invalid_decision" -> HttpStatusCode.UnprocessableEntity
    "library_not_found" -> HttpStatusCode.NotFound
    "library_already_added", "library_order_changed", "first_library_fixed" -> HttpStatusCode.Conflict
    // Reading-app passwords (#129).
    "invalid_reading_app" -> HttpStatusCode.UnprocessableEntity
    "reading_app_limit" -> HttpStatusCode.TooManyRequests
    "reading_app_not_found" -> HttpStatusCode.NotFound
    "invalid_home_date", "invalid_home_change", "invalid_setup_change" -> HttpStatusCode.UnprocessableEntity
    "home_date_not_found" -> HttpStatusCode.NotFound
    // Reader fonts (#144).
    "font_unreadable", "font_collection", "invalid_font_name" -> HttpStatusCode.UnprocessableEntity
    "font_too_large" -> HttpStatusCode.PayloadTooLarge
    "font_limit" -> HttpStatusCode.Conflict
    "font_not_found" -> HttpStatusCode.NotFound
    // Collections and smart shelves (#135).
    "invalid_shelf", "invalid_shelf_order" -> HttpStatusCode.UnprocessableEntity
    "shelf_limit", "shelf_full" -> HttpStatusCode.Conflict
    "shelf_not_found" -> HttpStatusCode.NotFound
    // Readers' automations (#108).
    "invalid_automation" -> HttpStatusCode.UnprocessableEntity
    "automation_limit" -> HttpStatusCode.TooManyRequests
    "automation_not_found" -> HttpStatusCode.NotFound
    "automation_target_unavailable" -> HttpStatusCode.Conflict
    "invalid_agent_token" -> HttpStatusCode.UnprocessableEntity
    "agent_token_limit" -> HttpStatusCode.TooManyRequests
    "agent_token_not_found" -> HttpStatusCode.NotFound
    "invalid_api_key" -> HttpStatusCode.UnprocessableEntity
    "api_key_limit" -> HttpStatusCode.TooManyRequests
    "api_key_not_found" -> HttpStatusCode.NotFound
    // Lending (#100): an unknown or ended loan, a request the household's rules don't allow, and the owner's switch.
    "loan_not_found" -> HttpStatusCode.NotFound
    "invalid_loan" -> HttpStatusCode.UnprocessableEntity
    "loan_exists", "loan_renewed", "borrower_has_book" -> HttpStatusCode.Conflict
    "loan_age_limit", "lending_off" -> HttpStatusCode.Forbidden
    "loan_limit" -> HttpStatusCode.TooManyRequests
    // Agent tool refusals reach agents as MCP tool errors; these are their HTTP meanings for completeness.
    "agent_changes_off", "book_private_from_ai", "passage_not_read" -> HttpStatusCode.Forbidden
    "invalid_passage" -> HttpStatusCode.UnprocessableEntity
    "passage_allowance_used" -> HttpStatusCode.TooManyRequests
    // Claude subscription sign-in and reading. Claude's own signed-out state is not a WordPerch session failure.
    // AI provider sign-in for each reader (#101): an unknown or switched-off provider, and any step a TV may not take.
    "ai_provider_not_found" -> HttpStatusCode.NotFound
    "ai_sign_in_on_tv" -> HttpStatusCode.Forbidden
    "claude_busy", "claude_sign_in_busy", "claude_quota" -> HttpStatusCode.TooManyRequests
    "claude_sign_in_on_tv", "claude_handoff_other_reader", "claude_account" -> HttpStatusCode.Forbidden
    "claude_handoff_invalid", "claude_sign_in_invalid" -> HttpStatusCode.NotFound
    "claude_signed_out", "claude_cancelled" -> HttpStatusCode.Conflict
    "claude_sign_in_failed", "claude_sign_in_code_format" -> HttpStatusCode.UnprocessableEntity
    "claude_unavailable", "claude_failed" -> HttpStatusCode.ServiceUnavailable
    // A reader's own OpenRouter key (#172). A refused key is OpenRouter's state, not a WordPerch session failure. An
    // unknown outcome is a conflict, never a status a client retries, because the task may have run and been charged.
    "openrouter_busy", "openrouter_sign_in_busy", "openrouter_quota" -> HttpStatusCode.TooManyRequests
    "intelligence_book_private", "openrouter_sign_in_on_tv", "openrouter_handoff_other_reader", "openrouter_account" -> HttpStatusCode.Forbidden
    "openrouter_handoff_invalid", "openrouter_sign_in_invalid" -> HttpStatusCode.NotFound
    "intelligence_account_required", "openrouter_signed_out", "openrouter_cancelled", "openrouter_outcome_unknown" -> HttpStatusCode.Conflict
    "openrouter_credit" -> HttpStatusCode.PaymentRequired
    // Through OpenCode (#157, #207): the reader must first accept free models' terms, and free models may be busy.
    "openrouter_free_consent_required", "openrouter_spend_limits_required" -> HttpStatusCode.Conflict
    "openrouter_free_busy" -> HttpStatusCode.TooManyRequests
    "openrouter_sign_in_failed", "openrouter_sign_in_code_format" -> HttpStatusCode.UnprocessableEntity
    "openrouter_unavailable", "openrouter_failed" -> HttpStatusCode.ServiceUnavailable
    // The operator's ChatGPT plan through Codex (#170). Codex's own signed-out state is not a WordPerch session failure.
    "codex_busy", "codex_sign_in_busy", "codex_quota" -> HttpStatusCode.TooManyRequests
    "codex_sign_in_on_tv", "codex_handoff_other_reader", "codex_account", "codex_operator_only" -> HttpStatusCode.Forbidden
    "codex_handoff_invalid", "codex_sign_in_invalid" -> HttpStatusCode.NotFound
    "codex_signed_out", "codex_cancelled", "codex_outcome_unknown" -> HttpStatusCode.Conflict
    "codex_sign_in_failed", "codex_sign_in_code_format" -> HttpStatusCode.UnprocessableEntity
    "codex_unavailable", "codex_failed" -> HttpStatusCode.ServiceUnavailable
    // Any provider: the account must turn a setting on at the provider before signing in.
    "claude_sign_in_setting", "openrouter_sign_in_setting", "codex_sign_in_setting" -> HttpStatusCode.Conflict
    // Only a missing or expired WordPerch session signs the reader out.
    in signInReasons -> HttpStatusCode.Unauthorized
    else -> null
}
