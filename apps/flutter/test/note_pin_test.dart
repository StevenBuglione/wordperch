import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/notebook.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/reader/notebook_index.dart';
import 'package:wordperch_playground/reader/notes/pin_button.dart';

class SlowStore implements QueueStore {
  SlowStore(this.kept);
  Map<String, String?> kept;
  Completer<void> answer = Completer<void>();

  @override
  Future<void> access(List<String> keys, Mutation change) async {
    await answer.future;
    change(kept);
  }

  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) => work();

  @override
  void Function() listen(void Function(String key) changed) => () {};
}

void main() {
  const note = 'lamp';

  Future<(NotebookIndex, SlowStore, String)> open(
    WidgetTester tester, {
    required String? stored,
  }) async {
    final api = Api(
      Uri.parse('https://example.test/'),
      client: MockClient((_) async => http.Response('{}', 200)),
    );
    final store = SlowStore({});
    final index = NotebookIndex(
      Notebook(Annotations(api, 'reader')),
      pinned: store,
    );
    addTearDown(index.dispose);
    index.catalog = NoteCatalog([
      {'id': note, 'body': 'Who lit the lamp?', 'book': 'The Quay'},
    ]);
    final key = index.pins.key;
    store.kept[key] = stored;
    unawaited(index.restorePins());
    await tester.pumpWidget(
      MaterialApp(home: Center(child: PinButton(index, note, size: 44))),
    );
    return (index, store, key);
  }

  Finder named(String name) => find.bySemanticsLabel(name);
  final button = find.byType(PinButton);

  testWidgets('a pin waits for a slow store and is never undone by a press', (
    tester,
  ) async {
    final heard = tester.ensureSemantics();
    final (index, store, key) = await open(tester, stored: jsonEncode([note]));
    final place = tester.getRect(button);
    expect(named('Pin note'), findsNothing);
    expect(named('Unpin note'), findsNothing);

    await tester.tap(button, warnIfMissed: false);
    await tester.pump(const Duration(seconds: 3));
    store.answer.complete();
    await tester.pumpAndSettle();
    expect(jsonDecode(store.kept[key]!), [note]);
    expect(index.pins.ids, {note});
    expect(named('Unpin note'), findsOneWidget);
    expect(tester.getRect(button), place);

    await tester.tap(button);
    await tester.pumpAndSettle();
    expect(jsonDecode(store.kept[key]!), isEmpty);
    expect(named('Pin note'), findsOneWidget);
    heard.dispose();
  });

  testWidgets('two quick presses ask for the same thing', (tester) async {
    final (index, store, key) = await open(tester, stored: null);
    store.answer.complete();
    await tester.pumpAndSettle();
    store.answer = Completer();
    await tester.tap(button);
    await tester.tap(button);
    store.answer.complete();
    await tester.pumpAndSettle();
    expect(jsonDecode(store.kept[key]!), [note]);
    expect(index.pins.ids, {note});
  });

  testWidgets('a store that can’t be read leaves a button that acts', (
    tester,
  ) async {
    final heard = tester.ensureSemantics();
    final (_, store, _) = await open(tester, stored: 'broken');
    store.answer.complete();
    await tester.pumpAndSettle();
    expect(named('Pin note'), findsOneWidget);
    heard.dispose();
  });
}
