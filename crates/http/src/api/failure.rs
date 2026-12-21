pub(crate) fn failure_status(code: &str) -> Option<u16> {
    refusals(code)
        .or_else(|| missing(code))
        .or_else(|| conflicts(code))
        .or_else(|| provider_conflicts(code))
        .or_else(|| refused_input(code))
        .or_else(|| unreadable_books(code))
        .or_else(|| refused_requests(code))
        .or_else(|| unavailable(code))
}

fn refusals(code: &str) -> Option<u16> {
    Some(match code {
        "openrouter_credit" => 402,
        "reader_admission_closed"
        | "invitation_invalid_or_expired"
        | "invitation_expired"
        | "invitation_for_another_account"
        | "owner_required"
        | "checkpoint_reader_changed"
        | "kavita_admin_required"
        | "study_prompt_consent_required"
        | "provider_grant_required"
        | "study_schedule_grant_required"
        | "remote_provider_consent_required"
        | "curator_grant_required"
        | "spoiler_consent_required"
        | "audio_ticket_denied"
        | "book_private"
        | "passage_out_of_reach"
        | "download_denied"
        | "oidc_reader_inactive"
        | "book_not_in_turn"
        | "permission_denied"
        | "loan_age_limit"
        | "lending_off"
        | "agent_changes_off"
        | "book_private_from_ai"
        | "passage_not_read"
        | "ai_sign_in_on_tv"
        | "claude_sign_in_on_tv"
        | "claude_handoff_other_reader"
        | "claude_account"
        | "intelligence_book_private"
        | "openrouter_sign_in_on_tv"
        | "openrouter_handoff_other_reader"
        | "openrouter_account"
        | "codex_sign_in_on_tv"
        | "codex_handoff_other_reader"
        | "codex_account"
        | "codex_operator_only" => 403,
        _ => return None,
    })
}

fn missing(code: &str) -> Option<u16> {
    Some(match code {
        "reader_not_found"
        | "book_not_found"
        | "copy_not_found"
        | "decision_not_found"
        | "list_not_found"
        | "image_not_found"
        | "page_not_found"
        | "display_pairing_invalid"
        | "display_not_found"
        | "checkpoint_recovery_missing"
        | "checkpoint_recovery_invalid"
        | "study_job_not_found"
        | "shared_session_missing"
        | "study_note_not_found"
        | "study_note_revision_not_found"
        | "provider_reader_not_found"
        | "provider_not_found"
        | "enrichment_not_found"
        | "metadata_batch_not_found"
        | "metadata_job_not_found"
        | "metadata_schedule_not_found"
        | "assistant_turn_not_found"
        | "audio_ticket_invalid"
        | "series_not_found"
        | "author_not_found"
        | "note_not_found"
        | "note_revision_not_found"
        | "suggestion_not_found"
        | "bookmark_not_found"
        | "feedback_not_found"
        | "push_device_not_found"
        | "credential_not_found"
        | "credential_slot_not_found"
        | "intelligence_receipt_not_found"
        | "ai_task_not_found"
        | "ai_thread_not_found"
        | "library_not_found"
        | "reading_app_not_found"
        | "home_date_not_found"
        | "font_not_found"
        | "shelf_not_found"
        | "automation_not_found"
        | "agent_token_not_found"
        | "api_key_not_found"
        | "loan_not_found"
        | "ai_provider_not_found"
        | "claude_handoff_invalid"
        | "claude_sign_in_invalid"
        | "openrouter_handoff_invalid"
        | "openrouter_sign_in_invalid"
        | "codex_handoff_invalid"
        | "codex_sign_in_invalid" => 404,
        _ => return None,
    })
}

fn conflicts(code: &str) -> Option<u16> {
    Some(match code {
        "account_exists"
        | "invitation_limit"
        | "display_pairing_pending"
        | "operation_reused"
        | "card_review_changed"
        | "intelligence_conflict"
        | "enrichment_conflict"
        | "schedule_changed"
        | "metadata_job_not_retryable"
        | "metadata_job_fenced"
        | "screen_revision_changed"
        | "clarification_expired"
        | "reading_goals_changed"
        | "finish_exists"
        | "copy_not_linked"
        | "ai_task_stopped"
        | "ai_thread_busy"
        | "intelligence_confirmation_required"
        | "intelligence_comparison_used"
        | "credential_required"
        | "book_not_prepared"
        | "edition_selection_required"
        | "edition_requires_prepare"
        | "kavita_origin_already_bound"
        | "upstream_identity_changed"
        | "source_changed"
        | "source_review_expired"
        | "source_review_target_changed"
        | "source_not_configured"
        | "reading_writer_busy"
        | "reading_writer_expired"
        | "reading_revision_changed"
        | "reading_batch_conflict"
        | "reading_batch_too_early"
        | "checkpoint_recovery_conflict"
        | "study_prompt_needs_reading"
        | "study_note_needs_result"
        | "display_command_conflict"
        | "display_command_expired"
        | "shared_writer_conflict"
        | "shared_writer_busy"
        | "shared_checkpoint_conflict"
        | "study_note_changed"
        | "display_not_reading"
        | "display_not_on"
        | "note_changed"
        | "reading_place_required"
        | "source_changed_reselect"
        | "study_job_fenced"
        | "study_profile_changed"
        | "chapter_not_read"
        | "library_already_added"
        | "library_order_changed"
        | "first_library_fixed"
        | "font_limit"
        | "shelf_limit"
        | "shelf_full"
        | "automation_target_unavailable"
        | "loan_exists"
        | "loan_renewed"
        | "borrower_has_book" => 409,
        _ => return None,
    })
}

