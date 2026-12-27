import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/front/home_page.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

Map<String, Object?> _book(int id, {int percent = 0}) => {
  'id': '$id',
  'title': 'Tide $id',
  'author': 'Mae Linden',
  'library': 'Books',
  'progressPercent': percent,
  'coverPath': '/x',
  'coverState': 'none',
  'words': 40000,
  if (percent > 0) ...{'chapter': 9, 'chapterWordsLeft': 4500},
};

Map<String, Object?> _row(String id, String title, String why, int from) => {
  'id': id,
  'title': title,
  'why': why,
  'books': [for (var i = from; i < from + 3; i++) _book(i)],
};

FrontServer _server() => FrontServer(
  [
    for (final book in FrontServer.shelf(40))
      {...book, 'number': book['id'] == '1' ? 1 : null},
  ],
  minutes: const [22, 48, 74, 0, 18, 31, 12],
  home: {
    'featured': _book(1, percent: 41),
    'reading': [_book(1, percent: 41), _book(2, percent: 60)],
    'upNext': [_book(3)],
    'books': [for (var i = 1; i <= 20; i++) _book(i)],
    'highlight': {
      'id': 'n',
      'quote': 'Tide 7',
      'bookId': '7',
      'bookTitle': 'Tide 7',
      'createdAt': 1710000000,
    },
    'shelves': [
      _row('borrowed', 'Borrowed', 'Lent to you', 21),
      _row('series', 'Next in your series', 'What comes next', 24),
      _row('authors', 'Unread from authors you finish', 'By writers', 27),
      _row('short', 'Short reads for tonight', 'Under two hours', 30),
      _row('shelf', 'Back on your shelf', 'Not opened lately', 33),
      _row('because', 'Because you read Tide 2', 'Like the last', 36),
      _row('season', 'For winter evenings', "It's winter", 39),
      _row('season', 'Holiday reads', 'Christmas is on December 25', 42),
      _row('season', 'Holiday reads', "It's still the holidays", 42),
      _row('season', 'A fresh start', "It's a new year", 45),
    ],
  },
  found: {
    'books': [for (var i = 1; i <= 9; i++) FrontServer.book(i)],
    'series': <Object>[],
    'authors': <Object>[],
  },
);

const _names = ['Mae Linden', 'The Quiet Coast', 'The Harbour', 'Tide', 'Lee'];

String _left(String shown) {
  var rest = shown;
  final bracketed = RegExp('⟦[^⟦⟧]*⟧');
  while (bracketed.hasMatch(rest)) {
    rest = rest.replaceAll(bracketed, '');
  }
  for (final name in _names) {
    rest = rest.replaceAll(name, '');
  }
  return rest;
}

Map<String, String> _catalog(String folder) {
  final line = RegExp(r'<string name="(\w+)">([^<]*)</string>');
  return {
    for (final file in Directory('i18n/screens/$folder').listSync())
      if (file is File)
        for (final row in line.allMatches(file.readAsStringSync()))
          row[1]!: row[2]!,
  };
}

Future<Set<String>> _read(WidgetTester tester, String language) async {
  final seen = <String>{};
  void look() {
    for (final element in find.byType(Text).hitTestable().evaluate()) {
      if ((element.widget as Text).data case final said?) seen.add(said);
    }
    for (final element in find.byType(Semantics).hitTestable().evaluate()) {
      if ((element.widget as Semantics).properties.label case final said?) {
        seen.add(said);
      }
    }
  }

  Future<void> down(PhoneTour tour) async {
    look();
    for (var i = 0; i < 12; i++) {
      await tester.dragFrom(const Offset(200, 560), const Offset(0, -380));
      await tour.settle(3);
      look();
    }
    await tester.dragFrom(const Offset(200, 300), const Offset(0, 9000));
    await tour.settle();
  }

  final words = _catalog(language == 'es' ? 'values-es' : 'values-en-rXA');
  await PhoneTour.run(
    tester,
    screen: const Size(402, 874),
    replies: {'*': _server().call},
    (tour) async {
      StyleScope.of(
        tester.element(find.byType(FrontHome)),
      )!.change((s) => s.setLanguage(language));
      await tour.settle();
      expect(find.byType(FrontHome), findsOneWidget);
      await down(tour);
      for (final page in ['library_series', 'library_authors']) {
        await tour.tap(words['app_tab_library']!);
        await down(tour);
        await tour.tapStarting(words[page]!);
        await down(tour);
        await tour.tapStarting(
          page == 'library_series' ? 'The Harbour, ' : 'Mae Linden, ',
        );
        await down(tour);
        await tester.binding.handlePopRoute();
        await tour.settle();
        await tester.binding.handlePopRoute();
        await tour.settle();
      }
      await tour.tap(words['app_tab_search']!);
      await down(tour);
      await tester.enterText(find.byType(TextField).hitTestable(), 'zephyrs');
      await tour.settle();
      await down(tour);
    },
  );
  return seen;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('the five pages say nothing outside the word lists', (
    tester,
  ) async {
    final seen = await _read(tester, 'en-XA');
    final loose = [
      for (final said in seen)
        if (_left(said).contains(RegExp('[A-Za-z]{2}'))) said,
    ];
    expect(seen.length, greaterThan(60));
    expect(loose, isEmpty);
  });

  testWidgets('nothing stays in English when the app is in Spanish', (
    tester,
  ) async {
    final seen = await _read(tester, 'es');
    final english = _catalog('values'), spanish = _catalog('values-es');
    final own = {...spanish.values};
    final kept = {
      for (final MapEntry(:key, :value) in english.entries)
        if (spanish[key] != value && !own.contains(value)) value,
    };
    expect(seen.where(kept.contains), isEmpty);
  });
}
