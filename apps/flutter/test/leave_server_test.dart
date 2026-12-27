import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/tv_people.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reader_exit.dart';

import 'support/first_start.dart';
import 'support/tv_household.dart';

const _server = 'https://books.example.com';
const _patience = Duration(seconds: 3);

LibrarySession _session(Future<http.Response> Function(http.Request) answer) =>
    LibrarySession(
      Access(
        Api(Uri.parse(_server), client: MockClient(answer)),
        browser: false,
      ),
      ReaderIdentity.fromJson({'id': 'r', 'name': 'Reader', 'role': 'reader'}),
    );

Future<bool?> _change(
  WidgetTester tester,
  Future<http.Response> Function(http.Request) answer, {
  String language = 'en',
  String accept = 'Change',
  void Function()? asked,
}) => DeviceStorage({}).isolate(() async {
  final session = _session(answer);
  bool? missed;
  await tester.pumpWidget(
    MaterialApp(
      locale: Locale(language),
      supportedLocales: readerLocales,
      localizationsDelegates: const [
        ReaderStringsDelegate(),
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Builder(
        builder: (context) => TextButton(
          onPressed: () => changeReaderServer(
            context,
            session,
            ({unreached = false}) => missed = unreached,
          ),
          child: const Text('go'),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.text('go'));
  await tester.pumpAndSettle();
  asked?.call();
  await tester.tap(find.text(accept));
  await tester.pump();
  await tester.pump(_patience);
  await tester.pump();
  session.dispose();
  return missed;
});

void main() {
  testWidgets('changing server says what goes, and signs out at the old one', (
    tester,
  ) async {
    final calls = <String>[];
    final unreached = await _change(
      tester,
      (request) async {
        calls.add('${request.method} ${request.url.path}');
        return http.Response('', 204);
      },
      asked: () {
        expect(find.textContaining('books.example.com'), findsOneWidget);
        expect(
          find.textContaining('removes the books and recordings kept here'),
          findsOneWidget,
        );
        expect(calls, isEmpty);
      },
    );
    expect(unreached, isFalse);
    expect(calls, ['POST /api/v2/auth/logout']);
  });

  testWidgets('the same is said in Spanish', (tester) async {
    await _change(
      tester,
      (_) async => http.Response('', 204),
      language: 'es',
      accept: 'Cambiar',
      asked: () => expect(
        find.textContaining('quita los libros y las grabaciones guardados'),
        findsOneWidget,
      ),
    );
  });

  testWidgets('a sign-in that already ended is not a server out of reach', (
    tester,
  ) async {
    expect(
      await _change(tester, (_) async => http.Response('{}', 401)),
      isFalse,
    );
  });

  testWidgets('a server that never answers holds the change up for a moment', (
    tester,
  ) async {
    expect(
      await _change(tester, (_) => Completer<http.Response>().future),
      isTrue,
    );
  });

  testWidgets('the next page says in one line that the old one was away', (
    tester,
  ) async {
    await FirstStart.run(tester, remembered: Uri.parse(_server), (start) async {
      await start.frames(20);
      final change = tester
          .widget<ReaderApplication>(find.byType(ReaderApplication))
          .changeServer!;
      change(unreached: true);
      await start.frames(30);
      expect(start.onServerStep, isTrue);
      expect(start.remembered, isEmpty);
      expect(
        find.text(
          'Couldn’t reach books.example.com to sign out, so this device may stay on its list.',
        ),
        findsOneWidget,
      );
    });
  });

  test('a TV signs out everyone who reads on it', () async {
    final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
    final house = TvHousehold([alex, sam]);
    final vault = Shelf();
    final people = TvPeople(
      vault,
      TvHousehold.server,
      open: (cookies) => Api(
        TvHousehold.server,
        client: house.client,
        isDisplay: true,
        cookies: cookies,
      ),
      clear: () async {},
    );
    vault.values[people.secret] = TvHousehold.cookie(alex);
    await people.met();
    await people.add();
    vault.values[people.secret] = TvHousehold.cookie(sam);
    await people.met();
    expect([for (final one in people.all) one.name], ['Alex', 'Sam']);
    expect(await people.leave(_patience), isTrue);
    expect(house.log, containsAll(['Alex disconnected', 'Sam disconnected']));
    house.reachable = false;
    expect(await people.leave(_patience), isFalse);
    people.dispose();
  });
}