fn provider_conflicts(code: &str) -> Option<u16> {
    Some(match code {
        "claude_signed_out"
        | "claude_cancelled"
        | "intelligence_account_required"
        | "openrouter_signed_out"
        | "openrouter_cancelled"
        | "openrouter_outcome_unknown"
        | "openrouter_free_consent_required"
        | "openrouter_spend_limits_required"
        | "codex_signed_out"
        | "codex_cancelled"
        | "codex_outcome_unknown"
        | "claude_sign_in_setting"
        | "openrouter_sign_in_setting"
        | "codex_sign_in_setting" => 409,
        _ => return None,
    })
}

fn refused_input(code: &str) -> Option<u16> {
    Some(match code {
        "font_too_large" => 413,
        "invalid_account_request"
        | "invalid_account_password"
        | "invalid_account_name"
        | "intelligence_spend_invalid"
        | "invalid_kavita_origin"
        | "invalid_display_request"
        | "invalid_checkpoint_recovery"
        | "ungrounded_study_prompt"
        | "ungrounded_enrichment"
        | "invalid_shared_command"
        | "invalid_study_note_change"
        | "invalid_enrichment_edit"
        | "invalid_enrichment_export"
        | "invalid_enrichment_import"
        | "unsupported_metadata_bundle"
        | "invalid_metadata_batch"
        | "invalid_metadata_schedule"
        | "invalid_assistant_turn"
        | "invalid_clarification_choice"
        | "invalid_card_grade"
        | "invalid_dictation_audio"
        | "empty_dictation_transcript"
        | "invalid_catalog_cursor"
        | "invalid_export"
        | "invalid_note"
        | "invalid_bookmark"
        | "invalid_word"
        | "invalid_xray"
        | "invalid_ai_thread"
        | "ai_thread_mode_unsupported"
        | "ai_model_required"
        | "invalid_markup"
        | "invalid_list"
        | "invalid_preferences"
        | "invalid_goals"
        | "invalid_finish"
        | "invalid_feedback"
        | "invalid_push_device"
        | "invalid_push_endpoint"
        | "invalid_question"
        | "invalid_anchor" => 422,
        _ => return None,
    })
}

fn unreadable_books(code: &str) -> Option<u16> {
    Some(match code {
        "invalid_epub"
        | "unsupported_epub"
        | "unsupported_epub_encryption"
        | "epub_text_limit"
        | "epub_size_limit"
        | "incomplete_epub"
        | "invalid_pdf"
        | "unsupported_pdf_encryption"
        | "pdf_text_limit"
        | "invalid_comic"
        | "comic_page_limit"
        | "unsupported_comic_archive"
        | "invalid_fb2"
        | "unsupported_kindle_book"
        | "unsupported_ebook_drm"
        | "not_a_pdf" => 422,
        _ => return None,
    })
}

fn refused_requests(code: &str) -> Option<u16> {
    Some(match code {
        "invalid_page_request"
        | "invalid_reading_batch"
        | "invalid_study_schedule"
        | "invalid_credential"
        | "invalid_query"
        | "invalid_card"
        | "invalid_highlight_query"
        | "invalid_archive"
        | "invalid_catalog_query"
        | "invalid_completion"
        | "invalid_library"
        | "library_unreachable"
        | "invalid_decision"
        | "invalid_reading_app"
        | "invalid_home_date"
        | "invalid_home_change"
        | "invalid_setup_change"
        | "font_unreadable"
        | "font_collection"
        | "invalid_font_name"
        | "invalid_shelf"
        | "invalid_shelf_order"
        | "invalid_automation"
        | "invalid_agent_token"
        | "invalid_api_key"
        | "invalid_loan"
        | "invalid_passage"
        | "claude_sign_in_failed"
        | "claude_sign_in_code_format"
        | "openrouter_sign_in_failed"
        | "openrouter_sign_in_code_format"
        | "codex_sign_in_failed"
        | "codex_sign_in_code_format" => 422,
        "display_client_incompatible" => 426,
        _ => return None,
    })
}

fn unavailable(code: &str) -> Option<u16> {
    Some(match code {
        "display_pairing_limit"
        | "local_provider_busy"
        | "too_many_bookmarks"
        | "too_many_push_devices"
        | "intelligence_limit_daily"
        | "intelligence_limit_monthly"
        | "intelligence_limit_spend"
        | "intelligence_comparison_limit"
        | "turn_budget_used"
        | "reading_app_limit"
        | "automation_limit"
        | "agent_token_limit"
        | "api_key_limit"
        | "loan_limit"
        | "passage_allowance_used"
        | "claude_busy"
        | "claude_sign_in_busy"
        | "claude_quota"
        | "openrouter_busy"
        | "openrouter_sign_in_busy"
        | "openrouter_quota"
        | "openrouter_free_busy"
        | "codex_busy"
        | "codex_sign_in_busy"
        | "codex_quota" => 429,
        "installation_key_required"
        | "invalid_kavita_ca"
        | "reader_unavailable"
        | "catalog_not_ready"
        | "provider_unavailable"
        | "local_provider_unavailable"
        | "transcription_unavailable"
        | "push_relay_off"
        | "claude_unavailable"
        | "claude_failed"
        | "openrouter_unavailable"
        | "openrouter_failed"
        | "codex_unavailable"
        | "codex_failed" => 503,
        "sign_in_required" | "invalid_account_credentials" => 401,
        _ => return None,
    })
}
