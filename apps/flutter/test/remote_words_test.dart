import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/remote.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/remote/bring.dart';
import 'package:wordperch_playground/reader/remote/card.dart';
import 'package:wordperch_playground/reader/remote/parts.dart';
import 'package:wordperch_playground/reader/remote/passage.dart';
import 'package:wordperch_playground/reader/remote/words.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

final _text = SampleNovel().text(SampleNovel().titles[0]);
final _mara = _text.indexOf('Mara held it close');

class _Den {
  int offset = _mara;
  String mode = 'focus';
  bool cards = true, carded = false, deaf = false, told = true;
  bool refuses = false, keeps = false;
  final sent = <String>[];
  final notes = <Json>[];
  int _version = 0;
  String _told = '';

  Json get _tv => {
    'deviceId': 'den',
    'device': 'Den TV',
    'live': true,
    'mode': mode,
    'bookId': 'test',
    'editionId': 'sample-0',
    'title': 'Salt Roads',
    'chapter': '1. The Crossing',
    'section': 0,
    'href': 'a',
    'offset': offset,
    'percent': 3,
    'playing': true,
    'speed': 350,
    'slowest': 150,
    'fastest': 1200,
    'passage': 'Mara held it close as she walked down the path.',
    'passageStart': _mara,
    'passageEnd': _mara + 60,
    'can': [
      ...['open', 'show', 'key', 'settle', 'back', 'forward'],
      ...['speed', 'mode', 'place', 'bookmark'],
      if (cards) 'card',
      if (carded) 'uncard',
    ],
  };

  static http.Response _json(Object body) => http.Response(
    jsonEncode(body),
    200,
    headers: {'content-type': 'application/json'},
  );

