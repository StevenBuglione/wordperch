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
    answer.status == 0 ||
    answer.status == 401 ||
    answer.status == 429 ||
    answer.libraryRejected ||
    answer.libraryAway ||
    answer.code.startsWith('http_') ||
    const {
      'checkpoint_reader_changed',
      'sign_in_required',
      'reader_session_expired',
      'no_library',
    }.contains(answer.code);

bool needsLibrary(ApiFailure answer) =>
    answer.libraryRejected || answer.code == 'no_library';
