import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/bookmarks.dart';
import 'package:wordperch_playground/data/reading_settings.dart';

void main() {
  test(
    'stored keys retain device defaults, book exceptions and Focus at upgrade',
    () async {
      final values = {
        'reader.focusWpm': '480',
        'reader.focusTop': '500',
        'reader.focusWords': '2',
        'reader.textScale': '1.10',
        'reader.theme': 'night',
        'reader.theme@a': 'graphite',
        'reader.spacing@a': 'relaxed',
        'reader.indent@a': 'medium',
        'reader.paragraphs@a': '0.7',
        'reader.indent': '2.25',
        'reader.paragraphs': 'large',
        'reader.font@a': 'inter',
        'reader.focusFont': 'serif',
        'reader.margins@a': '24',
        'reader.theme@b': 'paper',
        'reader.layout@a': 'scroll',
      };
      Future<ReadingSettings> open(String id) => ReadingSettings.open(
        id,
        read: (keys) async => {
          for (final k in keys)
            if (values.containsKey(k)) k: values[k]!,
        },
        write: (delta) async {
          await Future<void>.delayed(Duration.zero);
          delta.forEach((key, value) {
            if (value == null) {
              values.remove(key);
            } else {
              values[key] = value;
            }
          });
        },
      );
      final a = await open('a');
      expect(a.speed, 480);
      expect(a.words, 2);
      expect(a.focusSerif, isTrue);
      expect(a.serif, isFalse);
      expect(a.scale, 1.1);
      expect(a.get('theme'), 'graphite');
      expect(a.inset(30), 24);
      expect(a.spacing, 1.14);
      expect(a.indent, 1.5);
      expect(a.paragraphGap, .7);
      expect(a.customized, isTrue);
      a.set('focusWpm', '450');
      a.set('focusWpm', '400');
      a.set('textScale', '1.25');
      final b = await open('b');
      expect(b.get('theme'), 'paper');
      expect(b.scale, 1.10);
      expect(b.paragraphGap, 1.4);
      expect(b.indent, 2.25);
      expect(b.speed, 400);
      expect(values.containsKey('reader.focusWpm@a'), isFalse);
      expect((await open('a')).scale, 1.25);
      a.reset(promote: true);
      final c = await open('c');
      expect(c.get('theme'), 'graphite');
      expect(c.scale, 1.25);
      expect(c.customized, isFalse);
      expect(c.paragraphGap, .7);
      expect(c.indent, 1.5);
      expect(values['reader.layout'], 'scroll');
      expect(values.containsKey('reader.layout@a'), isFalse);
      expect(c.paged, isFalse);
      expect(c.columns, 2);
      a.set('columns', '1');
      a.set('layout', 'pages');
      final grid = await open('a');
      expect(grid.columns, 1);
      expect(grid.paged, isTrue);
      expect((await open('b')).paged, isFalse);
      expect(values.containsKey('reader.theme@a'), isFalse);
      final other = await open('b');
      expect(other.get('theme'), 'paper');
      other.reset();
      expect((await open('b')).get('theme'), 'graphite');
      expect(() => other.set('session.cookies', 'abc'), throwsArgumentError);
    },
  );
  test('a page turn keeps older choices and is remembered per book', () async {
    final values = {'reader.layout@old': 'pages', 'reader.turn@odd': 'flip'};
    Future<ReadingSettings> open(String id) => ReadingSettings.open(
      id,
      read: (keys) async => {
        for (final k in keys)
          if (values.containsKey(k)) k: values[k]!,
      },
      write: (delta) async =>
          delta.forEach((k, v) => v == null ? values.remove(k) : values[k] = v),
    );
    expect((await open('new')).turn, PageTurn.scroll);
    final old = await open('old');
    expect(old.turn, PageTurn.slide);
    for (final turn in PageTurn.values) {
      old.chooseTurn(turn);
      expect(old.turn, turn);
      expect(old.paged, turn != PageTurn.scroll);
    }
    old.chooseTurn(PageTurn.curl);
    await old.flush();
    expect((await open('old')).turn, PageTurn.curl);
    expect((await open('new')).turn, PageTurn.scroll);
    values['reader.layout@odd'] = 'pages';
    expect((await open('odd')).turn, PageTurn.slide);
  });
  test('a phone uses Slide until its reader chooses Scroll', () async {
    Future<ReadingSettings> open(Map<String, String> saved) =>
        ReadingSettings.open(
          'book',
          read: (keys) async => {for (final k in keys) k: ?saved[k]},
          write: (delta) async => delta.forEach(
            (k, v) => v == null ? saved.remove(k) : saved[k] = v,
          ),
        );
    Future<PageTurn> phone(Map<String, String> saved) async =>
        (await open(saved)).turnOn(phone: true);

    const savedBefore = {
      'welcomed': '1',
      'mode': 'DARK',
      'reader.theme@book': 'sepia',
      'reader.textScale@book': '1.20',
      'reader.margins': '24',
    };
    expect(await phone({}), PageTurn.slide);
    expect(await phone({...savedBefore}), PageTurn.slide);
    expect((await open({...savedBefore})).turn, PageTurn.scroll);
    for (final key in ['reader.layout', 'reader.layout@book']) {
      expect(await phone({...savedBefore, key: 'scroll'}), PageTurn.scroll);
      expect(await phone({...savedBefore, key: 'pages'}), PageTurn.slide);
    }

    final updated = {...savedBefore}, older = {...savedBefore};
    final look = await open(updated)
      ..set('textScale', '1.30');
    await look.flush();
    expect(updated.keys, isNot(contains(startsWith('reader.layout'))));
    expect(await phone(updated), PageTurn.slide);
    look.chooseTurn(PageTurn.scroll);
    await look.flush();
    expect(await phone(updated), PageTurn.scroll);
    expect(older, savedBefore);
  });
  test(
    'private browsing and damaged preferences do not block reading',
    () async {
      final blocked = await ReadingSettings.open(
        null,
        read: (_) async => throw StateError('blocked'),
      );
      expect(blocked.available, isFalse);
      blocked.set('focusWpm', '375');
      expect(blocked.speed, 375);
      final bad = await ReadingSettings.open(
        'a',
        read: (_) async => {
          'reader.focusWpm': '400',
          'reader.focusTop': '300',
          'reader.textScale': 'NaN',
          'reader.focusWords': '10',
          'reader.spacing': '40',
        },
        write: (_) async => throw StateError('full'),
      );
      expect(bad.scale, 1);
      expect(bad.speed, 300);
      expect(bad.spacing, 1);
      expect(bad.words, 1);
      bad.set('theme', 'paper');
      await bad.flush();
      expect(bad.available, isFalse);
    },
  );
  test(
    'bookmark excerpts keep UTF-16 halves together, including at chapter end',
    () {
      final text = '${'x' * 159}🐦${'x' * 159}';
      expect(bookmarkExcerpt(text, 0), 'x' * 159);
      expect(bookmarkExcerpt(text, text.length), 'x' * 159);
      expect(bookmarkExcerpt(text, 159).startsWith('🐦'), isTrue);
      expect(() => bookmarkExcerpt(text, 160), throwsA(anything));
    },
  );
}