  Map<String, Object> get replies => {
    'GET devices/now': () {
      final facts = '$offset $mode $carded';
      if (facts != _told) _version++;
      _told = facts;
      return _json({
        'version': 'v-$_version',
        'devices': [_tv],
      });
    },
    'POST devices/den/commands': (http.BaseRequest request) {
      final body = jsonDecode((request as http.Request).body) as Json;
      final action = body['action'] as String;
      sent.add(action);
      if (refuses) return http.Response(jsonEncode({'code': 'offline'}), 409);
      if (action.startsWith('card:')) carded = !deaf;
      if (action == 'uncard') carded = keeps;
      return http.Response('', 202);
    },
    'POST books/test/word': {
      'definition': 'A way made for walking.',
      'partOfSpeech': 'noun',
    },
    'GET books/test/chapter-people': () => _json({
      'state': told ? 'known' : 'unsure',
      'people': [
        if (told)
          {
            'name': 'Mara Quill',
            'quote': 'Mara counted the ropes twice.',
            'href': 'a',
            'start': 0,
            'end': 20,
            'here': true,
          },
      ],
    }),
    'POST books/test/notes': (http.BaseRequest request) {
      final body = jsonDecode((request as http.Request).body) as Json;
      notes.add(body);
      return _json({...body, 'createdAt': 1, 'updatedAt': 1});
    },
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('the words on the phone never begin with the chapter title', () {
    String heard(String? passage, [String? chapter = '5. A Warm Lantern']) =>
        RemoteNow({
          ..._Den()._tv,
          'passage': passage,
          'chapter': chapter,
        }).heard;
    expect(
      heard('5. A Warm Lantern\n\n\n  Beyond the breakwater\nthe lamps'),
      'Beyond the breakwater the lamps',
    );
    expect(heard('Beyond the breakwater'), 'Beyond the breakwater');
    expect(heard('5. A Warm Lantern'), '5. A Warm Lantern');
    expect(heard('Beyond the lamps', null), 'Beyond the lamps');
    expect(heard(null), isEmpty);
  });

  Future<void> remote(
    WidgetTester tester,
    _Den den,
    Future<void> Function(PhoneTour tour) body, {
    Size screen = const Size(402, 874),
    double textScale = 1,
  }) => PhoneTour.run(
    tester,
    (tour) async {
      showRemote(
        tester.element(find.byType(Scaffold).first),
        tour.session,
        'den',
        'Den TV',
      );
      await tour.settle(30);
      await body(tour);
    },
    screen: screen,
    textScale: textScale,
    replies: den.replies,
    novel: SampleNovel(),
  );

  Future<void> tapWord(PhoneTour tour, String word) async {
    final words = tour.tester.widget<RemoteWords>(find.byType(RemoteWords));
    final painted = find.descendant(
      of: find.byType(RemoteWords),
      matching: find.byWidgetPredicate(
        (it) => it is CustomPaint && it.size.height > 0,
      ),
    );
    final said = words.lines.said, at = said.indexOf(word);
    final box = tour.tester.getRect(painted.last);
    final painting =
        tour.tester.widget<CustomPaint>(painted.last).painter!
            as RemoteWordsPainter;
    final painter = TextPainter(
      text: TextSpan(text: said, style: painting.words.text!.style),
      textDirection: TextDirection.ltr,
    )..layout(maxWidth: box.width);
    final spot = painter
        .getBoxesForSelection(
          TextSelection(baseOffset: at, extentOffset: at + word.length),
        )
        .first
        .toRect()
        .center;
    await tour.tester.tapAt(box.topLeft + spot);
    await tour.settle(24);
  }

  testWidgets('one row of buttons, and Continue on this phone under it', (
    tester,
  ) async {
    for (final (screen, scale) in [
      (const Size(402, 874), 1.0),
      (const Size(360, 740), 1.0),
      (const Size(360, 740), 1.6),
      (const Size(874, 402), 1.0),
    ]) {
      await remote(tester, _Den(), screen: screen, textScale: scale, (
        tour,
      ) async {
        expect(tester.takeException(), isNull);
        final row = [
          for (final one in [
            find.byType(RemotePace),
            find.bySemanticsLabel('Remote'),
            find.bySemanticsLabel('Add bookmark'),
          ])
            tester.getRect(one),
        ];
        final view = tester.widget<ViewButton>(find.byType(ViewButton)).home;
        final bring = tester.getRect(find.byType(BringHere));
        for (final box in row) {
          expect(box.center.dy, view.dy);
          expect(box.right, lessThanOrEqualTo(screen.width - 16));
          expect(box.height, greaterThanOrEqualTo(44));
        }
        expect(view.dx, greaterThanOrEqualTo(38));
        screen.height > screen.width
            ? expect(bring.top, greaterThan(row.first.bottom))
            : expect(bring.left, greaterThan(row.last.right));
      });
    }
  });

  testWidgets('a word of the TV is looked up here, and only shown there when '
      'asked', (tester) async {
    final den = _Den();
    await remote(tester, den, (tour) async {
      await tester.tap(find.textContaining('Mara held it close').first);
      await tour.settle(24);
      expect(find.byType(RemoteWords), findsOneWidget);
      await tapWord(tour, 'path');
      expect(find.text('A way made for walking.'), findsOneWidget);
      expect(find.text('Only on this phone.'), findsOneWidget);
      expect(den.sent, isEmpty);
      den.offset = _text.indexOf('A single lamp');
      await tester.pump(const Duration(seconds: 16));
      await tour.settle(8);
      expect(
        tester.widget<RemoteWords>(find.byType(RemoteWords)).lines.said,
        contains('Mara held'),
      );
      await tester.tap(find.text('Show on TV'));
      await tour.settle(24);
      expect(den.sent, hasLength(1));
      final card = TvCard.read(den.sent.single.substring('card:'.length))!;
      expect(
        (card.title, card.note, card.body),
        ('path', 'noun', 'A way made for walking.'),
      );
      Future<void> hears() async {
        await tester.pump(const Duration(seconds: 16));
        await tour.settle(8);
      }

      expect(find.text('Show on TV'), findsNothing);
      await hears();
      expect(find.text('On the TV'), findsOneWidget);
      expect(find.text('Also on Den TV.'), findsOneWidget);
      expect(find.text('Only on this phone.'), findsNothing);
      final said = tester.widget<Text>(find.text('On the TV'));
      final behind = tester.widget<Container>(
        find
            .ancestor(
              of: find.text('On the TV'),
              matching: find.byType(Container),
            )
            .first,
      );
      final ink = said.style!.color!.computeLuminance();
      final back = (behind.decoration! as BoxDecoration).color!
          .computeLuminance();
      expect((ink - back).abs(), greaterThan(.6));
      expect(
        tester.getSemantics(find.bySemanticsLabel('On the TV')),
        isSemantics(isToggled: true, isButton: true),
      );
      await tester.tap(find.text('On the TV'));
      await tour.settle(8);
      expect(den.sent.last, 'uncard');
      await hears();
      expect(find.text('Show on TV'), findsOneWidget);
      await tester.tap(find.text('Show on TV'));
      await tour.settle(8);
      await hears();
      den.carded = false;
      await hears();
      expect(find.text('Show on TV'), findsOneWidget);
      expect(den.sent, hasLength(3));
      Navigator.of(tester.element(find.text('Show on TV'))).pop();
      await tour.settle(24);
      expect(
        tester.widget<RemoteWords>(find.byType(RemoteWords)).lines.said,
        contains('A single lamp'),
      );
    });
  });

  testWidgets('a card that never came is not said to be there', (tester) async {
    final den = _Den()..deaf = true;
    await remote(tester, den, (tour) async {
      await tester.tap(find.textContaining('Mara held it close').first);
      await tour.settle(24);
      await tapWord(tour, 'path');
      await tester.tap(find.text('Show on TV'));
      await tour.settle(4);
      expect(find.text('On the TV'), findsOneWidget);
      await tester.pump(const Duration(seconds: 6));
      expect(find.text('Show on TV'), findsOneWidget);
    });
  });

  testWidgets('the button follows the press and then the TV', (tester) async {
    final den = _Den();
    await remote(tester, den, (tour) async {
      await tester.tap(find.textContaining('Mara held it close').first);
      await tour.settle(24);
      await tapWord(tour, 'path');
      await tester.tap(find.text('Show on TV'));
      await tester.pump();
      expect(find.text('On the TV'), findsOneWidget);
      await tester.pump(const Duration(seconds: 16));
      await tour.settle(8);
      den.keeps = true;
      await tester.tap(find.text('On the TV'));
      await tester.pump();
      expect(find.text('Show on TV'), findsOneWidget);
      await tester.pump(const Duration(seconds: 6));
      expect(find.text('On the TV'), findsOneWidget);
      den.keeps = false;
      await tester.tap(find.text('On the TV'));
      await tester.pump(const Duration(seconds: 16));
      await tour.settle(8);
      den.refuses = true;
      await tester.tap(find.text('Show on TV'));
      await tour.settle(4);
      expect(find.text('Show on TV'), findsOneWidget);
    });
  });

  testWidgets('the speed is said in full', (tester) async {
    await remote(tester, _Den(), (tour) async {
      expect(find.text('350 a minute'), findsOneWidget);
      expect(find.bySemanticsLabel('350 words a minute'), findsOneWidget);
    });
  });

  testWidgets('a highlight is kept at the place of the word', (tester) async {
    final den = _Den()..cards = false;
    await remote(tester, den, (tour) async {
      await tester.tap(find.textContaining('Mara held it close').first);
      await tour.settle(24);
      await tapWord(tour, 'path');
      expect(find.text('Show on TV'), findsNothing);
      await tester.tap(find.text('Highlight'));
      await tour.settle(24);
      final at = _text.indexOf('path');
      expect(den.notes.single['quote'], 'path');
      expect(
        (den.notes.single['start'], den.notes.single['end']),
        (at, at + 4),
      );
      expect(den.sent, isEmpty);
    });
  });

  testWidgets('a name opens the person, up to where the TV is', (tester) async {
    final den = _Den();
    await remote(tester, den, (tour) async {
      await tester.tap(find.textContaining('Mara held it close').first);
      await tour.settle(24);
      await tapWord(tour, 'Mara');
      expect(find.text('Mara Quill'), findsOneWidget);
      expect(find.text('Mara counted the ropes twice.'), findsOneWidget);
      expect(find.text('Only on this phone.'), findsOneWidget);
      await tester.tap(find.text('All people'));
      await tour.settle(24);
      expect(find.text('People so far'), findsOneWidget);
    });
  });

  testWidgets('a person the book has named since is known at once', (
    tester,
  ) async {
    final den = _Den()..told = false;
    await remote(tester, den, (tour) async {
      await tester.tap(find.textContaining('Mara held it close').first);
      await tour.settle(24);
      den.told = true;
      await tester.pump(const Duration(seconds: 16));
      await tour.settle(8);
      await tapWord(tour, 'Mara');
      expect(find.text('Mara Quill'), findsOneWidget);
    });
  });
}
