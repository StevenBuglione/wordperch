import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/book_actions.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/front/couch/add_to.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

import 'support/couch.dart';
import 'support/front_library.dart';
import 'support/tv_line.dart';

http.Response _json(Object body, [int status = 200]) => http.Response(
  jsonEncode(body),
  status,
  headers: {'content-type': 'application/json'},
);

Map<String, Object> _shelf(String id, String name, Set<String> held) => {
  'id': id,
  'name': name,
  'kind': 'collection',
  'count': 1,
  'shared': false,
  'home': false,
  'holds': held.contains(id),
};

Future<void> _held(
  WidgetTester tester,
  Future<void> Function(Couch couch, List<String> sent) body, {
  Set<String>? held,
  int refused = 200,
  String refusal = 'shelf_full',
  TvLine? line,
}) {
  final server = FrontServer(FrontServer.shelf(20));
  final sent = <String>[];
  return Couch.app(
    tester,
    replies: {
      ...?line?.replies(const {}),
      '*': (http.BaseRequest asked) {
        final path = asked.url.path.split('/display/').last;
        if (path == 'me/shelves' && held != null) {
          return _json({
            'mine': [
              _shelf('shelf-evening', 'Evenings', held),
              _shelf('shelf-summer', 'Summer', held),
            ],
            'shared': <Object>[],
          });
        }
        if (path.endsWith('/marks') && asked.method == 'GET') {
          return _json({'finished': false, 'next': false, 'hidden': false});
        }
        if (asked.method != 'GET') {
          final said = asked is http.Request ? asked.body : '';
          if (path.startsWith('me/books/') || path.endsWith('/books')) {
            sent.add('${asked.method} $path $said');
          }
          if (path.startsWith('me/books/')) {
            return _json(jsonDecode(said) as Object);
          }
          if (path.endsWith('/books')) {
            if (refused != 200) return _json({'code': refusal}, refused);
            final id = path.split('/')[2];
            said.contains('add') ? held?.add(id) : held?.remove(id);
            return _json(_shelf(id, 'Evenings', held ?? {}));
          }
          return null;
        }
        return server.call(
          http.Request(
            asked.method,
            Uri.parse('${asked.url}'.replaceFirst('/display/', '/')),
          ),
        );
      },
    },
    (couch) async {
      await couch.menu('Library');
      await couch.along(Remote.arrowDown, 'All Books');
      await couch.settle();
      await couch.press(Remote.arrowRight);
      await couch.holdOk();
      await body(couch, sent);
    },
  );
}

void main() {
  testWidgets('a held book is marked finished without leaving the shelf', (
    tester,
  ) async {
    await _held(tester, (couch, sent) async {
      await couch.along(Remote.arrowDown, 'Your rating', most: 5);
      await couch.along(Remote.arrowDown, 'Mark as finished', most: 2);
      await couch.press(Remote.select);
      await couch.settle();
      expect(sent.single, endsWith('{"finished":true}'));
      expect(find.byType(BookActions), findsNothing);
      expect(couch.focused, startsWith('Tide '));
    });
  });

  testWidgets('the lit row keeps its round ends inside the menu', (
    tester,
  ) async {
    await _held(tester, (couch, sent) async {
      for (var step = 0; step < 4; step++) {
        final glass = tester.getRect(find.byType(GlassMenuReveal));
        final lit = tester.getRect(find.byKey(const ValueKey('focus-fill')));
        final inset = glass.width * CouchMenuShape.inset / 560;
        expect(lit.left - glass.left, closeTo(inset, .5));
        expect(glass.right - lit.right, closeTo(inset, .5));
        final fill = tester.widget<DecoratedBox>(
          find.descendant(
            of: find.byKey(const ValueKey('focus-fill')),
            matching: find.byType(DecoratedBox),
          ),
        );
        expect(
          (fill.decoration as BoxDecoration).borderRadius,
          BorderRadius.circular(CouchMenuShape.row),
        );
        await couch.press(Remote.arrowDown);
        await couch.settle();
      }
    });
  });

  testWidgets('a held book is rated from its menu', (tester) async {
    await _held(tester, (couch, sent) async {
      await couch.along(Remote.arrowDown, 'Your rating', most: 5);
      await couch.press(Remote.select);
      await couch.settle();
      expect(couch.lit, hasLength(1));
      await couch.along(Remote.arrowDown, 'Loved it', most: 3);
      await couch.press(Remote.select);
      await couch.settle();
      expect(sent.single, endsWith('{"rating":"loved"}'));
      expect(couch.focused, startsWith('Tide '));
    });
  });

  testWidgets('a held book goes into a collection and out again', (
    tester,
  ) async {
    final held = <String>{'shelf-summer'};
    await _held(tester, held: held, (couch, sent) async {
      await couch.along(Remote.arrowDown, 'Add to collection', most: 4);
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(AddTo), findsOneWidget);
      expect(couch.lit, ['Evenings']);
      await couch.press(Remote.select);
      await couch.settle();
      expect(held, {'shelf-evening', 'shelf-summer'});
      expect(couch.lit, ['Evenings']);
      await couch.press(Remote.select);
      await couch.settle();
      expect(held, {'shelf-summer'});
      expect(sent, hasLength(2));
      await couch.back();
      expect(find.byType(AddTo), findsNothing);
      expect(couch.lit, hasLength(1));
    });
  });

  testWidgets('a refused change is taken back and said', (tester) async {
    await _held(tester, held: {}, refused: 422, (couch, sent) async {
      await couch.along(Remote.arrowDown, 'Add to collection', most: 4);
      await couch.press(Remote.select);
      await couch.settle();
      await couch.press(Remote.select);
      await couch.settle();
      expect(sent, hasLength(1));
      expect(
        find.descendant(
          of: find.byType(AddTo),
          matching: find.text(humanError(const ApiFailure(422, 'shelf_full'))),
        ),
        findsOneWidget,
      );
      expect(
        tester.getSemantics(find.bySemanticsLabel('Evenings').first),
        isNot(isSemantics(isSelected: true)),
      );
    });
  });

  testWidgets('reading lists are handed to the phone from the last row', (
    tester,
  ) async {
    final line = TvLine();
    await _held(tester, held: {}, line: line, (couch, sent) async {
      await couch.along(Remote.arrowDown, 'Add to collection', most: 4);
      await couch.press(Remote.select);
      await couch.settle();
      await couch.along(
        Remote.arrowDown,
        'Add to list, Continue on your phone',
        most: 3,
      );
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(AddTo), findsNothing);
      expect((line.state['handoff'] as Map?)?['kind'], 'list');
      expect(sent, isEmpty);
    });
  });

  testWidgets('an older server that cannot do it leaves it to the phone', (
    tester,
  ) async {
    final line = TvLine();
    await _held(
      tester,
      held: {},
      refused: 404,
      refusal: 'not_found',
      line: line,
      (couch, sent) async {
        await couch.along(Remote.arrowDown, 'Add to collection', most: 4);
        await couch.press(Remote.select);
        await couch.settle();
        await couch.press(Remote.select);
        await couch.settle();
        expect(sent, hasLength(1));
        expect(find.byType(AddTo), findsNothing);
        expect((line.state['handoff'] as Map?)?['kind'], 'list');
      },
    );
  });

  testWidgets('without collections the panel says where to make one', (
    tester,
  ) async {
    await _held(tester, (couch, sent) async {
      await couch.along(Remote.arrowDown, 'Add to collection', most: 4);
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.textContaining('no collections yet'), findsOneWidget);
      await couch.back();
      expect(find.byType(AddTo), findsNothing);
    });
  });
}
