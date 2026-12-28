import 'dart:async';
import 'dart:convert';

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/front/couch/search.dart';
import 'package:wordperch_playground/reader/front/couch/search_field.dart';
import 'package:wordperch_playground/reader/tv_typing.dart';
import 'package:wordperch_playground/ui/couch/keypad.dart';

import 'support/couch.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

http.Response _json(Object value) => http.Response(
  jsonEncode(value),
  200,
  headers: {'content-type': 'application/json'},
);

Map<String, Object?> _found(String term, {int books = 6}) => {
  'query': term,
  'books': [
    for (var i = 1; i <= books; i++)
      {...FrontServer.book(i), 'title': '$term book $i'},
  ],
  'authors': [
    {'id': 'mae', 'name': 'Mae $term', 'books': 4},
  ],
  'series': [
    {'id': 'harbour', 'name': 'The $term', 'books': 3},
  ],
};

Future<void> _search(
  WidgetTester tester,
  Future<void> Function(Couch couch, List<String> asked) body, {
  FutureOr<http.Response> Function(String term)? answer,
  double textScale = 1,
}) {
  final asked = <String>[];
  final server = FrontServer(FrontServer.shelf(12));
  return Couch.app(
    tester,
    textScale: textScale,
    replies: {
      '*': (http.BaseRequest request) async {
        if (request.url.path.endsWith('/search')) {
          final term = request.url.queryParameters['query'] ?? '';
          asked.add(term);
          return await answer?.call(term) ?? _json(_found(term));
        }
        return server.call(
          http.Request(
            request.method,
            Uri.parse('${request.url}'.replaceFirst('/display/', '/')),
          ),
        );
      },
    },
    (couch) async {
      await couch.back();
      await couch.along(Remote.arrowUp, 'Search');
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(CouchSearch), findsOneWidget);
      await body(couch, asked);
    },
  );
}

String _typed(WidgetTester tester) =>
    tester.widget<SearchField>(find.byType(SearchField)).input.text;

