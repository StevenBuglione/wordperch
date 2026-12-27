import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/data/plays_here.dart';
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/front/couch/chapters.dart';
import 'package:wordperch_playground/reader/front/couch/details.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/ui/couch/panel.dart';

import 'support/couch.dart';
import 'support/pictures.dart';

Json _chapter(int number, {String? title}) => {
  'href': 'c$number',
  'index': number,
  'length': 1000,
  'chapter': number,
  'words': 2500,
  'minutes': 10,
  'title': title ?? 'Chapter $number',
};

Json _book({List<Json> contents = const [], int percent = 40}) => {
  'canRead': true,
  'book': {
    'id': 'b',
    'library': 'Books',
    'title': 'The Long Shore',
    'author': 'A. Writer',
    'chapter': 7,
    'chapters': 12,
    'progressPercent': percent,
    'words': 30000,
    'chapterWordsLeft': 1250,
  },
  'about': {'summary': 'A shore, and who lives on it.', 'year': 1999},
  'sections': [
    for (var i = 1; i <= 12; i++)
      _chapter(i, title: i == 8 ? 'The Tide' : null),
  ],
  'contents': contents,
};

void main() {
  Future<(Couch, List<String>)> open(
    WidgetTester tester,
    Json json, {
    bool doors = true,
    bool again = false,
  }) async {
    final did = <String>[];
    final session = LibrarySession(
      Access(
        Api(
          Uri.parse('http://localhost'),
          client: MockClient((_) async => http.Response('{}', 404)),
        ),
        browser: false,
      ),
      ReaderIdentity.fromJson({'id': 'r', 'name': 'Reader', 'role': 'reader'}),
    );
    if (again) {
      session.readAgain = (book, {way}) => did.add('again ${way?.name}');
    }
    final details = Details.fromJson(json);
    final couch = await Couch.page(
      tester,
      CouchBook(
        session,
        details.book,
        Future.value(details),
        read: (_) => did.add('read'),
        listen: (_) => did.add('listen'),
        section: did.add,
        more: (_, doors) => did.addAll(doors.map((one) => one.name)),
        open: (_) {},
        retry: () {},
        writer: doors ? (_) {} : null,
        series: doors
            ? (details) => details.series['id'] == null ? null : () {}
            : null,
      ),
    );
    return (couch, did);
  }

  Finder card(String words) =>
      find.descendant(of: find.byType(ChapterCard), matching: find.text(words));

  testWidgets('the book page starts on Listen, then the chapter being read', (
    tester,
  ) async {
    final (couch, did) = await open(tester, _book());
    expect(couch.focused, 'Listen, 7m');
    expect(find.text('A shore, and who lives on it.'), findsOneWidget);
    expect(find.textContaining('30,000 words'), findsOneWidget);
    await couch.press(Remote.select);
    expect(did, ['listen']);
    await couch.press(Remote.arrowDown);
    await couch.settle();
    expect(couch.focused, 'Chapter 7');
    final place = couch.place, scale = tester.view.devicePixelRatio;
    expect(place.left * scale, closeTo(80, 2));
    expect(place.top * scale, closeTo(296, 6));
    expect(card('READING NOW'), findsOneWidget);
    expect(card('NEXT'), findsOneWidget);
    expect(card('The Tide'), findsOneWidget);
    expect(card('5m'), findsOneWidget);
    await couch.press(Remote.arrowRight);
    await couch.press(Remote.select);
    expect(did.last, 'c8');
    await couch.press(Remote.arrowUp);
    expect(couch.lit, hasLength(1));
    expect(couch.focused, isNot(startsWith('Chapter')));
  });

  testWidgets('a finished book says when, and offers a new reading', (
    tester,
  ) async {
    final json = _book(percent: 100);
    final ended = DateTime(DateTime.now().year, 1, 2, 12);
    json['book'] = {
      ...json['book'] as Json,
      'finishedAt': ended.millisecondsSinceEpoch ~/ 1000,
    };
    final (couch, did) = await open(tester, json, again: true);
    await takePicture(tester, 'tv');
    expect(find.textContaining('Finished Jan 2'), findsOneWidget);
    expect(couch.focused, 'Listen Again');
    await couch.press(Remote.select);
    await couch.press(Remote.arrowRight);
    expect(couch.focused, 'Read Again');
    await couch.press(Remote.select);
    expect(did, ['again listen', 'again focus']);
  });

  testWidgets('a chapter of a recording plays', (tester) async {
    final json = _book();
    json['book'] = {
      ...json['book'] as Json,
      'recording': {'id': 'a', 'alone': true, 'playable': true, 'latest': true},
    };
    await open(tester, json);
    expect(card('PLAYING NOW'), findsOneWidget);
    expect(card('READING NOW'), findsNothing);
  });

  testWidgets('a recording this TV cannot play says so instead of Listen', (
    tester,
  ) async {
    addTearDown(() => unheardFormats.value = const {});
    unheardFormats.value = {'ogg'};
    final json = _book();
    json['book'] = {
      ...json['book'] as Json,
      'recording': {
        'id': 'a',
        'alone': true,
        'playable': true,
        'format': 'ogg',
        'latest': true,
      },
    };
    final (_, did) = await open(tester, json);
    expect(find.textContaining('in the Ogg format'), findsOneWidget);
    expect(find.textContaining('Listen'), findsNothing);
    expect(did, isEmpty);
  });

  testWidgets('a book with parts has a tab for each', (tester) async {
    Json line(String title, int depth, int at) => {
      'title': title,
      'depth': depth,
      'href': 'c$at',
      'offset': 0,
    };
    final (couch, did) = await open(
      tester,
      _book(
        contents: [
          line('Part One', 0, 1),
          for (var i = 1; i < 6; i++) line('$i', 1, i),
          line('Part Two', 0, 6),
          for (var i = 6; i < 13; i++) line('$i', 1, i),
        ],
      ),
    );
    await couch.press(Remote.arrowDown);
    await couch.settle();
    expect(couch.focused, 'Part One');
    await couch.press(Remote.arrowDown);
    await couch.settle();
    expect(couch.focused, 'Chapter 7');
    await couch.press(Remote.arrowUp);
    await couch.along(Remote.arrowLeft, 'Part One', most: 2);
    await couch.press(Remote.select);
    await couch.press(Remote.arrowDown);
    await couch.settle();
    expect(couch.focused, 'Chapter 1');
    await couch.press(Remote.select);
    expect(did, ['c1']);
  });

  testWidgets('About is as tall as its words and tells the same length', (
    tester,
  ) async {
    final (couch, _) = await open(tester, _book());
    expect(find.textContaining('About 2 hours'), findsOneWidget);
    for (var i = 0; i < 6 && couch.focused != 'About this book'; i++) {
      await couch.press(Remote.arrowRight);
    }
    expect(couch.focused, 'About this book');
    await couch.press(Remote.select);
    await couch.settle();
    final panel = find.byType(CouchPages);
    expect(panel, findsOneWidget);
    expect(
      find.descendant(
        of: panel,
        matching: find.textContaining('about 2 hours'),
      ),
      findsOneWidget,
    );
    final words = find.descendant(of: panel, matching: find.byType(Column));
    final padding = tester.widget<CouchPages>(panel).padding.vertical;
    expect(
      tester.getSize(panel).height,
      closeTo(tester.getSize(words.first).height + padding, 1),
    );
    await tester.binding.handlePopRoute();
    await couch.settle();
    expect(couch.focused, 'About this book');
  });

  testWidgets('a book nobody began marks no chapter', (tester) async {
    final (couch, _) = await open(tester, _book(percent: 0));
    await couch.press(Remote.arrowDown);
    await couch.settle();
    expect(couch.focused, 'Chapter 1');
    expect(card('READING NOW'), findsNothing);
    expect(card('READ'), findsNothing);
    expect(card('10m'), findsWidgets);
  });

  testWidgets('A book says when it first came out, never the edition’s year', (
    tester,
  ) async {
    final (couch, _) = await open(tester, _book());
    await couch.settle();
    expect(find.textContaining('1999'), findsNothing);
    final known = _book();
    (known['book'] as Json)['firstPublished'] = 1861;
    final (later, _) = await open(tester, known);
    await later.settle();
    expect(find.textContaining('1861'), findsWidgets);
    expect(find.textContaining('1999'), findsNothing);
  });

  testWidgets('Details lists only what is known about the book', (
    tester,
  ) async {
    final json = _book()
      ..['about'] = {
        'year': 1999,
        'language': 'en',
        'pages': 1204,
        'genres': ['Sea', 'Letters'],
      };
    final couch = await Couch.page(
      tester,
      CouchDetails(Details.fromJson(json)),
    );
    await couch.settle();
    for (final line in [
      'A. Writer',
      '1999',
      'English',
      '1,204',
      'Sea, Letters',
    ]) {
      expect(find.text(line), findsOneWidget, reason: line);
    }
    expect(find.text('ISBN'), findsNothing);
    expect(find.text('Series'), findsNothing);
  });

  testWidgets('More leads to the author and the series when there is one', (
    tester,
  ) async {
    Future<List<String>> told(Json json, {bool doors = true}) async {
      final (couch, did) = await open(tester, json, doors: doors);
      await couch.along(Remote.arrowRight, 'More', most: 4);
      await couch.press(Remote.select);
      await tester.pumpWidget(const SizedBox());
      return did;
    }

    final series = {
      ..._book(),
      'series': {'id': 4, 'name': 'Shores', 'books': <Json>[]},
    };
    expect(await told(series), [
      'By A. Writer',
      'Shores series',
      'Book details',
    ]);
    expect(await told(_book()), ['By A. Writer', 'Book details']);
    expect(await told(series, doors: false), ['Book details']);
  });
}
