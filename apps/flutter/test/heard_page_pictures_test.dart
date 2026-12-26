@Tags(['impeller'])
library;

import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';

import 'support/evening.dart' show phone;
import 'support/phone_tour.dart';
import 'support/recording.dart';
import 'support/tv_sofa.dart';

final _folder = Platform.environment['HEARD_PICTURES'];

const _names = ['The Window', 'Time Passes', 'The Lighthouse'];

const _about =
    'A family and its guests spend their summers in a house by the sea. '
    'A trip to the lighthouse is promised, put off, and made at last ten '
    'years later, when much in the house has changed.';

typedef _Kind = ({String name, List<String?> names, Rect? cut});

const _kinds = <_Kind>[
  (name: 'named', names: _names, cut: Rect.fromLTWH(0, 0, 1, 1)),
  (name: 'bright', names: _names, cut: Rect.fromLTWH(0, 0, .001, .001)),
  (name: 'long', names: _names, cut: Rect.fromLTWH(0, 0, .002, .002)),
  (name: 'square', names: _names, cut: Rect.fromLTWH(0, .3, 1, .667)),
  (name: 'unnamed', names: [null, null, null, null, null, null], cut: null),
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  void again(RenderObject object) => object
    ..markNeedsPaint()
    ..visitChildren(again);

  Future<void> save(WidgetTester tester, String name) async {
    final folder = _folder;
    if (folder == null) return;
    await tester.runAsync(() async {
      GlassBend.ready.value ??= await ui.FragmentProgram.fromAsset(
        'shaders/glass.frag',
      );
    });
    debugDisableShadows = false;
    final root = tester.binding.renderViews.first;
    again(root);
    await tester.pump(const Duration(milliseconds: 60));
    await tester.runAsync(() async {
      final picture = await (root.debugLayer! as OffsetLayer).toImage(
        Offset.zero & tester.view.physicalSize,
      );
      final data = await picture.toByteData(format: ui.ImageByteFormat.png);
      File('$folder/$name.png')
        ..parent.createSync(recursive: true)
        ..writeAsBytesSync(data!.buffer.asUint8List());
      picture.dispose();
    });
    debugDisableShadows = true;
    again(root);
    await tester.pump(const Duration(milliseconds: 60));
  }

  Future<Uint8List> cover(Rect cut) async {
    final bytes = File(
      'assets/welcome/to-the-lighthouse.jpg',
    ).readAsBytesSync();
    final whole = (await (await ui.instantiateImageCodec(
      bytes,
    )).getNextFrame()).image;
    final from = Rect.fromLTWH(
      cut.left * whole.width,
      cut.top * whole.height,
      cut.width * whole.width,
      cut.height * whole.height,
    );
    final bright = cut.width < .01;
    final size = bright ? const Size(600, 600) : from.size;
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    bright
        ? canvas.drawRect(
            Offset.zero & size,
            Paint()
              ..shader = ui.Gradient.linear(Offset.zero, const Offset(0, 600), [
                const Color(0xffffffff),
                const Color(0xfffff3c4),
              ]),
          )
        : canvas.drawImageRect(whole, from, Offset.zero & size, Paint());
    final picture = await recorder.endRecording().toImage(
      size.width.round(),
      size.height.round(),
    );
    final data = await picture.toByteData(format: ui.ImageByteFormat.png);
    return data!.buffer.asUint8List();
  }

  Future<Recording> recording(WidgetTester tester, _Kind kind) async {
    final cut = kind.cut;
    final jacket = cut == null ? null : await tester.runAsync(() => cover(cut));
    return Recording(
        title: switch (kind.name) {
          'long' =>
            'The Long Winter Crossing of the Northern Sea and Other Tales',
          _ when jacket == null => 'The Night Ferry',
          _ => 'To the Lighthouse',
        },
        author: jacket == null ? 'Mara Ellison' : 'Virginia Woolf',
        names: kind.names,
        chapterHere: 2,
        leftInBook: const Duration(hours: 6, minutes: 24),
        jacket: jacket,
      )
      ..about = _about
      ..year = 2019
      ..bookLength = const Duration(hours: 8, minutes: 12);
  }

  for (final kind in _kinds) {
    for (final (device, size, edges) in const [
      ('phone', phone, FakeViewPadding(top: 59, bottom: 34)),
      ('tablet', Size(1180, 820), FakeViewPadding(top: 24, bottom: 20)),
      ('web', Size(1440, 900), FakeViewPadding.zero),
    ]) {
      testWidgets(
        '$device ${kind.name}',
        (tester) =>
            PhoneTour.run(tester, screen: size, edges: edges, (tour) async {
              final book = await recording(tester, kind)
                ..playing = true;
              await tour.show(HeardPage(tour.session, book, close: () {}));
              for (var i = 0; i < 4; i++) {
                await tour.loadPictures();
              }
              await save(tester, '$device-${kind.name}');
              if (device == 'phone') {
                await tour.tap('Chapters');
                await tour.settle();
                await save(tester, '$device-${kind.name}-chapters');
              }
            }),
      );
    }

    testWidgets(
      'tv ${kind.name}',
      (tester) => TvSofa.run(tester, (sofa) async {
        final book = await recording(tester, kind)
          ..playing = true;
        await sofa.tour.show(HeardPage(sofa.session, book, close: () {}));
        for (var i = 0; i < 4; i++) {
          await sofa.tour.loadPictures();
        }
        await save(tester, 'tv-${kind.name}-playing');
        if (kind.name == 'square') {
          await tester.sendKeyEvent(LogicalKeyboardKey.select);
          for (var i = 1; i < 8; i++) {
            await tester.pump(const Duration(milliseconds: 40));
            await save(tester, 'tv-moves-$i');
          }
          await sofa.tour.settle(4);
        } else {
          await sofa.press(LogicalKeyboardKey.select);
        }
        await sofa.tour.settle();
        await save(tester, 'tv-${kind.name}-paused');
        await sofa.press(LogicalKeyboardKey.arrowDown);
        await sofa.tour.settle();
        await save(tester, 'tv-${kind.name}-pills');
        await sofa.press(LogicalKeyboardKey.arrowDown);
        await sofa.tour.settle();
        await save(tester, 'tv-${kind.name}-info');
        await sofa.press(LogicalKeyboardKey.arrowUp);
        await sofa.press(LogicalKeyboardKey.arrowRight);
        await sofa.press(LogicalKeyboardKey.arrowDown);
        await sofa.tour.settle();
        await save(tester, 'tv-${kind.name}-chapters');
        await sofa.press(LogicalKeyboardKey.arrowUp);
        await sofa.press(LogicalKeyboardKey.arrowRight);
        await sofa.tour.settle();
        await save(tester, 'tv-${kind.name}-more');
      }),
    );
  }
}
