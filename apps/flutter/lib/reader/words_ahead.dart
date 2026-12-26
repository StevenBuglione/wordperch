import '../domain/worded_sections.dart';
import 'reading_session.dart';

extension WordsAhead on ReadingSession {
  WordedSections get worded => WordedSections(
    edition.chapters.length,
    (section) =>
        imageOnly ||
        !(focus || listening) ||
        edition.lengthOf(edition.chapters[section]) != 0,
  );

  int? get following => worded.after(section);

  Future<void> toWords() async {
    final (chapter, at) = worded.landing(section, offset);
    if (chapter == section) return;
    try {
      await load(chapter, at);
    } on Object catch (_) {}
  }
}
