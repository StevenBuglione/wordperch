import 'package:wordperch_playground/domain/note_draft.dart';
import 'package:wordperch_playground/domain/study_entry.dart';

NoteDraft noteDraft(String words, {String id = 'note-1'}) => NoteDraft(
  id: id,
  place: (book: 'harbor', href: 'chapter-1', start: 0, end: 20),
  quote: 'The gate stood open.',
  source: 'She lied',
  revision: 2,
  entry: StudyEntry(EntryFormat.note, words),
);
