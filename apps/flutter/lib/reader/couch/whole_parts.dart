import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/note_page.dart';
import '../../domain/notebook/whole_book.dart';
import '../../domain/notebook_visuals/book_map.dart';
import '../../domain/notebook_visuals/finished_book.dart';
import '../../domain/notebook_visuals/note_source.dart';
import '../../domain/wire_values.dart' show Json;
import '../../kit.dart';
import '../i18n/language.dart';
import '../notebook/visual_words.dart';
import 'panes.dart';
import 'reading.dart';
import 'rows.dart';

typedef OpenSource = VoidCallback? Function(Json origin, String words);

List<CouchPart> wholeParts(
  ReaderStrings words,
  NotePage page,
  OpenSource open,
) => _WholeParts(words, WholeBook(page), open).parts;

class _WholeParts {
  _WholeParts(this.words, this.whole, this.open);
  final ReaderStrings words;
  final WholeBook whole;
  final OpenSource open;
  late final copy = ReaderNotebookCopy(words);

  FinishedBook get book => whole.book;

  CouchPart _part(String key, Widget child) =>
      (key: ValueKey('whole-$key'), child: child);

  List<CouchPart> _section(String key, String title, List<CouchPart> rows) =>
      rows.isEmpty ? const [] : [_part('$key-title', _Heading(title)), ...rows];

  VoidCallback? _go(List<NoteSource> sources, String said) {
    for (final source in sources) {
      final origin = whole.origin(source);
      final go = origin == null ? null : open(origin, said);
      if (go != null) return go;
    }
    return null;
  }

  Widget _said(Statement one, {String? over}) => _Statement(
    one.words,
    over: over,
    where: one.sources.isEmpty ? null : copy.source(one.sources.first),
    run: _go(one.sources, one.words),
  );

  Widget _thing(MapThing thing) {
    final last = book.map.last;
    final ties = [
      for (final tie in book.map.tiesOf(thing.id, last))
        copy.relation(tie.words, tie.other.name),
    ];
    return _Statement(
      thing.moments.last.words,
      over: thing.name,
      where: ties.isEmpty ? null : ties.take(3).join('  ·  '),
      run: _go(thing.moments.last.sources, thing.moments.last.words),
    );
  }

  List<CouchPart> get parts => [
    ..._section('made', copy.madeOfIt, [
      for (final (i, one) in book.made.indexed) _part('made-$i', _said(one)),
    ]),
    ..._section('map', words.couchPeopleAndThings, [
      for (final thing in book.map.things)
        _part('thing-${thing.id}', _thing(thing)),
    ]),
    ..._section('wondered', copy.wondered, [
      for (final one in book.wondered)
        _part('wondered-${one.id}', switch (one.answer) {
          final answer? => _said(answer, over: one.question.words),
          null => _Statement(copy.stillOpen, over: one.question.words),
        }),
    ]),
    ..._section('changed', copy.changedMind, [
      for (final one in book.changed) ...[
        _part(
          'before-${one.id}',
          _said(one.before, over: _titled(one.about, copy.before)),
        ),
        _part(
          'after-${one.id}',
          _said(one.after, over: _titled(one.about, copy.after)),
        ),
      ],
    ]),
    ..._section('meets', copy.meetsAnother, [
      for (final one in book.meets)
        _part('meets-${one.id}', _said(one.how, over: one.title)),
    ]),
    if (book.sparse)
      _part(
        'sparse',
        Padding(
          padding: const EdgeInsets.fromLTRB(
            ReadStep.inset,
            36,
            ReadStep.inset,
            0,
          ),
          child: text(copy.littleToGoOn, CouchText.body, color: muted),
        ),
      ),
  ];

  String _titled(String about, String when) =>
      about.isEmpty ? when : '$about  ·  $when';
}

class _Heading extends StatelessWidget {
  const _Heading(this.title);
  final String title;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(ReadStep.inset, 52, ReadStep.inset, 14),
    child: Semantics(
      header: true,
      child: text(title, CouchText.head, bold: true, tracking: -.6),
    ),
  );
}

class _Statement extends StatelessWidget {
  const _Statement(this.words, {this.over, this.where, this.run});
  final String words;
  final String? over, where;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) {
    final said = Padding(
      padding: const EdgeInsets.symmetric(
        horizontal: ReadStep.inset,
        vertical: 18,
      ),
      child: SizedBox(
        width: double.infinity,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 8,
          children: [
            if (over case final line?)
              text(line, CouchText.body, weight: FontWeight.w700),
            text(words, CouchText.name, height: 1.46),
            if (where case final line?)
              text(line, CouchText.small, color: muted, lines: 2),
          ],
        ),
      ),
    );
    final go = run;
    return go == null
        ? said
        : Press(
            [?over, words, ?where].join('. '),
            go,
            said,
            radius: UiCorner.group,
            grow: false,
          );
  }
}
