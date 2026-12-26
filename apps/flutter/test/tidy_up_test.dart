import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/admin/match_cover.dart';
import 'package:wordperch_playground/reader/server/settings_list.dart';

import 'support/phone_tour.dart';
import 'support/tidy_up.dart';

class _Server {
  _Server(this.suggestions);
  List<Json> suggestions, done = const [];
  final calls = <String>[];
  Json? newer;

  http.Response? answer(http.BaseRequest request) {
    final path = request.url.path.replaceFirst(RegExp('.*/admin/'), '');
    if (!path.startsWith('tidy')) return null;
    if (request.method != 'GET') {
      final body = (request as http.Request).body;
      calls.add('${request.method} $path $body'.trim());
      if (newer case final next?) {
        suggestions = [next];
        newer = null;
        return _said({'code': 'suggestion_changed'}, 409);
      }
      _follow(path, body);
    }
    return _said(tidy(suggestions: suggestions, done: done), 200);
  }

  static http.Response _said(Json body, int status) => http.Response(
    jsonEncode(body),
    status,
    headers: {'content-type': 'application/json; charset=utf-8'},
  );

  void _follow(String path, String body) {
    if (path.startsWith('tidy/steps/')) {
      done = [
        for (final one in done)
          if (!path.endsWith(one['id'] as String)) one,
      ];
      return;
    }
    final apart = path.endsWith('/apart');
    final wanted = apart
        ? {path.split('/')[2]: null}
        : {
            for (final one in (jsonDecode(body) as Json)['suggestions'] as List)
              (one as Json)['id']: one['stays'],
          };
    for (final one in [...suggestions]) {
      if (!wanted.containsKey(one['id'])) continue;
      final sides = (one['sides'] as List).cast<Json>();
      final stays = wanted[one['id']] ?? one['stays'];
      suggestions = [...suggestions]..remove(one);
      done = [
        tidyStep(
          'step-${one['id']}',
          sides.firstWhere((side) => side['id'] == stays)['name'] as String,
          [for (final side in sides) side['name'] as String],
          apart: apart,
        ),
        ...done,
      ];
    }
  }
}

Future<void> _open(
  WidgetTester tester,
  _Server server,
  Future<void> Function(PhoneTour tour) body,
) => PhoneTour.run(
  tester,
  (tour) async {
    await tour.tap('Tidy up');
    await body(tour);
  },
  screen: const Size(402, 3200),
  path: const ['admin', 'libraries'],
  replies: {'*': server.answer},
);

Finder _line(String title) => find.byWidgetPredicate(
  (widget) => widget is SettingsLine && widget.title == title,
);

