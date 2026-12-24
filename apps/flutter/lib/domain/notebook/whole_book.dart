import 'package:collection/collection.dart';

import '../notebook_visuals/book_map.dart';
import '../notebook_visuals/finished_book.dart';
import '../notebook_visuals/note_source.dart';
import '../wire_values.dart' show Json, items;
import 'block.dart';
import 'note_page.dart';

enum _Part {
  made,
  thing,
  tie,
  wondered,
  changed,
  meets;

  static _Part? of(PageBlock block) =>
      values.where((part) => part.name == block.fields['part']).firstOrNull;
}

class WholeBook {
  WholeBook._(this.page);

  factory WholeBook(NotePage page) {
    final whole = WholeBook._(page);
    whole._read();
    return whole;
  }

  static bool fits(NotePage page) =>
      page.card.kind == PageKind.book &&
      page.blocks.any((block) => _Part.of(block) != null);

  static ({List<String> names, int? chapter})? about(PageBlock block) {
    final names = switch (_Part.of(block)) {
      _Part.thing => [_words(block, 'name')],
      _Part.tie => [_words(block, 'one'), _words(block, 'other')],
      _Part.changed => [_words(block, 'about')],
      _Part.meets => [_words(block, 'title')],
      _Part.made || _Part.wondered || null => const <String>[],
    }.where((name) => name.isNotEmpty).toList();
    return names.isEmpty
        ? null
        : (names: names, chapter: _number(block.fields['chapter']));
  }

  final NotePage page;
  final _origins = <NoteSource, Json>{};
  late final FinishedBook book;

  Json? origin(NoteSource source) => _origins[source];

  void _read() {
    final made = <Statement>[];
    final things = <String, MapThing>{};
    final ties = <MapTie>[];
    final wondered = <Wondered>[];
    final meets = <BookMeeting>[];
    final sides = <String, Map<String, PageBlock>>{};
    var notes = 0;
    for (final block in page.blocks) {
      if (block.text.trim().isEmpty) continue;
      if (block.fields['kept'] case final num kept) notes = kept.toInt();
      final part = _Part.of(block);
      final chapter = _number(block.fields['chapter']);
      switch (part) {
        case _Part.thing when chapter != null:
          final name = _words(block, 'name');
          final before = things[_same(name)];
          things[_same(name)] = MapThing(
            id: _same(name),
            name: before?.name ?? name,
            kind: before?.kind ?? _kind(block.fields['thing']),
            moments: [
              ...?before?.moments,
              ThingMoment(
                chapter,
                block.text,
                sources: _from(block),
                gone: block.fields['ends'] == true,
              ),
            ],
          );
        case _Part.tie when chapter != null:
          ties.add(
            MapTie(_same(_words(block, 'one')), _same(_words(block, 'other')), [
              block.fields['ends'] == true
                  ? TieMoment.ends(chapter)
                  : TieMoment(chapter, block.text, sources: _from(block)),
            ]),
          );
        case _Part.wondered:
          wondered.add(
            Wondered(block.id, _said(block), answer: _answer(block)),
          );
        case _Part.changed:
          (sides[_words(block, 'pair')] ??= {})[_words(block, 'side')] = block;
        case _Part.meets when _words(block, 'title').isNotEmpty:
          meets.add(
            BookMeeting(
              block.id,
              _words(block, 'book'),
              _words(block, 'title'),
              _said(block),
            ),
          );
        case _:
          if (block.typed) made.add(_said(block));
      }
    }
    book = FinishedBook(
      notes: notes,
      made: made,
      map: BookMap(things.values.toList(), ties),
      wondered: wondered,
      meets: meets,
      changed: [
        for (final MapEntry(key: pair, value: both) in sides.entries)
          if ((both['before'], both['after']) case (
            final before?,
            final after?,
          ))
            ChangedMind(
              pair,
              _words(before, 'about'),
              _said(before),
              _said(after),
            ),
      ],
    );
  }

  Statement _said(PageBlock block) => Statement(
    block.text,
    sources: _from(block),
    mine: !block.byAgent || block.fields['own'] == true,
  );

  Statement? _answer(PageBlock block) {
    if (block.answer.trim().isEmpty) return null;
    final given = switch (block.fields['answered']) {
      final Json given => given,
      _ => const <String, dynamic>{},
    };
    return Statement(
      block.answer,
      sources: _sources(
        items(given, 'sources'),
        given['pages'],
        _number(given['chapter']),
      ),
      mine: !block.byAgent,
    );
  }

  List<NoteSource> _from(PageBlock block) => _sources(
    block.sources,
    block.fields['pages'],
    _number(block.fields['chapter']),
    own: block.fields['own'] == true,
  );

  List<NoteSource> _sources(
    List<Json> sources,
    Object? pages,
    int? chapter, {
    bool own = false,
  }) {
    final found = <NoteSource>[];
    for (final source in sources) {
      final id = source['id'] as String?;
      final spot = '${source['href']}#${source['start']}';
      final origin = switch (source['kind']) {
        'message' => NoteOrigin.asked,
        'passage' => NoteOrigin.book,
        _ when own || source['href'] == null => NoteOrigin.wrote,
        _ => NoteOrigin.highlighted,
      };
      final one = NoteSource(
        '${source['kind']}:${id ?? spot}',
        origin,
        chapter: _number(source['chapter']),
      );
      _origins[one] = source;
      found.add(one);
    }
    if (pages case final List<dynamic> pages when found.isEmpty) {
      for (final id in pages.whereType<String>()) {
        final one = NoteSource('page:$id', NoteOrigin.wrote, chapter: chapter);
        _origins[one] = {'kind': 'page', 'id': id};
        found.add(one);
      }
    }
    return found;
  }
}

String _words(PageBlock block, String field) => switch (block.fields[field]) {
  final String words => words.trim(),
  _ => '',
};

String _same(String name) =>
    name.toLowerCase().split(RegExp(r'\s+')).whereNot((w) => w == '').join(' ');

int? _number(Object? value) => value is num ? value.toInt() : null;

ThingKind _kind(Object? wire) =>
    ThingKind.values.where((kind) => kind.name == wire).firstOrNull ??
    ThingKind.thing;
