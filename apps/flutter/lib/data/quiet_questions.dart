import '../domain/quiet_question.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'catch_ups.dart' show bookLine;
import 'reading_models.dart';

abstract interface class QuietQuestions {
  Future<QuietLine?> look(String book);
  Future<void> answer(String book, String question, int? choice);
  Future<void> shown(String book, String question, String operation);
  Future<void> keepAsking({required bool on});
}

class ServerQuietQuestions implements QuietQuestions {
  ServerQuietQuestions(this.api, this.reader) : _calls = ApiCalls(api);
  final Api api;
  final String reader;
  final ApiCalls _calls;

  @override
  Future<QuietLine?> look(String book) async =>
      quietLine(await _calls.readerChapterQuestion(id: book, reader: reader));

  @override
  Future<void> answer(String book, String question, int? choice) =>
      _calls.readerAnswerChapterQuestion(
        id: book,
        question: question,
        body: wire.ChapterQuestionAnswer(choice: choice),
        reader: reader,
      );

  @override
  Future<void> shown(String book, String question, String operation) =>
      _calls.readerSawChapterQuestion(
        id: book,
        question: question,
        body: wire.ChapterQuestionShown(operationId: operation),
        reader: reader,
      );

  @override
  Future<void> keepAsking({required bool on}) async {
    final models = ReadingModels(api, reader);
    await models.save(await models.read(), {'askAboutChapters': on});
  }
}

QuietLine? quietLine(wire.ChapterQuestions found) => switch (found) {
  wire.ChapterQuestions(:final back?) => QuietBack(
    back.id,
    back.chapter,
    thought: back.thought,
    words: back.text,
    line: bookLine(back.quote),
  ),
  wire.ChapterQuestions(:final ask?) when ask.choices.length == 2 => QuietAsk(
    ask.id,
    ask.chapter,
    ask.text,
    ask.choices,
  ),
  _ => null,
};