String? _detail(WidgetTester tester, String title) =>
    tester.widget<SettingsLine>(_line(title)).detail;

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('each pair says why it looks like one, and what is a guess', (
    tester,
  ) async {
    await _open(tester, _Server(everySuggestion), (_) async {
      expect(
        _detail(tester, 'Émile Zola'),
        'Also written Emile Zola · ZOLA, EMILE',
      );
      expect(
        _detail(tester, 'Mae Linden and M. Linden'),
        'Hello Facts has them as one author.',
      );
      expect(
        _detail(tester, 'Jo Park and J. Park'),
        'One is shortened. This is a guess.',
      );
      expect(
        _detail(tester, 'The Harbour Novels and Harbour Novels (Linden)'),
        'Same author, and one has book 4, which the other lacks.',
      );
    });
  });

  testWidgets('two are joined under the name that was picked, then undone', (
    tester,
  ) async {
    final server = _Server([linden, park]);
    await _open(tester, server, (tour) async {
      await tour.tap('Mae Linden and M. Linden');
      expect(find.text('Same author?'), findsWidgets);
      expect(
        _detail(tester, 'Mae Linden'),
        '5 books, such as The Far Bank, Low Water, Night Boats',
      );
      expect(_detail(tester, 'M. Linden'), 'The Glass Quay');
      expect(_line('Join as Mae Linden'), findsOne);
      await tester.tap(_line('M. Linden'));
      await tour.settle();
      await tester.tap(_line('Join as M. Linden'));
      await tour.settle(30);
      expect(server.calls, [
        'POST tidy/join {"suggestions":[{"id":"linden","stays":"a7"}]}',
      ]);
      expect(_line('Mae Linden and M. Linden'), findsNothing);
      expect(_detail(tester, 'M. Linden'), 'Joined with Mae Linden');
      await tester.tap(find.text('Undo'));
      await tour.settle();
      expect(server.calls.last, 'DELETE tidy/steps/step-linden');
      expect(_line('M. Linden'), findsNothing);
    });
  });

  testWidgets('two are kept apart, and going back decides nothing', (
    tester,
  ) async {
    final server = _Server([park]);
    await _open(tester, server, (tour) async {
      await tour.tap('Jo Park and J. Park');
      Navigator.of(tester.element(_line('Keep apart'))).pop();
      await tour.settle(30);
      expect(server.calls, isEmpty);
      await tour.tap('Jo Park and J. Park');
      await tester.tap(_line('Keep apart'));
      await tour.settle(30);
      expect(server.calls, ['POST tidy/suggestions/park/apart']);
      expect(_detail(tester, 'Jo Park'), 'Kept apart from J. Park');
    });
  });

  testWidgets('all that differ only in spelling are joined at once', (
    tester,
  ) async {
    final server = _Server(everySuggestion);
    await _open(tester, server, (tour) async {
      await tester.tap(_line('Join all 2'));
      await tour.settle();
      expect(server.calls, isEmpty);
      await tester.tap(find.text('Join'));
      await tour.settle(30);
      expect(
        server.calls.single,
        'POST tidy/join {"suggestions":[{"id":"spelling-zola"},'
        '{"id":"spelling-bronte"}]}',
      );
      expect(find.text('Only the spelling differs'), findsNothing);
      expect(find.text('Undo'), findsExactly(2));
    });
  });

  testWidgets('a single spelling is joined from its own page', (tester) async {
    await _open(tester, _Server([zola, park]), (tour) async {
      expect(find.textContaining('Join all'), findsNothing);
      await tour.tap('Émile Zola');
      expect(_line('Join as Émile Zola'), findsOne);
    });
  });

  testWidgets('a list that changed is shown anew and nothing is joined', (
    tester,
  ) async {
    final server = _Server([linden])..newer = park;
    await _open(tester, server, (tour) async {
      await tour.tap('Mae Linden and M. Linden');
      await tester.tap(_line('Join as Mae Linden'));
      await tour.settle();
      expect(
        find.text(
          'Something changed in the meantime. This is the newest list.',
        ),
        findsOne,
      );
      expect(_line('Mae Linden and M. Linden'), findsNothing);
      expect(_line('Jo Park and J. Park'), findsOne);
      expect(find.text('Undo'), findsNothing);
    });
  });

  testWidgets('a book and a recording of it are asked about and undone', (
    tester,
  ) async {
    final asked = <String>[];
    var decision = '';
    http.Response? answer(http.BaseRequest request) {
      final path = request.url.path.replaceFirst(RegExp('.*/admin/'), '');
      if (path == 'tidy') return _Server._said(tidy(), 200);
      if (!path.startsWith('works/')) return null;
      if (request.method != 'GET') {
        final body = (request as http.Request).body;
        asked.add('${request.method} $path $body'.trim());
        decision = switch (request.method) {
          'DELETE' => '',
          _ =>
            (jsonDecode(body) as Json)['same'] == true ? 'same' : 'different',
        };
        return http.Response('', 204);
      }
      return _Server._said({
        'suggestions': [
          if (decision.isEmpty) saltRoads,
          {
            'a': matchSide('x'),
            'b': matchSide('y'),
            'reason': 'title',
            'sameLibrary': true,
          },
        ],
        'links': <Object>[],
        'decisions': [
          if (decision.isNotEmpty)
            {
              'a': saltRoads['a'],
              'b': saltRoads['b'],
              'decision': decision,
              'decidedAt': 1700000000,
            },
        ],
      }, 200);
    }

    await PhoneTour.run(
      tester,
      screen: const Size(402, 3200),
      path: const ['admin', 'libraries'],
      replies: {'*': answer},
      (tour) async {
        await tour.tap('Tidy up');
        expect(_line('The Salt Road'), findsOne);
        expect(
          _detail(tester, 'The Salt Road'),
          'Text, Books · Audiobook, Audiobooks',
        );
        await tour.tap('The Salt Road');
        expect(find.text('Same book?'), findsWidgets);
        expect(find.text('Title and author are the same.'), findsOne);
        final covers = find.byType(MatchCover).hitTestable();
        expect(covers, findsExactly(2));
        expect(
          tester.getBottomLeft(covers.first).dy,
          tester.getBottomLeft(covers.last).dy,
        );
        final whole = find.widgetWithText(FilledButton, 'Make them one book');
        expect(tester.getSize(whole).width, greaterThan(300));
        await tour.tap('Make them one book');
        await tour.settle(30);
        expect(asked, ['POST works/decisions {"same":true,"a":"t","b":"r"}']);
        expect(_detail(tester, 'The Salt Road'), 'Joined');
        await tour.tap('Undo');
        expect(asked.last, startsWith('DELETE works/decisions/t'));
        expect(find.text('Undo'), findsNothing);
      },
    );
  });

  for (final (reason, why) in const [
    ('file', 'The files are identical.'),
    ('isbn', 'The ISBN is the same.'),
    ('title', 'The title is the same.'),
  ]) {
    testWidgets(
      'two books with the same $reason can be kept apart, and undone',
      (tester) async {
        final asked = <String>[];
        var apart = false;
        final pair = {
          'a': {...matchSide('t'), 'library': 'Kavita'},
          'b': matchSide('u'),
        };
        http.Response? answer(http.BaseRequest request) {
          final path = request.url.path.replaceFirst(RegExp('.*/admin/'), '');
          if (path == 'tidy') return _Server._said(tidy(), 200);
          if (!path.startsWith('works/')) return null;
          if (request.method != 'GET') {
            final body = (request as http.Request).body;
            asked.add('${request.method} $path $body'.trim());
            apart = request.method == 'POST';
            return http.Response('', 204);
          }
          return _Server._said(
            bookMatches(
              suggestions: [
                if (!apart) {...pair, 'reason': reason, 'sameLibrary': false},
              ],
              decisions: [
                if (apart)
                  {...pair, 'decision': 'different', 'decidedAt': 1767214900},
              ],
            ),
            200,
          );
        }

        await PhoneTour.run(
          tester,
          screen: const Size(402, 3200),
          path: const ['admin', 'libraries'],
          replies: {'*': answer},
          (tour) async {
            await tour.tap('Tidy up');
            expect(
              _detail(tester, 'The Salt Road'),
              'Text, Kavita · Text, Books',
            );
            await tour.tap('The Salt Road');
            expect(find.text(why), findsOne);
            expect(find.text('Mae Linden'), findsAtLeast(2));
            await tour.tap('Keep apart');
            await tour.settle(30);
            expect(asked, [
              'POST works/decisions {"same":false,"a":"t","b":"u"}',
            ]);
            expect(_detail(tester, 'The Salt Road'), 'Kept apart');
            await tour.tap('Undo');
            expect(asked.last, 'DELETE works/decisions/t/u');
            expect(
              _detail(tester, 'The Salt Road'),
              'Text, Kavita · Text, Books',
            );
          },
        );
      },
    );
  }

  testWidgets('what WordPerch joined can be separated, and undone', (
    tester,
  ) async {
    final asked = <String>[];
    var apart = false;
    http.Response? answer(http.BaseRequest request) {
      final path = request.url.path.replaceFirst(RegExp('.*/admin/'), '');
      if (path.startsWith('tidy')) return _Server._said(tidy(), 200);
      if (!path.startsWith('works/')) return null;
      if (request.method != 'GET') {
        asked.add('${request.method} $path');
        apart = request.method == 'POST';
        return apart
            ? _Server._said({'copy': 'c1', 'work': 'c1'}, 200)
            : http.Response('', 204);
      }
      return _Server._said(
        bookMatches(
          links: [
            if (!apart) linked('c1', 'The Brass Hour'),
            linked('c2', 'Low Water', joined: 'Books'),
          ],
          decisions: [
            if (apart)
              {
                'a': {...matchSide('w-c1'), 'title': 'The Brass Hour'},
                'b': {...matchSide('c1'), 'title': 'The Brass Hour'},
                'decision': 'different',
                'decidedAt': 1767214900,
              },
          ],
        ),
        200,
      );
    }

    await PhoneTour.run(
      tester,
      screen: const Size(402, 3200),
      path: const ['admin', 'libraries'],
      replies: {'*': answer},
      (tour) async {
        expect(tester.widget<SettingsLine>(_line('Tidy up')).value, isNull);
        await tour.tap('Tidy up');
        expect(find.text('Joined by WordPerch'), findsOne);
        expect(_detail(tester, 'The Brass Hour'), 'In Kavita and Books');
        expect(_detail(tester, 'Low Water'), 'Twice in Books');
        await tester.tap(
          find.descendant(
            of: _line('The Brass Hour'),
            matching: find.text('Separate'),
          ),
        );
        await tour.settle(30);
        expect(asked, ['POST works/w-c1/copies/c1/split']);
        expect(_detail(tester, 'The Brass Hour'), 'Kept apart');
        await tour.tap('Undo');
        expect(asked.last, startsWith('DELETE works/decisions/'));
        expect(_detail(tester, 'The Brass Hour'), 'In Kavita and Books');
      },
    );
  });

  testWidgets('a long list starts short and opens whole', (tester) async {
    final many = [
      for (var i = 0; i < 20; i++)
        suggestion('many-$i', certainty: 'spelling', [
          tidySide('m$i', 'Érik $i', 1),
          tidySide('n$i', 'Erik $i', 1),
        ]),
    ];
    await _open(tester, _Server(many), (tour) async {
      expect(find.textContaining('Also written'), findsExactly(6));
      await tester.tap(_line('Show all 20'));
      await tour.settle();
      expect(find.textContaining('Also written'), findsExactly(20));
      expect(_line('Join all 20'), findsOne);
    });
  });

  for (final (name, reply) in [
    ('nothing to tidy', http.Response(jsonEncode(tidy()), 200)),
    ('an older server', http.Response('{}', 404)),
  ]) {
    testWidgets('$name leaves no row in Libraries', (tester) async {
      await PhoneTour.run(
        tester,
        (_) async => expect(_line('Tidy up'), findsNothing),
        screen: const Size(402, 3200),
        path: const ['admin', 'libraries'],
        replies: {
          'GET admin/tidy': () => reply,
          'GET admin/works/matches': const {
            'suggestions': <Object>[],
            'links': <Object>[],
            'decisions': <Object>[],
          },
        },
      );
    });
  }

  for (final scenario in tidyScenarios) {
    testWidgets('${scenario.name} fits at twice the text size', (tester) async {
      for (final look in ['DARK', 'PAPER']) {
        await PhoneTour.run(
          tester,
          (tour) async {
            await tour.steps(scenario.inside);
            expect(tester.takeException(), isNull);
          },
          screen: const Size(320, 2400),
          textScale: 2,
          appearance: look,
          path: scenario.path,
          replies: scenario.replies,
        );
      }
    });
  }
}
