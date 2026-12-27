import '../../data/api.dart';
import '../../domain/note_facts.dart';
import '../chapter_name.dart' show chapterSpoken;
import '../i18n/language.dart';

final _numbered = RegExp(r'^Chapter (\d+)$');

String placeLabel(ReaderStrings words, String label) =>
    switch (_numbered.firstMatch(label)) {
      final counted? => words.notesChapter(counted[1]),
      _ => label,
    };

extension PlacedNote on NoteFacts {
  String placeIn(ReaderStrings words) =>
      switch (_numbered.firstMatch(location)) {
        final counted? => chapterSpoken(
          words,
          int.parse(counted[1]!),
          chapterTitle,
        )!,
        _ => chapterSpoken(words, null, chapterTitle) ?? location,
      };

  String shelfIn(ReaderStrings words) => [
    if (!titled && location.isNotEmpty) placeIn(words),
    if (book.isNotEmpty) book,
  ].join('  ·  ');
}

String notePlace(ReaderStrings words, Json note) =>
    NoteFacts(note).placeIn(words);
