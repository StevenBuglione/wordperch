import 'dart:async';
import 'api.dart';
import 'api/models.g.dart' show AskRequest;
import '../domain/book_answer.dart';

const passageQuestion =
    'Explain the first passage in plain language. Why does it matter?';

/// A single round on the original book endpoint. Never sends a draft note,
/// a selection, or the contents of the user's conversation.
class BookQuestions {
  const BookQuestions(this.api, this.reader, this.book);
  final Api api;
  final String reader, book;

  Future<BookAnswer> explain(String note, Completer<void> stop) {
    if (note.isEmpty || note.length > 256) {
      throw const ApiFailure(400, 'invalid_question');
    }
    return _send(AskRequest(question: passageQuestion, noteId: note), stop);
  }

  Future<BookAnswer> ask(
    String question,
    String operation,
    Completer<void> stop, {
    String? previous,
    String? choice,
  }) {
    return _send(
      AskRequest(
        question: question,
        previous: previous,
        choice: choice,
        operationId: operation,
      ),
      stop,
    );
  }

  Future<BookAnswer> _send(AskRequest body, Completer<void> stop) async {
    if (stop.isCompleted) throw const ApiFailure(0, 'cancelled');
    final result = await api.call(
      Operation.readerAsk,
      path: {'id': book},
      reader: reader,
      body: body.toJson(),
      cancellation: stop,
      requestTimeout: const Duration(seconds: 90),
    );
    if (stop.isCompleted) throw const ApiFailure(0, 'cancelled');
    try {
      return BookAnswer.fromJson(result.object, body.question);
    } on TypeError {
      throw const ApiFailure(422, 'study_unchecked');
    } on FormatException {
      throw const ApiFailure(422, 'study_unchecked');
    }
  }
}
