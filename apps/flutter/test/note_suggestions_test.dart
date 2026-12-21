import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/notes/suggestion_preview.dart';

import 'library_test.dart' show click;
import 'notebook_connected_test.dart' show entry;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

final Json _merge = {
  'id': 'join',
  'reason': 'These passages touch.',
  'kind': 'merge',
  'note': entry,
  'other': {...entry, 'id': 'n2', 'body': 'The promise'},
  'after': {...entry, 'body': 'A good thought\n\nThe promise'},
};
final Json _tag = {
  'id': 'add',
  'kind': 'tag',
  'value': 'quay',
  'reason': 'A familiar tag.',
  'note': entry,
  'after': {...entry, 'body': 'A good thought #quay'},
};
final Json _file = {
  'id': 'move',
  'kind': 'file',
  'value': '3',
  'reason': 'The passage moved.',
  'note': entry,
  'after': {...entry, 'chapter': 3},
};

class _Server {
  int reads = 0;
  final writes = <Json>[];
  bool fail = false, stale = false;
  List<Json> items = [_merge];
  Future<http.Response?> handle(http.Request request) async {
    if (request.url.path.endsWith('/notes/suggestions')) {
      reads++;
      return http.Response(jsonEncode({'suggestions': items}), 200);
    }
    if (request.url.path.endsWith('/notes/suggestions/accept')) {
      final data = jsonDecode(request.body) as Json;
      writes.add(data);
      if (fail) return http.Response('{"code":"unavailable"}', 503);
      final ids = data['ids'] as List;
      items = items.where((i) => !ids.contains(i['id'])).toList();
      return http.Response(
        jsonEncode({
          'accepted': stale ? <String>[] : ids,
          'stale': stale ? ids : <String>[],
          'changed': stale ? <Json>[] : [entry],
        }),
        200,
      );
    }
    return null;
  }
}

Future<_Server> _open(WidgetTester t, Display d, {List<Json>? items}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  addTearDown(t.view.reset);
  final server = _Server();
  if (items != null) server.items = items;
  final api = fixture(tv: d.couch, intercept: server.handle, entries: [entry]);
  await t.pumpWidget(ReaderApplication(api));
  await t.pumpAndSettle();
  await click(t, 'Notebook');
  return server;
}

Future<void> _press(WidgetTester t, String label) async {
  final target = find.text(label).first;
  await t.ensureVisible(target);
  await t.pumpAndSettle();
  await t.tap(target);
  await t.pumpAndSettle();
}

void main() {
  for (final d in Display.values) {
    testWidgets('${d.name} notebook offers only authorized merge previews', (
      t,
    ) async {
      final server = await _open(t, d);
      if (d.couch) {
        expect(server.reads, 0);
        expect(find.byType(SuggestionSummary), findsNothing);
        return;
      }
      await click(t, '1 suggested change');
      expect(find.text('The promise'), findsOneWidget);
      expect(find.text('A good thought\n\nThe promise'), findsOneWidget);
      final a = t.getTopLeft(find.text('Before'));
      final b = t.getTopLeft(find.text('And'));
      if (d.mobile) {
        expect(a.dx, b.dx);
        expect(a.dy, lessThan(b.dy));
      } else {
        expect(a.dy, b.dy);
        expect(a.dx, lessThan(b.dx));
      }
      expect(server.writes, isEmpty);
      await _press(t, 'Accept');
      expect(server.writes.single['ids'], ['join']);
      expect(find.text('Nothing to suggest right now.'), findsOneWidget);
      await click(t, 'Notebook');
      expect(button('1 suggested change'), findsNothing);
      expect(server.reads, 3);
    });
  }

  testWidgets('batch accepts only the reviewed set and keeps its ID on retry', (
    t,
  ) async {
    final server = await _open(t, Display.web, items: [_file, _tag]);
    await click(t, '2 suggested changes');
    expect(find.text('Chapter 1  →  Chapter 3'), findsOneWidget);
    expect(find.text('Added  #quay'), findsOneWidget);
    server.fail = true;
    await _press(t, 'Accept all 2');
    expect(server.writes.single['ids'], ['move', 'add']);
    expect(server.writes.single['operation'], isNotEmpty);
    server.fail = false;
    await _press(t, 'Accept all 2');
    expect(server.writes.length, 2);
    expect(server.writes.last, server.writes.first);
    expect(find.text('Nothing to suggest right now.'), findsOneWidget);
  });

  testWidgets(
    'a stale edit reloads the server list without submitting other changes',
    (t) async {
      final server = await _open(t, Display.phone, items: [_tag, _file]);
      await click(t, '2 suggested changes');
      server.stale = true;
      await _press(t, 'Accept');
      expect(server.writes.single['ids'], ['add']);
      expect(server.reads, 3);
      expect(find.text('Add a tag'), findsNothing);
      expect(find.text('File under a chapter'), findsOneWidget);
      expect(find.textContaining('no longer applied'), findsOneWidget);
    },
  );
}
