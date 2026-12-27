import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/tv_evening.dart';
import 'support/tv_household.dart';
import 'support/whole_words.dart';

const _names = {'The Harbour novels'};
const _ownNotes = {'The missing bridge\n', 'The missing bridge A map'};
const _largest = 1.3;
const _languages = {
  'English': Locale('en'),
  'Spanish': Locale('es'),
  'the pseudo-locale': Locale('en', 'XA'),
};

final _readers = [
  for (final MapEntry(key: name, value: language) in _languages.entries) ...[
    (name: name, language: language, size: 1.0),
    if (language.countryCode == null)
      (name: '$name at the largest size', language: language, size: _largest),
  ],
];

class Walk {
  Walk(this.couch)
    : words = WholeWords(couch, names: _names, previews: _ownNotes);
  final Couch couch;
  final WholeWords words;

  String get _here => '${couch.lit} ${couch.lit.isEmpty ? '' : couch.place}';

  Future<void> along(Remote key, String page, [int most = 14]) async {
    words.look(page);
    for (var i = 0; i < most; i++) {
      final before = _here;
      await couch.press(key);
      words.look(page);
      if (_here == before) return;
    }
  }

  Future<void> all(String page) async {
    await along(Remote.arrowDown, page);
    await along(Remote.arrowRight, page, 8);
  }

  Future<void> door(int place) async {
    await couch.back();
    await couch.press(Remote.arrowUp, 9);
    await couch.press(Remote.arrowDown, place);
    words.look('Menu');
    await open();
  }

  Future<void> open() async {
    await couch.press(Remote.select);
    await couch.settle(20);
  }

  Future<void> into(String page) async {
    final from = couch.lit;
    await open();
    await all(page);
    await couch.back();
    await couch.settle(6);
    if (from.length == 1 && couch.lit.join() != from.single) {
      words.wrong.add('Back from $page: ${couch.lit}, not $from');
    }
  }

  void whole(Locale language) {
    expect(words.wrong, isEmpty, reason: words.wrong.join('\n'));
    final marked = words.seen.where((said) => said.contains('⟦'));
    expect(marked.length, language.countryCode == null ? 0 : greaterThan(3));
  }
}

void _everywhere(String page, Future<void> Function(Walk walk) body) {
  for (final (:name, :language, :size) in _readers) {
    testWidgets('$page is whole in $name', (tester) async {
      tester.platformDispatcher.localesTestValue = [language];
      addTearDown(tester.platformDispatcher.clearLocalesTestValue);
      await Couch.app(
        tester,
        textScale: size,
        settings: {'ui.language': 'device'},
        (couch) async {
          final walk = Walk(couch);
          await body(walk);
          walk.whole(language);
        },
      );
    });
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  _everywhere('Home', (walk) async {
    await walk.along(Remote.arrowRight, 'Home', 8);
    await walk.couch.holdOk();
    await walk.all('Home, held');
    await walk.couch.back();
    await walk.all('Home');
  });

  _everywhere('Search', (walk) async {
    await walk.door(1);
    await walk.all('Search');
  });

  _everywhere('Library', (walk) async {
    await walk.door(3);
    for (final page in ['Recently Added', 'All Books', 'Series', 'Authors']) {
      final list = walk.couch.lit;
      await walk.along(Remote.arrowRight, page, 8);
      await walk.into('$page, opened');
      await walk.couch.holdOk();
      await walk.all('$page, held');
      await walk.couch.back();
      for (var i = 0; i < 9 && '${walk.couch.lit}' != '$list'; i++) {
        await walk.couch.press(Remote.arrowLeft);
      }
      expect(walk.couch.lit, list);
      await walk.couch.press(Remote.arrowDown);
      await walk.couch.settle(6);
    }
  });

  _everywhere('Chats', (walk) async {
    await walk.door(4);
    await walk.all('Chats');
  });

  _everywhere('Notebook', (walk) async {
    await walk.door(5);
    await walk.along(Remote.arrowDown, 'Notebook');
    await walk.couch.press(Remote.arrowUp, 5);
    await walk.couch.press(Remote.arrowRight);
    await walk.into('A note');
  });

  _everywhere('Settings', (walk) async {
    await walk.door(6);
    for (var i = 0; i < 6; i++) {
      await walk.into('Setting ${i + 1}');
      await walk.couch.press(Remote.arrowDown);
    }
    await walk.along(Remote.arrowDown, 'Settings');
  });

  _everywhere('Account', (walk) async {
    for (final (i, page) in ['Activity', 'What’s new', 'Off'].indexed) {
      await walk.door(0);
      walk.words.look('Account');
      await walk.couch.press(Remote.arrowDown, i == 2 ? 3 : i);
      await walk.open();
      await walk.all(page);
      await walk.couch.back();
    }
  });

  for (final (i, page) in [
    'Contents',
    'Bookmark',
    'Ask',
    'X-Ray',
    'Themes',
    'More',
  ].indexed) {
    _everywhere('Reading with $page', (walk) async {
      await walk.open();
      await walk.couch.press(Remote.arrowDown);
      await walk.couch.press(Remote.arrowLeft, 9);
      await walk.along(Remote.arrowRight, 'The controls', i + 3);
      await walk.open();
      await walk.all(page);
    });
  }

  for (final MapEntry(key: name, value: language) in _languages.entries) {
    testWidgets('who reads and connecting are whole in $name', (tester) async {
      tester.platformDispatcher.localesTestValue = [language];
      addTearDown(tester.platformDispatcher.clearLocalesTestValue);
      final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
      final vault = Shelf()
        ..values['${TvHousehold.server}'] = TvHousehold.cookie(alex);
      await evening(
        tester,
        TvHousehold([alex, sam]),
        vault,
        language: 'device',
        (couch, _) async {
          final walk = Walk(couch);
          await couch.back();
          await couch.press(Remote.arrowUp, 9);
          await walk.open();
          await walk.along(Remote.arrowDown, 'Who’s reading?');
          await walk.open();
          await couch.settle(10);
          await walk.all('Connect');
          walk.whole(language);
        },
      );
    });
  }
}
