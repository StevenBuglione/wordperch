import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/study.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/sample_chapter.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    for (final font in ['Inter', 'Newsreader']) {
      await (FontLoader(
        font,
      )..addFont(rootBundle.load('assets/${font.toLowerCase()}.ttf'))).load();
    }
  });

  test('A recap is restored with the same passages', () async {
    final api = StudioLibrary('standard').open(tv: false);
    addTearDown(api.close);
    final study = Study(api, 'u', 'test');
    final recap = study.start();
    final first = await recap.read({
      'mode': 'recap',
      'choice': 'source',
      'depth': 'standard',
    });
    expect(first.sources, hasLength(3));
    expect(
      (await study.restore(recap.plan!.forReturn())).sources,
      first.sources,
    );
  });
  test(
    'Brief, story, detailed and character views keep their own evidence',
    () async {
      final api = StudioLibrary('missing').open(tv: false);
      addTearDown(api.close);
      final study = Study(api, 'u', 'test');
      for (final (depth, person, total) in [
        ('quick', null, 2),
        ('standard', null, 3),
        ('deep', null, 5),
        ('standard', 'Jory', 1),
      ]) {
        final page = await study.start().read({
          'mode': 'recap',
          'depth': depth,
          'person': ?person,
          'choice': 'source',
        });
        expect(checkedStudy(page), isTrue);
        expect(page.sources, hasLength(total));
        if (person != null) expect(page.sources.single['quote'], ferryLine);
      }
    },
  );
}
