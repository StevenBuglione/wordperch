import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/owner_place.dart';
import 'package:wordperch_playground/reader/admin/agent_programs.dart';
import 'package:wordperch_playground/reader/admin/common.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

import 'support/store_pages.dart';

const refusals = {
  'wrapped':
      "That is a launcher script that wraps Claude, not Anthropic's Claude "
      'program. Package managers such as Nix do this.',
  'patched':
      'That Claude program was changed after Anthropic published it. Its '
      'loader was rewritten, as Nix packages do.',
  'unknown':
      "That build doesn't match any Claude version Anthropic published that "
      'WordPerch has checked.',
};
const screens = {
  'phone': (couch: false, phone: true, size: Size(402, 1600)),
  'desktop': (couch: false, phone: false, size: Size(1280, 1600)),
  'television': (couch: true, phone: false, size: Size(1920, 1600)),
};

String refused(String reason) =>
    'The chosen Claude program is refused: $reason';

Json afterTheCheck(String? reason) {
  final all = jsonDecode(jsonEncode(runtime())) as Json;
  final claude = (all['harnesses'] as List).first as Json;
  claude
    ..['installed'] = null
    ..['state'] = 'not_installed';
  if (reason != null) {
    claude['lastCheck'] = {
      'at': 1800000000,
      'outcome': 'failed',
      'reasons': [refused(reason)],
    };
  }
  return all;
}

void main() {
  test('the sentences are the ones the server gives', () {
    final source = File(
      '../../crates/providers/src/claude/image.rs',
    ).readAsStringSync().replaceAll(RegExp(r'\\\n\s*'), '');
    for (final reason in refusals.values) {
      expect(source, contains(reason));
    }
    expect(source, contains('The chosen Claude program is refused: '));
  });

  for (final MapEntry(key: kind, value: reason) in refusals.entries) {
    for (final MapEntry(key: name, value: screen) in screens.entries) {
      testWidgets('installing a $kind program says why it is refused, $name', (
        t,
      ) async {
        final handle = t.ensureSemantics();
        t.view
          ..physicalSize = screen.size
          ..devicePixelRatio = 1;
        addTearDown(t.view.reset);
        var asked = false;
        final api = Api(
          Uri.parse('https://example.test/books/'),
          client: MockClient((request) async {
            asked |= request.method == 'POST';
            return http.Response(
              jsonEncode(
                request.method == 'POST'
                    ? {'status': 'checking'}
                    : afterTheCheck(asked ? reason : null),
              ),
              request.method == 'POST' ? 202 : 200,
            );
          }),
        );
        addTearDown(api.close);
        await t.pumpWidget(
          DisplayScope(
            screen.couch,
            phoneScreen: screen.phone,
            child: MaterialApp(
              supportedLocales: readerLocales,
              localizationsDelegates: const [
                ReaderStringsDelegate(),
                ...GlobalMaterialLocalizations.delegates,
              ],
              home: Scaffold(
                body: SingleChildScrollView(
                  child: OwnerSection(
                    api,
                    Operation.adminAgentRuntime,
                    (_, data, page) => AgentPrograms(data, page),
                  ),
                ),
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
        expect(find.text(refused(reason)), findsNothing);

        await t.tap(find.text(words.adminProgramInstall).first);
        await t.pumpAndSettle();

        expect(asked, isTrue);
        expect(find.text(refused(reason)), findsOneWidget);
        expect(
          find.textContaining(words.adminProgramFailed, findRichText: true),
          findsWidgets,
        );
        expect(
          find.bySemanticsLabel(RegExp(RegExp.escape(refused(reason)))),
          findsWidgets,
        );
        expect(find.text(words.commonTryAgain), findsOneWidget);
        expect(t.takeException(), isNull);

        await t.tap(find.text('Claude Code').first);
        await t.pumpAndSettle();
        expect(find.text(refused(reason)), findsNWidgets(2));
        handle.dispose();
      });
    }
  }
}
