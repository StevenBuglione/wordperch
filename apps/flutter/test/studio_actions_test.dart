import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/book_privacy.dart';
import 'package:wordperch_playground/data/book_questions.dart';
import 'package:wordperch_playground/data/bookmarks.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/model_usage.dart';
import 'package:wordperch_playground/data/pairing.dart';
import 'package:wordperch_playground/data/print_pages.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/data/remote.dart';
import 'package:wordperch_playground/data/shelf_repository.dart';
import 'package:wordperch_playground/domain/print_layout.dart';
import 'package:wordperch_playground/reader/book_ask/round.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/sample_books.dart';
import 'package:wordperch_playground/studio/sample_chapter.dart';
import 'package:wordperch_playground/studio/sample_plugins.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  Api open({String state = 'standard', bool tv = false, String? layout}) {
    final api = StudioLibrary(state, layout: layout).open(tv: tv);
    addTearDown(api.close);
    return api;
  }

  test(
    'A PDF bookmark uses the rendered words through the print adapter',
    () async {
      final api = open(layout: 'pdf');
      final pages = PrintPages(api, 'test');
      final layout = await pages.layout();
      final words = await pages.words(0, layout.pages.first.href);
      expect(words, isNotEmpty);
      final mark = markOn(layout, 0, 0, words);
      final places = Bookmarks(api, 'test');
      await places.addExcerpt(mark.href, mark.offset, mark.excerpt);
      expect((await places.list()).single.excerpt, contains('crossing'));
    },
  );
  test(
    'Mentions search stops at the end of the first sample chapter',
    () async {
      final reach = await Progress(open(), 'test', 'u').reach();
      expect(reach.href, 'a');
      expect(
        reach.offset,
        sampleChapter('The crossing', sampleBooks.first.line).length,
      );
      expect(reach.done, isFalse);
    },
  );

  test(
    'Studio TV requires review, stays in the sample and can disconnect',
    () async {
      final api = open();
      final link = Pairing(api);
      final remote = RemoteControl(api);
      expect(await link.devices(), isEmpty);
      await expectLater(
        link.approve('sample-tv', 'DEMO0001'),
        throwsA(isA<ApiFailure>()),
      );
      await expectLater(link.review('0000'), throwsA(isA<ApiFailure>()));
      final offer = await link.review('demo-0001');
      final id = offer['id'] as String;
      await link.approve(id, 'demo-0001');
      expect((await link.devices()).single['name'], 'Studio TV');
      await remote.command(id, 'play');
      final now = await remote.now(id);
      expect(now.playing, isTrue);
      expect(now.anchored, isTrue);
      expect(now.passage, riverLine);
      expect(await Pairing(open()).devices(), isEmpty);
      await link.revoke(id);
      expect(await link.devices(), isEmpty);
    },
  );

  test(
    'Studio keys, invitations and approvals stay in the sample session',
    () async {
      final api = open(state: 'owner');
      final invitation = await api.get(
        Operation.inviteReader,
        body: {'upstreamName': 'Sample'},
      );
      expect(invitation['code'], startsWith('STUDIO-'));
      expect((await api.get(Operation.adminReaders))['readers'], hasLength(2));
      final secret = await api.get(
        Operation.adminApiKeyCreate,
        body: {'label': 'Demo', 'expiresInDays': 30},
      );
      expect(secret['secret'], startsWith('STUDIO ONLY'));
      final keys = (await api.get(Operation.adminApiKeysList))['keys'] as List;
      expect(keys.single, isNot(contains('secret')));
      await api.call(
        Operation.adminApiKeyRevoke,
        path: {'id': secret['id'] as String},
      );
      expect(
        (((await api.get(Operation.adminApiKeysList))['keys'] as List).single
            as Json)['revokedAt'],
        isNotNull,
      );
      expect(
        (await open(state: 'owner').get(Operation.adminApiKeysList))['keys'],
        isEmpty,
      );
      final sample = await SamplePlugins.pick();
      await api.call(Operation.adminInstallPlugin, archive: sample);
      Future<List<Json>> plugins() async =>
          ((await api.get(Operation.getAdminPlugins))['plugins'] as List)
              .cast<Json>();
      expect((await plugins()).first['status'], 'AWAITING_APPROVAL');
      const id = {'id': 'palette'};
      await api.call(
        Operation.adminPluginApprove,
        path: id,
        body: {
          'permissions': ['library:read'],
        },
      );
      expect((await plugins()).first['status'], 'ENABLED');
      await api.call(Operation.adminPluginDisable, path: id);
      expect((await plugins()).first['status'], 'DISABLED');
      await api.call(Operation.deleteAdminPluginsId, path: id);
      expect(await plugins(), hasLength(1));
      await expectLater(
        open().call(Operation.adminInstallPlugin, archive: sample),
        throwsA(isA<ApiFailure>()),
      );
      sample.first = 0;
      await expectLater(
        api.call(Operation.adminInstallPlugin, archive: sample),
        throwsA(isA<ApiFailure>()),
      );
    },
  );

  test('Each exploration shortcut cites an actual sample passage', () async {
    final round = BookRound(BookQuestions(open(), 'u', 'test'));
    addTearDown(round.dispose);
    final chapter = sampleChapter('The crossing', sampleBooks.first.line);
    for (final q in [
      'Who are the characters so far?',
      'Chapter by chapter',
      'Make me a glossary',
      'Chart the most mentioned people',
      'My notes',
    ]) {
      await round.submit(q);
      expect(round.error, isNull, reason: q);
      final result = round.answer!;
      expect(result.moments, isNotEmpty, reason: q);
      for (final p in result.moments) {
        expect(
          chapter.substring(p['start'] as int, p['end'] as int),
          p['quote'],
        );
      }
      if (q == 'My notes') {
        expect(result.note?['body'], contains('missing bridge'));
      }
    }
  });
  test(
    'Page and print bookmarks survive a reload only inside their own sample',
    () async {
      for (final layout in [null, 'pdf', 'comic', 'scan']) {
        final api = open(layout: layout);
        final mark = await Bookmarks(
          api,
          'test',
        ).addExcerpt(layout == null ? 'a' : 'page/1', 3, 'A passage');
        expect((await Bookmarks(api, 'test').list()).single.id, mark.id);
        expect(await Bookmarks(api, 'v1').list(), isEmpty);
        expect(await Bookmarks(open(), 'test').list(), isEmpty);
        await Bookmarks(api, 'test').remove(mark);
        expect(await Bookmarks(api, 'test').list(), isEmpty);
      }
    },
  );
  test(
    'Book privacy is scoped, revision checked and separate from receipts',
    () async {
      final api = open();
      final privacy = BookPrivacy(api, 'u', 'test');
      final start = await privacy.read();
      final next = await privacy.toggle(start);
      expect(next.blocked, isTrue);
      expect(await privacy.read(), next);
      await expectLater(
        privacy.toggle(start),
        throwsA(isA<ApiFailure>().having((e) => e.status, 'status', 409)),
      );
      expect((await BookPrivacy(api, 'u', 'v1').read()).blocked, isFalse);
      expect((await privacy.toggle(next)).blocked, isFalse);
      expect(await ModelUsage(api, 'u').list(), isEmpty);
    },
  );
  test(
    'Owner edits are isolated from new sessions and from reader access',
    () async {
      final api = open(state: 'owner');
      await api.call(Operation.updateAdminHome, body: {'frozen': true});
      expect((await api.get(Operation.adminHome))['frozen'], '2026-11-01');
      await api.call(Operation.updateAdminHome, body: {'frozen': false});
      expect((await api.get(Operation.adminHome))['frozen'], isNull);
      await api.call(
        Operation.updateAdminSettings,
        body: {'signInCovers': false},
      );
      expect((await api.get(Operation.adminSettings))['signInCovers'], false);
      expect(
        (await open(
          state: 'owner',
        ).get(Operation.adminSettings))['signInCovers'],
        isNull,
      );
      await api.call(
        Operation.adminLibraryOrder,
        body: {
          'ids': ['c', 'b'],
        },
      );
      await api.call(
        Operation.adminLibraryEnable,
        path: {'id': 'c'},
        body: {'readerAccounts': true},
      );
      final rows =
          ((await api.get(Operation.adminLibraries))['libraries'] as List)
              .cast<Json>();
      expect(rows.map((e) => e['id']), ['a', 'c', 'b']);
      expect(rows[1]['readerAccounts'], true);
      await expectLater(
        open().call(
          Operation.updateAdminSettings,
          body: {'signInCovers': false},
        ),
        throwsA(isA<ApiFailure>()),
      );
    },
  );

  test(
    'Book actions are scoped to a sample title and a single session',
    () async {
      final api = open();
      final browse = Browse(api);
      await browse.change('v1', 'next', true);
      await browse.change('v1', 'rating', 'liked');
      expect(await browse.marks('v1'), containsPair('next', true));
      expect(await browse.marks('v1'), containsPair('rating', 'liked'));
      expect((await browse.marks('test'))['rating'], isNull);
      expect((await Browse(open()).marks('v1'))['next'], isNull);
      await browse.reset('v1');
      expect(
        (await Catalog(
          api,
        ).page(status: 'unread')).books.any((b) => b.id == 'v1'),
        isTrue,
      );
    },
  );
  test(
    'Reading lists and custom collections support adding and removing books',
    () async {
      final api = open();
      final shelves = ShelfRepository(api);
      final list = (await shelves.updateList('test', title: 'Rivers')).single;
      expect(list['has'], isTrue);
      expect((await shelves.lists(book: 'v1')).single['has'], isFalse);
      expect(
        (await shelves.updateList('test', list: list)).single['has'],
        isFalse,
      );
      final entry = await shelves.save({
        'kind': 'collection',
        'name': 'Harbours',
      });
      final id = entry['id'] as String;
      await shelves.change(id, 'v1');
      expect((await Catalog(api).page(shelf: id)).books.single.id, 'v1');
      await shelves.change(id, 'v1', remove: true);
      expect((await Catalog(api).page(shelf: id)).books, isEmpty);
    },
  );
}
