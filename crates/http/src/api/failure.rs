use wordperch_providers_api as providers;

pub(crate) fn failure_status(code: &str) -> Option<u16> {
    refusals(code)
        .or_else(|| missing(code))
        .or_else(|| conflicts(code))
        .or_else(|| full(code))
        .or_else(|| adding_conflicts(code))
        .or_else(|| admin_conflicts(code))
        .or_else(|| voice_conflicts(code))
        .or_else(|| provider_conflicts(code))
        .or_else(|| refused_input(code))
        .or_else(|| music(code))
        .or_else(|| screen(code))
        .or_else(|| notebook(code))
        .or_else(|| helpers(code))
        .or_else(|| unreadable_books(code))
        .or_else(|| refused_requests(code))
        .or_else(|| unavailable(code))
        .or_else(|| a_providers_own(code))
}

fn a_providers_own(code: &str) -> Option<u16> {
    Some(match providers::codes::suffix(code)? {
        "credit" => 402,
        "account" | "adults_only" | "operator_only" | "sign_in_on_tv" | "handoff_other_reader" => 403,
        "handoff_invalid" | "sign_in_invalid" => 404,
        "signed_out" | "agreement_required" | "agreement_changed" | "cancelled" | "outcome_unknown"
        | "sign_in_setting" => 409,
        "sign_in_failed" | "sign_in_code_format" => 422,
        "busy" | "sign_in_busy" | "quota" => 429,
        "unavailable" | "failed" | "not_allowed" => 503,
        _ => return None,
    })
}

fn helpers(code: &str) -> Option<u16> {
    Some(match code {
        "helpers_off" => 403,
        "helper_not_found" => 404,
        "helpers_full" | "helper_changed" | "helper_enough" | "helper_entry_changed" => 409,
        "invalid_helper" => 422,
        "helper_failed" => 503,
        _ => return None,
    })
}

fn notebook(code: &str) -> Option<u16> {
    Some(match code {
        "notebook_written_by_reader" => 403,
        "notebook_page_not_found"
        | "notebook_change_not_found"
        | "notebook_rule_not_found"
        | "notebook_no_trial"
        | "chapter_question_not_found" => 404,
        "notebook_changed"
        | "notebook_full"
        | "notebook_page_full"
        | "notebook_book_not_finished"
        | "notebook_nothing_kept"
        | "notebook_nothing_to_show"
        | "notebook_not_seen_yet"
        | "notebook_rules_full" => 409,
        "invalid_notebook" | "invalid_notebook_block" | "notebook_too_many_operations" | "notebook_place_required" => {
            422
        }
        _ => return None,
    })
}

fn refusals(code: &str) -> Option<u16> {
    Some(match code {
        "reader_admission_closed"
        | "invitation_invalid_or_expired"
        | "invitation_expired"
        | "invitation_for_another_account"
        | "owner_required"
        | "checkpoint_reader_changed"
        | "kavita_admin_required"
        | "study_prompt_consent_required"
        | "provider_grant_required"
        | "provider_task_unsupported"
        | "study_schedule_grant_required"
        | "remote_provider_consent_required"
        | "curator_grant_required"
        | "spoiler_consent_required"
        | "book_private"
        | "passage_out_of_reach"
        | "download_denied"
        | "oidc_reader_inactive"
        | "book_not_in_turn"
        | "permission_denied"
        | "tv_ai_off"
        | "tv_ai_by_use_off"
        | "sharing_denied"
        | "admin_device_not_trusted"
        | "admin_proof_rejected"
        | "account_password_needed"
        | "loan_age_limit"
        | "agent_request_refused"
        | "lending_off"
        | "agent_changes_off"
        | "passage_not_read"
        | "voice_owner_only"
        | "intelligence_book_private" => 403,
        _ => return None,
    })
}

