import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/focus_design.dart';
import 'package:wordperch_playground/domain/page_theme.dart';

double _light(int color) {
  double part(int shift) {
    final v = ((color >> shift) & 0xff) / 255;
    return v <= .04045
        ? v / 12.92
        : math.pow((v + .055) / 1.055, 2.4) as double;
  }

  return .2126 * part(16) + .7152 * part(8) + .0722 * part(0);
}

double _contrast(int a, int b) {
  final one = _light(a), two = _light(b);
  return (math.max(one, two) + .05) / (math.min(one, two) + .05);
}

Future<void> _with(
  Map<String, String> saved,
  Future<void> Function(ReadingSettings look) body, {
  String? book,
}) => DeviceStorage(
  saved,
).isolate(() async => body(await ReadingSettings.open(book)));

FocusCollection _focus(Map<String, Object?> data) =>
    FocusCollection.read(jsonEncode({'v': 1, ...data}));

void main() {
  test('every theme is easy to read in light and dark', () {
    for (final theme in PageTheme.values) {
      for (final colors in [theme.light, theme.dark]) {
        expect(_contrast(colors.paper, colors.ink), greaterThan(7));
        expect(_contrast(colors.paper, colors.accent), greaterThan(4.5));
      }
    }
  });

  test('the four earlier page colours keep their place', () async {
    const places = {
      'night': (PageTheme.perch, PageShade.dark),
      'paper': (PageTheme.perch, PageShade.light),
      'graphite': (PageTheme.mist, PageShade.dark),
      'sepia': (PageTheme.parchment, PageShade.light),
    };
    for (final MapEntry(:key, :value) in places.entries) {
      await _with({'reader.theme': key}, (look) async {
        expect((look.theme, look.chosenShade), value);
        expect(look.shadeOn(phone: true), value.$2);
      });
    }
  });

  test('a phone follows the app until the reader chooses light or dark', () {
    return _with({}, (look) async {
      expect(look.chosenShade, isNull);
      expect(look.shadeOn(phone: true), PageShade.match);
      expect(look.shadeOn(phone: false), PageShade.dark);
      look.chooseTheme(PageTheme.moss);
      expect((look.theme, look.chosenShade), (PageTheme.moss, null));
      look.resetTheme();
      expect(look.shadeOn(phone: true), PageShade.match);
      look.chooseShade(PageShade.dark);
      look.chooseTheme(PageTheme.harbor);
      expect(look.shadeOn(phone: true), PageShade.dark);
    });
  });

  test('an earlier page colour keeps its light through a new theme', () {
    return _with({'reader.theme': 'night'}, (look) async {
      look.chooseTheme(PageTheme.moss);
      expect((look.theme, look.chosenShade), (PageTheme.moss, PageShade.dark));
    });
  });

  test('a book keeps its own page colour beside an unset phone', () async {
    const saved = {'reader.theme@one': 'graphite'};
    await _with(saved, book: 'one', (look) async {
      expect(look.shadeOn(phone: true), PageShade.dark);
    });
    await _with(saved, book: 'two', (look) async {
      expect(look.shadeOn(phone: true), PageShade.match);
    });
  });

  test(
    'earlier type choices stay as customised values',
    () => _with(
      {
        'reader.theme': 'sepia',
        'reader.font': 'inter',
        'reader.spacing': 'airy',
        'reader.margins': 'wide',
        'reader.paragraphs': 'large',
      },
      (look) async {
        expect(look.theme, PageTheme.parchment);
        expect((look.serif, look.spacing), (false, 1.3));
        final kept = look.adjustments(PageTheme.parchment);
        expect(kept['font'], 'inter');
        expect(kept['paragraphs'], 'large');
        look.chooseTheme(PageTheme.harbor);
        expect((look.spacing, look.get('paragraphs')), (1.0, null));
        look.chooseTheme(PageTheme.parchment);
        expect((look.serif, look.spacing), (false, 1.3));
        expect(
          (look.chosenShade, look.get('paragraphs')),
          (PageShade.light, 'large'),
        );
        look.resetTheme();
        expect(look.adjustments(PageTheme.parchment), isEmpty);
        expect(look.serif, isTrue);
      },
    ),
  );

  test(
    'a choice made in one book applies to every book',
    () => _with(
      {'reader.theme@one': 'sepia', 'reader.theme@two': 'graphite'},
      book: 'one',
      (look) async {
        look.chooseTheme(PageTheme.moss);
        final one = await ReadingSettings.open('one');
        final two = await ReadingSettings.open('two');
        final three = await ReadingSettings.open('three');
        expect((one.theme, three.theme), (PageTheme.moss, PageTheme.moss));
        expect(two.theme, PageTheme.mist);
      },
    ),
  );

  test('an untouched Focus takes on the shared theme', () {
    final fresh = _focus({'selected': 0});
    expect(fresh.own, isFalse);
    expect(fresh.pageBrightness, 100);
  });

  test('a customised Focus looks the same until a theme is chosen', () {
    final custom = const FocusDesign(
      FocusPreset.midnight,
    ).set(FocusDial.size, 130).toggle(FocusMark.top, true);
    final old = FocusCollection()
      ..select(FocusPreset.midnight.index)
      ..update(custom);
    final saved = jsonDecode(old.encode()) as Map<String, dynamic>
      ..remove('own')
      ..remove('shared')
      ..remove('everywhere')
      ..['brightness'] = 60;
    final back = FocusCollection.read(jsonEncode(saved));
    expect(back.own, isTrue);
    expect(back.current.value(FocusDial.size), 130);
    expect(back.current.preset.nearest, (PageTheme.harbor, false));
    expect((back.brightness, back.pageBrightness), (60, 100));
    back.followTheme();
    expect(back.own, isFalse);
    expect(back.current.value(FocusDial.size), 130);
    expect(back.current.enabled(FocusMark.top), isTrue);
    final again = FocusCollection.read(back.encode());
    expect((again.own, again.current.value(FocusDial.size)), (false, 130));
  });

  test('size steps end where the scale ends', () {
    const page = SizeSteps.page;
    expect((page.larger(1), page.smaller(1)), (1.1, .9));
    expect((page.larger(2), page.smaller(.5)), (null, null));
    expect((page.larger(1.05), page.filled(1.05)), (1.1, 5));
  });
}
