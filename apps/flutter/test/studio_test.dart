import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/offline/platform_store.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/studio/catalog.dart';
import 'package:wordperch_playground/studio/library.dart';

void main() {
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