fn missing(code: &str) -> Option<u16> {
    Some(match code {
        "reader_not_found"
        | "book_not_found"
        | "added_book_not_found"
        | "copy_not_found"
        | "decision_not_found"
        | "list_not_found"
        | "image_not_found"
        | "page_not_found"
        | "display_pairing_invalid"
        | "agent_request_invalid"
        | "display_not_found"
        | "device_not_found"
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
        | "series_not_found"
        | "author_not_found"
        | "portrait_not_found"
        | "note_not_found"
        | "note_revision_not_found"
        | "suggestion_not_found"
        | "bookmark_not_found"
        | "feedback_not_found"
        | "problem_not_found"
        | "push_device_not_found"
        | "credential_not_found"
        | "credential_slot_not_found"
        | "intelligence_receipt_not_found"
        | "ai_task_not_found"
        | "ai_thread_not_found"
        | "ai_known_not_found"
        | "ai_project_not_found"
        | "library_not_found"
        | "reading_app_not_found"
        | "home_date_not_found"
        | "font_not_found"
        | "shelf_not_found"
        | "automation_not_found"
        | "agent_token_not_found"
        | "api_key_not_found"
        | "loan_not_found"
        | "speaker_not_found"
        | "voice_agent_not_found"
        | "voice_action_not_found"
        | "ai_provider_not_found" => 404,
        _ => return None,
    })
}

fn adding_conflicts(code: &str) -> Option<u16> {
    matches!(
        code,
        "added_library_fixed"
            | "book_already_shared"
            | "book_joined"
            | "no_library"
            | "nothing_to_undo"
            | "question_changed"
            | "suggestion_changed"
            | "too_many_uploads"
            | "upload_moved"
    )
    .then_some(409)
}

fn conflicts(code: &str) -> Option<u16> {
    Some(match code {
        "account_exists"
        | "admin_account_protected"
        | "last_sign_in_method"
        | "library_account_in_use"
        | "device_notifications_off"
        | "invitation_limit"
        | "display_pairing_pending"
        | "agent_request_pending"
        | "operation_reused"
        | "card_review_changed"
        | "intelligence_conflict"
        | "enrichment_conflict"
        | "schedule_changed"
        | "metadata_job_not_retryable"
        | "ai_task_not_retryable"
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
        | "display_cannot"
        | "display_field_closed"
        | "note_changed"
        | "reading_place_required"
        | "source_changed_reselect"
        | "study_job_fenced"
        | "study_profile_changed"
        | "chapter_not_read"
        | "library_already_added"
        | "library_order_changed"
        | "scan_unavailable"
        | "folder_changed"
        | "library_exists"
        | "file_exists"
        | "folder_unavailable"
        | "first_library_fixed"
        | "library_plugin_off"
        | "automation_target_unavailable"
        | "loan_exists"
        | "speech_destination_changed"
        | "voice_agreement_changed"
        | "loan_renewed"
        | "borrower_has_book" => 409,
        _ => return None,
    })
}

fn full(code: &str) -> Option<u16> {
    matches!(
        code,
        "font_limit" | "shelf_limit" | "shelf_full" | "ai_project_full" | "too_many_ai_projects"
    )
    .then_some(409)
}

fn admin_conflicts(code: &str) -> Option<u16> {
    matches!(
        code,
        "admin_linked_elsewhere"
            | "last_admin"
            | "role_needs_sign_in"
            | "admin_needs_password"
            | "admin_code_needed"
            | "admin_not_appointed"
            | "admin_device_already_trusted"
            | "admin_no_trusted_device"
            | "admin_approval_waiting"
            | "admin_approval_refused"
            | "admin_approval_expired"
    )
    .then_some(409)
}

fn voice_conflicts(code: &str) -> Option<u16> {
    matches!(
        code,
        "voice_destination_changed" | "voice_action_changed" | "voice_action_expired"
    )
    .then_some(409)
}

fn provider_conflicts(code: &str) -> Option<u16> {
    Some(match code {
        "intelligence_account_required" | "openrouter_free_consent_required" | "openrouter_spend_limits_required" => {
            409
        }
        _ => return None,
    })
}

