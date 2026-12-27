import 'wire_values.dart';

const _neverStorable = {
  'card_review_changed',
  'checkpoint_preconditions',
  'expected_json',
  'invalid_anchor',
  'invalid_card_grade',
  'invalid_checkpoint',
  'invalid_display_request',
  'invalid_finish',
  'invalid_note',
  'invalid_preferences',
  'note_not_found',
  'operation_reused',
  'request_too_large',
};

bool neverStorable(ApiFailure answer) => _neverStorable.contains(answer.code);

bool holdsForAll(ApiFailure answer) =>
    answer.unavailable ||
    answer.libraryRejected ||
    answer.status == 401 ||
    answer.status == 429 ||
    answer.code.startsWith('http_') ||
    const {
      'checkpoint_reader_changed',
      'sign_in_required',
      'reader_session_expired',
      'upstream_unavailable',
      'reader_unavailable',
      'no_library',
    }.contains(answer.code);
