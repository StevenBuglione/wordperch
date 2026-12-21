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
      Icons.center_focus_strong,
    ),
    ReadingWay.page => (
      resumeBook ? words.libraryContinueReading : words.libraryStartReading,
      Icons.menu_book_rounded,
    ),
  };
}
