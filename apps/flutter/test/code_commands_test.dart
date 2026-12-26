import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/code_commands.dart';
import 'package:wordperch_playground/reader/admin/code_commands.dart';

void main() {
  test('A server that knows how it was installed names one command', () {
    expect(codeCommands('wordperch admin recover'), [
      (CodePlace.told, 'wordperch admin recover'),
    ]);
  });

  test('A server that does not say gets every command that may fit', () {
    for (final told in [null, '']) {
      expect(codeCommands(told).map((c) => c.$2), [
        'wordperch admin recover',
        'docker compose exec wordperch wordperch admin recover',
        './start admin recover',
      ]);
    }
    expect(
      codeCommands(null, recover: false).map((c) => c.$2),
      everyElement(endsWith('admin claim')),
    );
  });

  Future<List<String>> shown(
    WidgetTester tester,
    Future<http.Response> Function(http.Request) server,
  ) async {
    final api = Api(
      Uri.parse('https://books.example.com/'),
      client: MockClient(server),
    );
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: CodeCommands(
            api,
            builder: (_, commands) => CodeCommandText(commands),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    return [
      for (final line in tester.widgetList<SelectableText>(
        find.byType(SelectableText),
      ))
        line.data!,
    ];
  }

  testWidgets('A page shows the command that works on that server', (
    tester,
  ) async {
    const command = 'docker compose exec wordperch wordperch admin recover';
    final lines = await shown(
      tester,
      (_) async => http.Response(
        jsonEncode({'state': 'owner_exists', 'codeCommand': command}),
        200,
        headers: {'content-type': 'application/json'},
      ),
    );
    expect(lines, [command]);
    expect(find.text('With Docker'), findsNothing);
  });

  testWidgets('A page shows all three with their names when nobody can tell', (
    tester,
  ) async {
    for (final reply in [
      http.Response(
        '{"state":"owner_exists"}',
        200,
        headers: {'content-type': 'application/json'},
      ),
      http.Response('', 503),
    ]) {
      await tester.pumpWidget(const SizedBox());
      expect(await shown(tester, (_) async => reply), hasLength(3));
      expect(find.text('With the wordperch command'), findsOne);
      expect(find.text('With Docker'), findsOne);
    }
  });
}
