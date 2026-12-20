import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/highlights.dart';
import 'package:wordperch_playground/data/offline/platform_store.dart';
import 'package:wordperch_playground/data/pairing.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/data/reading_models.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/studio/catalog.dart';
import 'package:wordperch_playground/studio/library.dart';

void main() {
  test(
    'Large catalogue keeps the author, series, and volume positions consistent',
    () async {
      final api = StudioLibrary('catalogue').open(tv: false);
      addTearDown(api.close);
      final browse = Browse(api);
      final writer = (await browse.search('Linden')).groups.single;
      expect(writer.count, 58);
      expect(writer.series, 6);
      final author = await browse.group(writer.type, writer.id);
      expect(author.books, hasLength(58));
      expect(author.read, 2);
      final matches = await browse.search('North Line');
      final series = matches.groups.single;
      expect(series.count, 6);
      final volumes = await browse.group(series.type, series.id);
      expect(volumes.authorId, writer.id);
      expect(volumes.books.map((b) => b.volumeNumber), [
        '1',
        '2',
        '3',
        '4',
        '5',
        '6',
      ]);
      expect(volumes.books[2].percent, 46);
      expect(volumes.next?.title, 'Cold Iron');
      final small = StudioLibrary('standard').open(tv: false);
      addTearDown(small.close);
      expect(
        (await Browse(small).group(writer.type, writer.id)).books,
        hasLength(2),
      );
      expect((await Browse(small).search('North Line')).groups, isEmpty);
    },
  );
  test('TV pairing renews locally without ever signing in', () async {
    final api = StudioLibrary('standard', signedOut: true).open(tv: true);
    addTearDown(api.close);
    final access = Access(api, browser: false);
    expect(await access.restore(), isNull);
    final pairing = Pairing(api);
    final first = await pairing.request('TV');
    expect(await pairing.exchange(first), isNull);
    await pairing.cancel(first);
    final second = await pairing.request('TV');
    expect(second['code'], isNot(first['code']));
    expect(await pairing.exchange(second), isNull);
    expect(await access.restore(), isNull);
    await pairing.cancel(second);
  });
  test(
    'Display links resolve an explicit preset and never infer a display account from width',
    () {
      expect(Display.values.map((d) => d.name).toSet(), hasLength(12));
      expect(preset('unknown').couch, isFalse);
      expect(Display.values.where((d) => d.couch).single, Display.tv);
    },
  );
  test(
    'An isolated session cannot reach device files or carry settings across resets',
    () async {
      final first = DeviceStorage({'reader.way': 'focus'});
      await first.isolate(() async {
        expect(platformStore(), isNull);
        expect(platformFiles, throwsStateError);
        final settings = await ReadingSettings.open('test', reader: 'u');
        expect(settings.way, ReadingWay.focus);
        settings.chooseWay(ReadingWay.listen);
        expect(
          (await ReadingSettings.open('test', reader: 'u')).way,
          ReadingWay.listen,
        );
      });
      expect(DeviceStorage.ephemeral, isNull);
      await DeviceStorage({}).isolate(() async {
        expect(
          (await ReadingSettings.open('test', reader: 'u')).way,
          ReadingWay.page,
        );
      });
    },
  );
  for (final tv in [false, true]) {
    test(
      'Studio shows filtered highlights without exposing personal notes on TV $tv',
      () async {
        final api = StudioLibrary('standard').open(tv: tv);
        addTearDown(api.close);
        final repo = Highlights(api);
        final page = await repo.page(const HighlightFilter(book: 'test'));
        expect(page.rows.single['quote'], contains('Mara'));
        expect(page.rows.single['note'], tv ? isEmpty : contains('bridge'));
        expect(page.rows.single.containsKey('body'), isFalse);
        expect(
          (await repo.page(const HighlightFilter(words: 'no-match'))).rows,
          isEmpty,
        );
      },
    );
    test(
      'Studio resolves each book through its own reader contract, TV $tv',
      () async {
        final api = StudioLibrary('standard').open(tv: tv);
        addTearDown(api.close);
        final shelf = Catalog(api);
        final books = (await shelf.page()).books;
        expect(books, hasLength(13));
        for (final b in books) {
          expect((await shelf.book(b.id)).title, b.title);
          final edition = await Editions(api).prepare(b.id);
          expect(edition.title, b.title);
          expect(edition.chapters, hasLength(3));
          final marks = await Editions(api).markup(edition.id, 'b');
          expect(marks.single['kind'], 'heading');
          expect(marks.single['start'], 0);
          expect(marks.single['end'], 'The map room'.length);
          expect(
            await Editions(api).chapter(edition, 'b'),
            contains('The map room'),
          );
        }
        final restore = Progress(api, 'test', 'u');
        await restore.save(href: 'b', offset: 34, revision: 0);
        expect((await restore.current())?.offset, 34);
        expect(await Progress(api, 'v1', 'u').current(), isNull);
      },
    );
  }
  test(
    'Studio model preferences start with sources only and cannot survive a reset',
    () async {
      ReadingModels setup(String state) {
        final api = StudioLibrary(state).open(tv: false);
        addTearDown(api.close);
        return ReadingModels(api, 'u');
      }

      final models = setup('standard');
      final first = await models.read();
      expect(first.defaultModel, 'source');
      final changed = await models.save(first, {'defaultModel': 'auto'});
      expect(changed.defaultModel, 'auto');
      await expectLater(models.save(first, {}), throwsA(isA<ApiFailure>()));
      expect((await setup('standard').read()).defaultModel, 'source');
      await expectLater(setup('restricted').read(), throwsA(isA<ApiFailure>()));
    },
  );
  test(
    'Empty, error, retry, long title, missing cover and restricted reader are distinct',
    () async {
      Catalog setup(String state) {
        final api = StudioLibrary(state).open(tv: false);
        addTearDown(api.close);
        return Catalog(api);
      }

      expect((await setup('empty').page()).books, isEmpty);
      final retry = setup('error');
      await expectLater(retry.page(), throwsA(isA<ApiFailure>()));
      expect((await retry.page()).books, isNotEmpty);
      expect((await setup('long').book('test')).title.length, greaterThan(80));
      expect(await setup('missing').cover('test'), isNull);
      expect((await Accounts(setup('restricted').api).me()).canAsk, isFalse);
    },
  );
}
