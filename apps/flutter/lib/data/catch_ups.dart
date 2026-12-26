import 'package:uuid/uuid.dart';

import '../domain/catch_up.dart';
import '../domain/returning.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;

abstract interface class CatchUps {
  Future<BookReturn> look(String book);
  Stream<BookReturn> ask(String book);
}

class ServerCatchUps implements CatchUps {
  ServerCatchUps(Api api, this.reader) : _calls = ApiCalls(api);
  final ApiCalls _calls;
  final String reader;

  static const _patience = Duration(seconds: 150);

  @override
  Future<BookReturn> look(String book) async =>
      bookReturn(await _calls.readerCatchUp(id: book, reader: reader));

  @override
  Stream<BookReturn> ask(String book) => _calls
      .readerAskCatchUp(
        id: book,
        body: wire.CatchUpAsk(operationId: const Uuid().v4()),
        reader: reader,
        requestTimeout: _patience,
      )
      .map(bookReturn);
}

DateTime? _at(int? seconds) => seconds == null
    ? null
    : DateTime.fromMillisecondsSinceEpoch(seconds * 1000);

BookReturn bookReturn(wire.BookCatchUp found) => BookReturn(
  lastRead: _at(found.lastReadAt),
  read: Duration(minutes: found.minutesRead),
  again: found.again,
  linesTitle: found.lastLinesTitle,
  stopped: switch (found.place) {
    final place? => (
      href: place.href,
      offset: place.offset,
      chapter: place.chapter,
    ),
    null => null,
  },
  answer: switch (found.state) {
    wire.CatchUpState.unasked => CatchUpAnswer.unasked,
    wire.CatchUpState.making => CatchUpAnswer.making,
    wire.CatchUpState.ready => CatchUpAnswer.ready,
    wire.CatchUpState.none => CatchUpAnswer.none,
    wire.CatchUpState.failed => CatchUpAnswer.failed,
  },
  story: _story(found),
);

HomeReturn? homeReturn(wire.HomeReturning? found) => switch (found?.stopped) {
  final stopped? => HomeReturn(
    stopped: (
      href: stopped.href,
      offset: stopped.offset,
      chapter: stopped.chapter,
    ),
    lastRead: _at(found!.lastReadAt),
    read: Duration(minutes: found.minutesRead),
    again: found.again,
    sentence: found.sentence,
  ),
  null => null,
};

CatchUp _story(wire.BookCatchUp found) {
  final (:plain, :told) = (plain: found.plain, told: found.told);
  return CatchUp(
    chapter: found.place?.chapter,
    lastLines: switch (plain.lastLines) {
      final lines? => bookLine(lines),
      null => null,
    },
    marked: [for (final mark in plain.highlights) bookLine(mark)],
    notes: [
      for (final note in plain.notes)
        CatchUpNote(note.text, bookLine(note.from)),
    ],
    chapters: [
      for (final chapter in plain.chapters)
        (number: chapter.number, title: chapter.title),
    ],
    short: told?.short?.text ?? '',
    now: switch (told?.now) {
      final now? => _item(now.text, now.from),
      null => null,
    },
    open: _items(told?.open),
    path: _items(told?.path),
    present: [
      for (final one in told?.present ?? const <wire.CatchUpPerson>[])
        ?_item(one.text, one.from, name: one.name_),
    ],
    ideas: told?.ideas ?? false,
  );
}

List<CatchUpItem> _items(List<wire.CatchUpLine>? lines) => [
  for (final line in lines ?? const <wire.CatchUpLine>[])
    ?_item(line.text, line.from),
];

CatchUpItem? _item(
  String words,
  List<wire.StudySource> from, {
  String name = '',
}) =>
    from.isEmpty ? null : CatchUpItem(words, bookLine(from.first), name: name);

BookLine bookLine(wire.StudySource source) => BookLine(
  source.quote,
  source.chapter > 0 ? source.chapter : null,
  href: source.href,
  start: source.start,
  end: source.end,
);
