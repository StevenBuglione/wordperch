import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/market/item_page.dart';
import 'package:wordperch_playground/reader/server/settings_list.dart';

import 'support/author_sources.dart';
import 'support/phone_tour.dart';

class _Server {
  _Server({required this.running, this.shelf = const {}});
  final Map<String, bool> running;
  final Map<String, String> shelf;
  final calls = <String>[];

  static const _names = {
    'openlibrary': 'Open Library',
    'wikipedia': 'Wikipedia',
  };
  static const _hosts = {
    'openlibrary': openLibraryHosts,
    'wikipedia': wikipediaHosts,
  };

  Json get _sources => authorSources([
    for (final MapEntry(:key, :value) in running.entries)
      source(key, _names[key]!, _hosts[key]!, on: value),
  ]);

  Json _item(String id) => shopItem(
    id,
    _names[id]!,
    _hosts[id]!,
    state: running.containsKey(id) ? 'INSTALLED' : shelf[id]!,
  );

  http.Response? answer(http.BaseRequest request) => switch (_reply(request)) {
    final Json said => http.Response(
      jsonEncode(said),
      200,
      headers: {'content-type': 'application/json; charset=utf-8'},
    ),
    _ => null,
  };

  Json? _reply(http.BaseRequest request) {
    final path = request.url.path.replaceFirst(RegExp('.*/admin/'), '');
    final id = path.split('/').lastOrNull ?? '';
    if (request.method != 'GET') calls.add('${request.method} $path');
    if (path == 'sources') return _sources;
    if (path.startsWith('sources/plugins/')) {
      final body = jsonDecode((request as http.Request).body) as Json;
      running[id] = body['on'] as bool;
      return _sources;
    }
    if (path == 'marketplace') {
      return shop([for (final id in shelf.keys) _item(id)]);
    }
    if (path.startsWith('marketplace/')) {
      final taken = path.split('/')[1];
      running[taken] = true;
      return _item(taken);
    }
    if (path.startsWith('plugins/') && path.endsWith('/enable')) {
      running[path.split('/')[1]] = false;
      return {'plugins': <Json>[], 'retainedAfterUnload': <String>[]};
    }
    return null;
  }
}

Future<void> _open(
  WidgetTester tester,
  _Server server,
  Future<void> Function(PhoneTour tour) body,
) => PhoneTour.run(
  tester,
  (tour) async {
    server.calls.clear();
    await tour.tap('About your authors');
    await body(tour);
  },
  screen: const Size(402, 3200),
  path: const ['admin', 'libraries'],
  replies: {'*': server.answer},
);

bool _on(WidgetTester tester) => tester
    .widgetList<SettingsSwitch>(find.byType(SettingsSwitch))
    .firstWhere((one) => one.title == 'Look up your authors')
    .on;

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('it is off, says what is asked and lists every host', (
    tester,
  ) async {
    final server = _Server(running: {'openlibrary': false, 'wikipedia': false});
    await _open(tester, server, (tour) async {
      expect(_on(tester), isFalse);
      expect(
        find.textContaining('asks Open Library and Wikipedia about'),
        findsOne,
      );
      expect(
        find.textContaining(
          'The title, author and ISBN of books only one person can see are sent too.',
        ),
        findsOne,
      );
      expect(find.text(openLibraryHosts.join('\n')), findsOne);
      expect(find.text(wikipediaHosts.join('\n')), findsOne);
      expect(find.text('Authors found'), findsNothing);
      expect(server.calls, isEmpty);
    });
  });

  testWidgets('one switch turns every source on and off', (tester) async {
    final server = _Server(running: {'openlibrary': false, 'wikipedia': false});
    await _open(tester, server, (tour) async {
      await tour.tap('Look up your authors');
      expect(_on(tester), isTrue);
      expect(find.text('Authors found'), findsOne);
      await tour.tap('Look up your authors');
      expect(_on(tester), isFalse);
      expect(server.calls, [
        'PUT sources/plugins/openlibrary',
        'PUT sources/plugins/wikipedia',
        'PUT sources/plugins/openlibrary',
        'PUT sources/plugins/wikipedia',
      ]);
    });
  });

  testWidgets('sources that are not there yet are listed, then added', (
    tester,
  ) async {
    final server = _Server(
      running: {},
      shelf: {'openlibrary': 'OFF', 'wikipedia': 'GET'},
    );
    await _open(tester, server, (tour) async {
      expect(_on(tester), isFalse);
      expect(find.text(wikipediaHosts.join('\n')), findsOne);
      expect(
        tester.getTopLeft(find.text('Wikipedia')).dy,
        lessThan(tester.getTopLeft(find.text('Open Library')).dy),
      );
      await tour.tap('Look up your authors');
      expect(_on(tester), isTrue);
      expect(server.calls.first, 'POST plugins/openlibrary/enable');
      expect(server.calls, contains('PUT sources/plugins/openlibrary'));
      expect(
        server.calls.where((call) => call.contains('marketplace/wikipedia')),
        hasLength(1),
      );
      expect(server.running, {'openlibrary': true, 'wikipedia': true});
    });
  });

  testWidgets('a source that cannot start says so and leads to its page', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.tap('About your authors');
        expect(_on(tester), isTrue);
        expect(find.textContaining('Its file is damaged.'), findsOne);
        await tour.tap('See what’s wrong');
        expect(find.byType(PluginItemPage), findsOne);
        expect(
          find.text('Books only one person can see are included.'),
          findsOne,
        );
      },
      screen: const Size(402, 3200),
      path: const ['admin', 'libraries'],
      replies: authorScenarios.last.replies,
    );
  });

  testWidgets('a server without sources has no row for them', (tester) async {
    await PhoneTour.run(
      tester,
      (_) async => expect(find.text('About your authors'), findsNothing),
      screen: const Size(402, 3200),
      path: const ['admin', 'libraries'],
      replies: {'GET admin/sources': () => http.Response('{}', 404)},
    );
  });

  for (final scenario in authorScenarios) {
    testWidgets('${scenario.name} fits at twice the text size', (tester) async {
      for (final look in ['DARK', 'PAPER']) {
        await PhoneTour.run(
          tester,
          (tour) async {
            await tour.tap('About your authors');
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
