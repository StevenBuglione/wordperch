import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import 'i18n/language.dart';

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

String bookTimeLeft(ReaderStrings words, int minutes) => switch (minutes) {
  < 60 => words.libraryLeftMinutes(minutes),
  _ when minutes % 60 == 0 => words.libraryLeftHours(minutes ~/ 60),
  _ => words.libraryLeftHoursMinutes(minutes ~/ 60, minutes % 60),
};
