import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/signed_out.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reader_exit.dart';

import 'queue_fixture.dart';
import 'support/two_readers.dart';

const _wide = Size(1440, 900), _phone = Size(402, 874);
const _removed =
    'The books and recordings you kept on this device are removed.';
const _desk = TargetPlatformVariant({TargetPlatform.linux});
const Json _book = {
  'bookId': 'harbor',
  'title': 'The Harbor',
  'editionId': 'new',
  'manifest': {'editionId': 'new', 'title': 'The Harbor', 'chapters': <Json>[]},
  'savedAt': 1,
  'texts': <String, String>{},
};

typedef _Answer = Future<http.Response> Function(http.Request request);

Future<http.Response> _done(http.Request request) async =>
    http.Response('', 204);

class _Browser {
  _Browser(this.tester, this.answer);
  final WidgetTester tester;
  final _Answer answer;
  final device = Device(MemoryStore());
  final calls = <String>[];
  late final LibrarySession session;
  bool left = false;

  List<String> get files => device.files.contents.keys.toList();

  Future<void> open(Size size, {bool? automatic}) async {
    tester.view
      ..physicalSize = size
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final api = Api(
      Uri.parse('https://books.example'),
      client: MockClient((request) {
        calls.add(request.url.path.split('/api/v2/').last);
        return answer(request);
      }),
    );
    await device.arrive(device.ann);
    if (automatic != null) {
      await device.books(device.ann).keep(_book, automatic: automatic);
    }
    session = LibrarySession(
      Access(api, browser: false),
      ReaderIdentity.fromJson({'id': 'ann', 'name': 'Ann', 'role': 'reader'}),
    );
    final downloads = session.downloads = Downloads(
      device.books(device.ann),
      api,
      'ann',
      allowed: true,
    );
    addTearDown(downloads.dispose);
    await tester.pumpWidget(
      MaterialApp(
        supportedLocales: readerLocales,
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              onPressed: () =>
                  signOutReader(context, session, () => left = true),
              child: const Text('go'),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('go'));
    await tester.pumpAndSettle();
  }

  Future<void> choose(String words) async {
    await tester.tap(find.text(words).last);
    await tester.pumpAndSettle();
  }
}

void main() {
  testWidgets('a wide window asks before a sign-out removes a kept book', (
    tester,
  ) async {
    final browser = _Browser(tester, _done);
    await browser.open(_wide, automatic: false);
    expect(find.textContaining(_removed), findsOneWidget);
    expect(browser.calls, isNot(contains('auth/logout')));
    await browser.choose('Cancel');
    expect(browser.left, isFalse);
    expect(browser.files, ['book-harbor']);

    await browser.choose('go');
    await browser.choose('Sign out');
    expect(browser.left, isTrue);
    expect(browser.files, isEmpty);
  }, variant: _desk);

  for (final (window, size) in [('wide window', _wide), ('phone', _phone)]) {
    for (final (kept, automatic) in [
      ('nothing', null),
      ('only what was saved by itself', true),
      ('a chosen book', false),
    ]) {
      testWidgets('a $window keeping $kept asks with the right words', (
        tester,
      ) async {
        final browser = _Browser(tester, _done);
        await browser.open(size, automatic: automatic);
        expect(find.text('Sign out of WordPerch?'), findsOneWidget);
        expect(
          find.textContaining(_removed),
          automatic == false ? findsOneWidget : findsNothing,
        );
        await browser.choose('Sign out');
        expect(browser.left, isTrue);
        expect(browser.files, isEmpty);
      }, variant: _desk);
    }
  }

  for (final (away, _Answer answer) in [
    ('is away', (_) => throw http.ClientException('No route to host')),
    ('is starting again', (_) async => http.Response('{}', 503)),
  ]) {
    testWidgets('a sign-out the server never got removes nothing: it $away', (
      tester,
    ) async {
      final browser = _Browser(tester, answer);
      await browser.open(_wide, automatic: false);
      await browser.choose('Sign out');
      expect(browser.left, isFalse);
      expect(browser.files, ['book-harbor']);
      expect((await browser.device.look(browser.device.ann)).books, ['harbor']);
      await tester.pump(const Duration(seconds: 30));
    }, variant: _desk);
  }

  for (final (ended, _Answer answer) in [
    ('ran out', (_) async => http.Response('{"state":"signed_out"}', 200)),
    ('was lost with the server’s own', (_) async => http.Response('{}', 401)),
    ('can’t be checked', (_) => throw http.ClientException('No route')),
  ]) {
    test(
      'books wait, hidden, for their reader when a sign-in $ended',
      () async {
        final device = Device(MemoryStore());
        await device.arrive(device.ann);
        await device.books(device.ann).keep(_book);
        final gone = await leaveIfSignedOutRemotely(
          Api(Uri.parse('https://books.example'), client: MockClient(answer)),
          store: () => device.store,
          files: () => device.files,
          sounds: () => null,
        );
        expect(gone, isFalse);
        expect((await device.look(device.bob)).books, isEmpty);
        await device.arrive(device.ann);
        expect((await device.look(device.ann)).books, ['harbor']);
      },
    );
  }

  test('books wait while the app is pointed at another address, until someone '
      'signs in there', () async {
    final device = Device(MemoryStore());
    await device.arrive(device.ann);
    await device.books(device.ann).keep(_book);
    await rememberOwner(device.store, null);
    expect((await device.look(device.elsewhere)).books, isEmpty);
    expect(device.files.contents, contains('book-harbor'));
    await device.arrive(device.ann);
    expect((await device.look(device.ann)).books, ['harbor']);

    await rememberOwner(device.store, null);
    await device.arrive(device.elsewhere);
    expect(device.files.contents, isEmpty);
  });
}