void main() {
  setUpAll(PhoneTour.loadFonts);
  testWidgets('Search fits at the largest text', (tester) async {
    await Couch.app(tester, textScale: 1.5, (couch) async {
      await couch.back();
      await couch.along(Remote.arrowUp, 'Search');
      await couch.press(Remote.select);
      await couch.settle();
      await couch.press(Remote.arrowDown, 3);
      await couch.press(Remote.select);
      await couch.settle();
      await couch.press(Remote.arrowRight, 6);
      expect(couch.lit, hasLength(1));
    });
  });

  testWidgets('letters are typed with the focus staying on the key', (
    tester,
  ) async {
    await _search(tester, (couch, asked) async {
      expect(couch.lit, ['a']);
      await couch.press(Remote.select);
      await couch.press(Remote.arrowRight);
      await couch.press(Remote.select);
      expect(couch.lit, ['b']);
      expect(_typed(tester), 'ab');
      await couch.settle();
      expect(asked.last, 'ab');
      expect(couch.lit, ['b']);
      expect(find.textContaining('ab book 1'), findsWidgets);
    });
  });

  testWidgets('books wait on the right before anything is typed', (
    tester,
  ) async {
    await _search(tester, (couch, asked) async {
      expect(asked, isEmpty);
      await couch.press(Remote.arrowRight, 6);
      expect(couch.focused, startsWith('Tide '));
      await couch.press(Remote.arrowLeft);
      expect(couch.lit, ['f']);
    });
  });

  testWidgets('what is being read comes first, then what is new', (
    tester,
  ) async {
    await _search(tester, (couch, asked) async {
      final reading = tester.getTopLeft(find.text('Continue Reading'));
      final added = tester.getTopLeft(find.text('Recently Added'));
      expect(added.dy, greaterThan(reading.dy));
      await couch.press(Remote.arrowRight, 6);
      final first = couch.focused;
      await couch.press(Remote.arrowDown);
      await couch.settle();
      expect(couch.lit, hasLength(1));
      expect(couch.focused, startsWith('Tide '));
      expect(couch.focused, isNot(first));
      await couch.press(Remote.arrowUp);
      await couch.settle();
      expect(couch.lit, [first]);
    });
  });

  testWidgets('edges lead to the results, the menu and back to the key', (
    tester,
  ) async {
    await _search(tester, (couch, _) async {
      await couch.press(Remote.select);
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.arrowRight, 5);
      expect(couch.lit, ['l']);
      await couch.settle();
      await couch.press(Remote.arrowRight);
      expect(couch.focused, contains('book 1'));
      await couch.press(Remote.arrowRight, 2);
      final second = couch.focused;
      await couch.press(Remote.arrowLeft);
      expect(couch.focused, isNot(second));
      await couch.press(Remote.arrowLeft);
      expect(couch.lit, ['l']);
      await couch.press(Remote.arrowLeft, 5);
      expect(couch.lit, ['g']);
      await couch.press(Remote.arrowLeft);
      expect(couch.lit, ['Search']);
      await couch.press(Remote.arrowRight);
      expect(couch.lit, ['g']);
    });
  });

  testWidgets('up and down keep the column across the short row', (
    tester,
  ) async {
    await _search(tester, (couch, _) async {
      await couch.press(Remote.arrowRight, 5);
      expect(couch.lit, ['f']);
      await couch.press(Remote.arrowDown, 4);
      expect(couch.lit, ['Clear']);
      await couch.press(Remote.arrowUp);
      expect(couch.lit, ['x']);
      await couch.press(Remote.arrowUp, 4);
      expect(couch.lit, ['abc']);
      await couch.press(Remote.arrowRight);
      expect(couch.lit, ['123']);
      await couch.press(Remote.arrowDown);
      expect(couch.lit, ['5']);
    });
  });

  testWidgets('holding delete goes on deleting', (tester) async {
    await _search(tester, (couch, asked) async {
      await couch.press(Remote.select, 5);
      expect(_typed(tester), 'aaaaa');
      await couch.press(Remote.arrowRight, 2);
      await couch.press(Remote.arrowDown, 4);
      expect(couch.lit, ['Delete']);
      await couch.hold(Remote.select, 60);
      await couch.settle();
      expect(_typed(tester), isEmpty);
      expect(couch.lit, ['Delete']);
      expect(find.textContaining('book 1'), findsNothing);
    });
  });

  testWidgets('a slow answer never replaces a newer one', (tester) async {
    final slow = Completer<http.Response>();
    await _search(
      tester,
      answer: (term) => term == 'aa' ? slow.future : _json(_found(term)),
      (couch, asked) async {
        await couch.press(Remote.select);
        await couch.settle();
        expect(find.textContaining('a book 1'), findsWidgets);
        await couch.press(Remote.select);
        await couch.settle();
        expect(asked.last, 'aa');
        expect(find.textContaining('a book 1'), findsWidgets);
        await couch.press(Remote.select);
        await couch.settle();
        expect(find.textContaining('aaa book 1'), findsWidgets);
        slow.complete(_json(_found('late')));
        await couch.settle();
        expect(find.textContaining('late book'), findsNothing);
        expect(find.textContaining('aaa book 1'), findsWidgets);
        expect(couch.lit, ['a']);
      },
    );
  });

  testWidgets('a phone and a keyboard type while a key has the focus', (
    tester,
  ) async {
    await _search(tester, (couch, asked) async {
      final typing = TvTyping()..start();
      addTearDown(typing.dispose);
      final field = typing.value;
      expect(field, isNotNull);
      expect(field!.label, isNotEmpty);
      typing.write(field.id, 'river');
      await couch.settle();
      expect(_typed(tester), 'river');
      expect(asked.last, 'river');
      expect(couch.lit, ['a']);
      await tester.sendKeyEvent(Remote.keyS, character: 's');
      await tester.sendKeyEvent(Remote.keyT, character: 't');
      await tester.sendKeyEvent(Remote.backspace);
      await couch.settle();
      expect(_typed(tester), 'rivers');
      expect(couch.lit, ['a']);
    });
  });

  for (final (language, space, clear) in [
    ('en', 'SPACE', 'CLEAR'),
    ('es', 'ESPACIO', 'BORRAR'),
  ]) {
    for (final scale in [1.0, 1.3]) {
      testWidgets('$space and $clear are one readable size at $scale', (
        tester,
      ) async {
        await _search(tester, textScale: scale, (couch, _) async {
          StyleScope.of(
            tester.element(find.byType(CouchKeypad)),
          )!.change((settings) => settings.setLanguage(language));
          await couch.settle();
          double drawn(String words) {
            final face = find.descendant(
              of: find.byType(CouchKeypad),
              matching: find.text(words),
            );
            final line = tester.renderObject<RenderParagraph>(face);
            final shrunk = tester.getRect(face).height / line.size.height;
            return line.textScaler.scale(line.text.style!.fontSize!) *
                shrunk *
                tester.view.devicePixelRatio;
          }

          for (final key in ['a', space, clear]) {
            if (key != 'a') await couch.press(Remote.arrowDown, 5);
            if (key == clear) await couch.press(Remote.arrowRight, 2);
            final sizes = [drawn(space), drawn(clear), drawn('abc')];
            expect(sizes[0], closeTo(sizes[1], .01));
            expect(sizes, everyElement(greaterThanOrEqualTo(24)));
          }
          expect(couch.focused.toUpperCase(), clear);
        });
      });
    }
  }

  testWidgets('Play does nothing in Search', (tester) async {
    await _search(tester, (couch, _) async {
      await couch.press(Remote.mediaPlayPause);
      await couch.settle();
      expect(find.byType(CouchKeypad), findsOneWidget);
      expect(couch.lit, ['a']);
    });
  });

  testWidgets('the tabs narrow the results and chips complete the word', (
    tester,
  ) async {
    await _search(tester, (couch, _) async {
      await couch.press(Remote.select, 2);
      await couch.settle();
      await couch.press(Remote.arrowRight, 6);
      expect(couch.focused, contains('book 1'));
      await couch.press(Remote.arrowUp);
      expect(couch.lit, ['Top Results']);
      await couch.press(Remote.arrowRight, 3);
      expect(couch.lit, ['Authors']);
      await couch.settle();
      expect(find.textContaining('book 5'), findsNothing);
      await couch.press(Remote.arrowDown);
      expect(couch.focused, startsWith('Mae aa'));
      await couch.press(Remote.arrowUp, 2);
      final chip = couch.focused;
      await couch.press(Remote.select);
      await couch.settle();
      expect(_typed(tester), chip);
      expect(couch.lit, hasLength(1));
    });
  });
}
