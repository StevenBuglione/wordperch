import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reader_link.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/admin/matches.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'display_window.dart';
import 'installation_test.dart' show Memory;

void main() {
  testWidgets(
    'the owner can group duplicate editions and reverse the decision',
    (t) async {
      final api = StudioLibrary('owner').open(tv: false);
      addTearDown(api.close);
      await t.pumpWidget(MaterialApp(home: LibraryMatches(api)));
      await t.pumpAndSettle();
      Future<void> choose(String label) async {
        final button = find.text(label).last;
        await t.ensureVisible(button);
        await t.tap(button);
        await t.pumpAndSettle();
      }

      expect(find.text('Same title and author'), findsOneWidget);
      for (final action in ['Group books', 'Undo decision', 'Keep separate']) {
        await choose(action);
        expect(find.text('$action?'), findsOneWidget);
        await choose(action);
        expect(
          find.text(switch (action) {
            'Group books' => 'Grouped',
            'Undo decision' => 'Same title and author',
            _ => 'Kept separate',
          }),
          findsOneWidget,
        );
      }
    },
  );

  test('only a WordPerch session failure ends the reader session', () async {
    var resets = 0;
    for (final reason in [
      'upstream_key_rejected',
      'upstream_credentials_rejected',
      'signed_out',
    ]) {
      final api = Api(
        Uri.https('example.test'),
        client: MockClient(
          (request) async => http.Response('{"code":"$reason"}', 401),
        ),
      );
      addTearDown(api.close);
      api.onUnauthorized = () => resets++;
      final failure = isA<ApiFailure>().having(
        (e) => e.signedOut,
        'signed out',
        reason == 'signed_out',
      );
      await expectLater(api.get(Operation.adminOverview), throwsA(failure));
      await expectLater(
        api.lines(Operation.adminOverview).drain<void>(),
        throwsA(failure),
      );
      expect(resets, reason == 'signed_out' ? 2 : 0);
    }
  });
  test(
    'an invitation carries its proof only in the fragment and cannot change the stored origin',
    () async {
      final jar = Memory();
      final store = Installations(jar);
      final api = Api(
        Uri.parse('https://example.test/books'),
        client: http.Client(),
      );
      addTearDown(api.close);
      final code = 'x' * 43;
      final link = accountInvitationUrl(api, code);
      final result = enteredDestination(link, tv: false, installations: store);
      expect(result.server, api.server);
      expect(accountCode(result.invitation), code);
      expect(accountCode(invitationFrom(Uri.parse(link))), code);
      expect(
        Uri.parse(link).removeFragment().toString(),
        isNot(contains(code)),
      );
      for (final address in [
        link.replaceFirst('https:', 'http:'),
        link.replaceFirst('example.test', 'trusted.test@example.test'),
        link.replaceFirst('/join', '/else'),
        link.replaceFirst('/reader/', '/reader/?secret=abc'),
        '$link&invite=duplicate',
        '$link&next=other',
        link.replaceFirst(code, 'short'),
      ]) {
        expect(
          () => enteredDestination(address, tv: false, installations: store),
          throwsFormatException,
        );
      }
      expect(
        () => enteredDestination(link, tv: true, installations: store),
        throwsFormatException,
      );
      expect(jar.values, isEmpty);
    },
  );
  testWidgets(
    'the account QR link prefills only the invitation and waits for the reader',
    (t) async {
      const display = Display.phone;
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(display.w, display.h);
      addTearDown(t.view.reset);
      final api = StudioLibrary('independent', signedOut: true).open(tv: false);
      addTearDown(api.close);
      final code = 'a' * 43;
      await t.pumpWidget(
        presetWindow(display, ReaderApplication(api, invitation: 'wp-$code')),
      );
      await t.pumpAndSettle();
      final fields = t.widgetList<TextField>(find.byType(TextField)).toList();
      expect(fields.map((f) => f.controller?.text), ['', code, '']);
      expect(fields[1].obscureText, isTrue);
      expect(find.text('Save your recovery code'), findsNothing);
    },
  );
}