fn refused_input(code: &str) -> Option<u16> {
    Some(match code {
        "font_too_large" | "book_too_large" => 413,
        "book_unsupported" => 415,
        "invalid_account_request"
        | "invalid_account_password"
        | "invalid_account_name"
        | "invalid_device_name"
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
        | "invalid_metadata"
        | "invalid_answer"
        | "invalid_book_file"
        | "invalid_metadata_batch"
        | "invalid_metadata_schedule"
        | "invalid_assistant_turn"
        | "invalid_clarification_choice"
        | "invalid_card_grade"
        | "invalid_catalog_cursor"
        | "invalid_export"
        | "invalid_note"
        | "invalid_bookmark"
        | "invalid_word"
        | "invalid_xray"
        | "invalid_ai_thread"
        | "invalid_ai_project"
        | "invalid_ai_known"
        | "ai_thread_mode_unsupported"
        | "ai_model_required"
        | "ai_message_too_long"
        | "invalid_markup"
        | "invalid_list"
        | "invalid_preferences"
        | "invalid_goals"
        | "invalid_finish"
        | "invalid_feedback"
        | "invalid_push_device"
        | "invalid_push_endpoint"
        | "invalid_question"
        | "invalid_speech_request"
        | "invalid_voice_request"
        | "invalid_anchor" => 422,
        _ => return None,
    })
}

fn music(code: &str) -> Option<u16> {
    Some(match code {
        "music_source_not_found" | "plugin_folder_not_found" | "source_not_found" | "step_not_found" => 404,
        "plugin_folder_overlaps" | "too_many_plugin_folders" => 409,
        "plugin_folder_unavailable" | "invalid_music_choice" | "invalid_music_request" => 422,
        _ => return None,
    })
}

fn screen(code: &str) -> Option<u16> {
    Some(match code {
        "video_not_allowed" => 403,
        "video_not_found" | "screen_film_not_found" | "screen_link_not_found" => 404,
        "video_source_off" | "video_not_signed_in" | "video_cannot_play" | "screen_already_linked" => 409,
        "video_too_many_playing" => 429,
        "video_unreachable" => 503,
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
        | "invalid_highlight_query"
        | "invalid_archive"
        | "invalid_catalog_query"
        | "invalid_completion"
        | "invalid_biography"
        | "invalid_library"
        | "library_read_only"
        | "invalid_library_path"
        | "invalid_library_book"
        | "invalid_book_size"
        | "folder_too_large"
        | "library_unreachable"
        | "invalid_decision"
        | "invalid_reading_app"
        | "invalid_home_date"
        | "invalid_home_change"
        | "invalid_setup_change"
        | "font_unreadable"
        | "font_collection"
        | "invalid_font_name"
        | "invalid_portrait"
        | "invalid_cover"
        | "invalid_source_order"
        | "invalid_source_switch"
        | "invalid_shelf"
        | "invalid_shelf_order"
        | "invalid_automation"
        | "invalid_agent_token"
        | "invalid_api_key"
        | "invalid_agent_request"
        | "invalid_loan"
        | "invalid_passage" => 422,
        "display_client_incompatible" => 426,
        _ => return None,
    })
}

fn unavailable(code: &str) -> Option<u16> {
    Some(match code {
        "display_pairing_limit"
        | "agent_request_limit"
        | "diagnostics_unavailable"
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
        | "voice_sample_busy"
        | "admin_locked"
        | "admin_approval_limit"
        | "openrouter_free_busy" => 429,
        "installation_key_required"
        | "invalid_kavita_ca"
        | "reader_unavailable"
        | "catalog_not_ready"
        | "provider_unavailable"
        | "upstream_unavailable"
        | "loan_paused"
        | "ai_answer_unusable"
        | "local_provider_unavailable"
        | "transcription_unavailable"
        | "push_relay_off" => 503,
        "no_space" => 507,
        "sign_in_required" | "upstream_key_rejected" | "invalid_account_credentials" => 401,
        _ => return None,
    })
}
