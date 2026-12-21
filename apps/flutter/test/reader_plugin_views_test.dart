import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/plugins/views.dart';

import 'reader_ui_test.dart' show fixture;

Json sample({String selected = 'narrow'}) => {
  'plugin': 'fixture',
  'view': 'progress',
  'pluginName': 'Lab',
  'node': {
    'type': 'section',
    'title': 'Progress',
    'footnote': 'This chapter only',
    'children': [
      {'type': 'text', 'text': 'An introduction'},
      {'type': 'row', 'label': 'Book', 'value': 'The Lantern'},
      {'type': 'progress', 'label': 'Reading progress', 'value': 0.6},
      {
        'type': 'toggle',
        'on': false,
        'label': 'Show count',
        'accessibilityLabel': 'Chapter word count',
        'action': 'count',
      },
      {
        'type': 'choice',
        'label': 'Columns',
        'action': 'width',
        'options': [
          {'label': 'Narrow', 'value': 'narrow'},
          {'label': 'Wide', 'value': 'wide'},
        ],
        'selected': selected,
      },
      {
        'type': 'button',
        'label': 'Send vote',
        'endpoint': 'reader/vote',
        'body': {'value': 1},
      },
      {
        'type': 'chips',
        'labels': ['Mystery', 'Adventure'],
      },
      {'type': 'link', 'label': 'Sources', 'url': 'https://example.invalid/'},
      {'type': 'link', 'label': 'Blocked', 'url': 'http://example.invalid'},
      {'type': 'future', 'title': 'Ignore newer part'},
      {
        'type': 'action',
        'label': 'Hide this',
        'action': 'hide',
        'style': 'PRIMARY',
      },
    ],
  },
};
http.Response answer(Json json) => http.Response(jsonEncode(json), 200);
void main() {
  testWidgets(
    'TV reaches the plugin by remote, then returns to the same chapter',
    (t) async {
      t.view.devicePixelRatio = 2;
      t.view.physicalSize = const Size(1920, 1080);
      addTearDown(t.view.reset);
      final loaded = Completer<void>();
      final api = fixture(
        tv: true,
        intercept: (r) async {
          if (r.url.path.endsWith('/plugin-views')) {
            if (r.url.queryParameters['slot'] == 'reader') {
              expectSync(r.url.queryParameters, {
                'slot': 'reader',
                'book': 'test',
                'href': 'a',
              });
              await loaded.future;
              return answer({
                'views': [
                  {
                    'plugin': 'fixture.views',
                    'pluginName': 'View lab',
                    'view': 'where',
                    'node': {
                      'type': 'section',
                      'title': 'Where',
                      'children': [
                        {'type': 'text', 'text': 'title=withheld'},
                      ],
                    },
                  },
                ],
              });
            }
            return answer({'views': <Json>[]});
          }
          return null;
        },
      );
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      final select = LogicalKeyboardKey.select, up = LogicalKeyboardKey.arrowUp;
      Future<void> press(LogicalKeyboardKey k) async {
        await t.sendKeyEvent(k);
        await t.pumpAndSettle();
      }

      final resume = find.bySemanticsLabel('Continue reading');
      await t.tap(resume.first);
      await t.pumpAndSettle();
      for (final k in [
        LogicalKeyboardKey.arrowDown,
        up,
        up,
        LogicalKeyboardKey.arrowLeft,
        select,
      ]) {
        await press(k);
      }
      expect(find.text('Bookmarks'), findsOneWidget);
      expect(find.text('Where'), findsNothing);
      loaded.complete();
      await t.pumpAndSettle();
      expect(find.text('Where'), findsOneWidget);
      for (var i = 0; i < 3; i++) {
        await press(LogicalKeyboardKey.arrowDown);
      }
      await press(select);
      expect(find.text('title=withheld'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(find.text('title=withheld'), findsNothing);
      expect(find.text('Select for controls'), findsOneWidget);
      expect(find.text('Where'), findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
    },
  );
  test('plugin paths keep the private prefix and reject invalid endpoints', () {
    final api = Api(
      Uri.parse('https://server.invalid/reader-base'),
      client: MockClient((_) async => fail('No fetch')),
    );
    Uri endpoint(String path) => api.address(
      Operation.pluginEndpointPost,
      path: {'id': 'fixture', 'path': path},
    );
    expect(
      endpoint('item/name_1').path,
      '/reader-base/api/v2/plugins/fixture/api/item/name_1',
    );
    for (final value in [
      '',
      '/jump',
      'bad//path',
      'item/..',
      'a?x=1',
      'item/%2e',
      'https://example.invalid',
    ]) {
      expect(() => endpoint(value), throwsArgumentError);
    }
  });
  for (final d in Display.values) {
    testWidgets(
      '${d.name} plugin catalog, pending and failed writes, replace and remove',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final pending = Completer<http.Response>();
        final calls = <Json>[];
        final api = Api(
          Uri.parse('https://server.invalid'),
          isDisplay: d.couch,
          client: MockClient((r) async {
            if (r.method == 'GET') {
              expect(r.url.queryParameters, {
                'book': 'story',
                'slot': 'book_detail',
              });
              return answer({
                'views': [sample()],
              });
            }
            final op = jsonDecode(r.body) as Json;
            calls.add(op);
            if (r.url.path.endsWith('/plugins/fixture/api/reader/vote')) {
              return http.Response('', 204);
            }
            expect(r.url.path, '/api/v2/plugin-views/fixture/progress/actions');
            return switch (op['action']) {
              'count' => await pending.future,
              'width' => answer(sample(selected: op['value'] as String)),
              'hide' => http.Response('', 204),
              _ => fail('unexpected action'),
            };
          }),
        );
        await t.pumpWidget(
          MaterialApp(
            home: Scaffold(
              body: DisplayScope(
                d.couch,
                child: SingleChildScrollView(
                  child: PluginSurface(
                    PluginViews(api, PluginSlot.details, book: 'story'),
                  ),
                ),
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
        Future<void> tap(String words) async {
          final row = find.text(words);
          await t.ensureVisible(row);
          await t.pumpAndSettle();
          await t.tap(row);
          await t.pumpAndSettle();
        }

        expect(find.text('Ignore newer part'), findsNothing);
        expect(find.text('Blocked'), findsNothing);
        expect(find.text('Sources'), d.couch ? findsNothing : findsOneWidget);
        expect(find.text('This chapter only'), findsOneWidget);
        expect(
          find.bySemanticsLabel(RegExp('Chapter word count')),
          findsOneWidget,
        );
        await tap('Show count');
        expect(calls.single, {
          'book': 'story',
          'slot': 'book_detail',
          'action': 'count',
          'on': true,
        });
        expect(t.widget<Switch>(find.byType(Switch)).value, isTrue);
        pending.complete(http.Response('{}', 403));
        await t.pumpAndSettle();
        expect(t.widget<Switch>(find.byType(Switch)).value, isFalse);
        await t.pump(const Duration(seconds: 5));
        await t.pumpAndSettle();
        await tap('Wide');
        expect(calls.last['value'], 'wide');
        expect(
          t
              .widget<SegmentedButton<String>>(
                find.byType(SegmentedButton<String>),
              )
              .selected,
          {'wide'},
        );
        await tap('Send vote');
        expect(calls.last, {'value': 1});
        await tap('Hide this');
        expect(find.text('Progress'), findsNothing);
        expect(t.takeException(), isNull);
      },
    );
  }
}
