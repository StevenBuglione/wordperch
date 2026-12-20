import 'package:flutter/foundation.dart';

import '../../domain/reading_question.dart';
import '../../domain/text_anchor.dart';
import '../ask_controller.dart';
import '../library_session.dart';

typedef ReadingPassage = ({String href, ReadRange range, String quote});
typedef AnnotatePassage = Future<void> Function({double? sheetHeight});
typedef PassageActions = ({
  AnnotatePassage annotate,
  Future<VoidCallback?>? talk,
});

class ParkedQuestion {
  ParkedQuestion(
    this.controller,
    this.book,
    this.question,
    this.passage,
    this.full,
  );

  final AskController controller;
  final String book;
  final ReadingQuestion question;
  final ReadingPassage? passage;
  final bool full;

  bool belongsTo(LibrarySession session, String id) =>
      identical(controller.remote.api, session.api) &&
      controller.remote.reader == session.reader.id &&
      !session.api.isDisplay &&
      session.reader.canAsk &&
      !session.offline &&
      id == book;
}
