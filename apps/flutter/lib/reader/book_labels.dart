import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import 'i18n/language.dart';
import 'reading_time.dart';

(String, IconData) readingAction(
  ReaderStrings words,
  ReadingWay mode,
  bool resumeBook,
) {
  return switch (mode) {
    ReadingWay.listen => (
      resumeBook ? words.libraryContinueListening : words.libraryStartListening,
      Icons.headphones,
    ),
    ReadingWay.focus => (
      resumeBook ? words.libraryResumeFocus : words.libraryStartFocus,
      Icons.center_focus_strong_outlined,
    ),
    ReadingWay.page => (
      resumeBook ? words.libraryContinueReading : words.libraryStartReading,
      Icons.menu_book_rounded,
    ),
  };
}

String continues(ReaderStrings words, CatalogBook book) => book.heard == null
    ? words.libraryContinueReading
    : words.libraryContinueListening;

String bookTimeLeft(ReaderStrings words, int minutes) {
  final time = spelledTime(words, minutes);
  return words.libraryAboutLeft(leadingCount(time), time);
}
