import 'package:uuid/uuid.dart';

import '../domain/catch_up.dart';
import '../domain/test_me.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'catch_ups.dart';

abstract interface class TestRounds {
  Future<TestRound?> round(String book);
  Stream<TestJudged> judge(
    String book, {
    required String round,
    required String question,
    required String said,
  });
}

class ServerTestRounds implements TestRounds {
  ServerTestRounds(Api api, this.reader) : _calls = ApiCalls(api);
  final ApiCalls _calls;
  final String reader;

  static const _patience = Duration(seconds: 150);

  @override
  Future<TestRound?> round(String book) async =>
      testRound(await _calls.readerTestMe(id: book, reader: reader));

  @override
  Stream<TestJudged> judge(
    String book, {
    required String round,
    required String question,
    required String said,
  }) => _calls
      .readerJudgeTestMe(
        id: book,
        body: wire.TestJudge(
          operationId: const Uuid().v4(),
          round: round,
          question: question,
          said: said,
        ),
        reader: reader,
        requestTimeout: _patience,
      )
      .map(_judged);
}

TestRound? testRound(wire.TestRound found) => TestRound.of(
  found.round,
  [for (final question in found.questions) _question(question)],
  [
    for (final chapter in found.chapters)
      (number: chapter.number, title: chapter.title ?? ''),
  ],
);

TestQuestion _question(wire.TestQuestion found) => TestQuestion(
  id: found.id,
  kind: switch (found.kind) {
    wire.TestKind.order => TestKind.order,
    wire.TestKind.voice => TestKind.voice,
    wire.TestKind.place => TestKind.place,
    wire.TestKind.words => TestKind.words,
  },
  from: bookLine(found.from),
  choices: [
    for (final choice in found.choices)
      TestChoice(choice.id, choice.text, chapter: choice.chapter),
  ],
  answer: found.answer,
  lit: switch (found.lit) {
    final lit? => (lit.start, lit.end),
    null => (0, 0),
  },
  ask: found.prompt ?? '',
  about: found.chapter,
  judged: found.judged ?? false,
);

TestJudged _judged(wire.TestJudged found) => TestJudged(
  switch (found.state) {
    wire.TestJudging.making => JudgedState.making,
    wire.TestJudging.ready => JudgedState.ready,
    wire.TestJudging.none || wire.TestJudging.failed => JudgedState.none,
  },
  covered: _points(found.covered),
  left: _points(found.left),
);

List<CatchUpItem> _points(List<wire.CatchUpLine>? lines) => [
  for (final line in lines ?? const <wire.CatchUpLine>[])
    if (line.from.isNotEmpty) CatchUpItem(line.text, bookLine(line.from.first)),
];
