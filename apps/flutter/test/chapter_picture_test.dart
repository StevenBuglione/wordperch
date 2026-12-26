import 'dart:async';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chapter_picture.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';
import 'package:wordperch_playground/reader/page_layout.dart';
import 'package:wordperch_playground/ui/shown_picture.dart';

Future<Uint8List> cover(int width, int height) async {
  final recorder = ui.PictureRecorder();
  ui.Canvas(recorder).drawColor(const Color(0xff883322), BlendMode.src);
  final drawn = await recorder.endRecording().toImage(width, height);
  final data = await drawn.toByteData(format: ui.ImageByteFormat.png);
  drawn.dispose();
  return data!.buffer.asUint8List();
}

void main() {
  for (final (name, width, height, room, expected) in [
    ('a big cover', 1482, 2304, const Size(1920, 1080), const Size(695, 1080)),
    ('a small ornament', 60, 40, const Size(1920, 1080), const Size(60, 40)),
  ]) {
    testWidgets('$name is decoded no larger than it is shown', (t) async {
      late Size size;
      await t.runAsync(() async {
        final bytes = await cover(width, height);
        final done = shownPicture(
          bytes,
          room,
        ).resolve(ImageConfiguration.empty);
        final found = await _first(done);
        size = Size(found.width.toDouble(), found.height.toDouble());
        found.dispose();
      });
      expect(size.width, closeTo(expected.width, 1));
      expect(size.height, expected.height);
    });
  }

  Future<void> show(
    WidgetTester t,
    Future<Uint8List> Function() load,
    String label,
  ) => t.pumpWidget(
    MaterialApp(
      home: SizedBox(
        height: 300,
        child: ChapterPicture(load, label, ink: Colors.black),
      ),
    ),
  );

  test('an enlarged page keeps every pixel until the limit', () {
    ResizeImage shown(Size pixels) =>
        shownPicture(Uint8List(0), pixels) as ResizeImage;
    final page = shown(const Size(2160, 3240));
    expect((page.width, page.height), (2160, 3240));
    final strip = shown(const Size(2160, 27000));
    expect(strip.width! * strip.height!, lessThanOrEqualTo(mostShownPixels));
    expect(strip.width! / strip.height!, closeTo(2160 / 27000, .001));
  });

  testWidgets('a picture that fails is a quiet name, and is asked for again', (
    t,
  ) async {
    var asked = 0;
    Future<Uint8List> load() {
      asked++;
      return Future.error('gone');
    }

    await show(t, load, '');
    await t.pump();
    expect(find.text('Picture'), findsOneWidget);
    expect(asked, 1);
    await t.pumpWidget(const SizedBox());
    await show(t, load, '');
    await t.pump();
    expect(asked, 2);
  });

  for (final (name, width, height, density, shown) in [
    ('a big cover fills the height', 1482, 2304, 2.0, const Size(185, 288)),
    ('a tiny one grows to twice its pixels', 60, 40, 2.0, const Size(60, 40)),
    ('and no further on a plain screen', 60, 40, 1.0, const Size(120, 80)),
  ]) {
    testWidgets('alone on a page, $name', (t) async {
      t.view
        ..physicalSize = const Size(800, 600) * density
        ..devicePixelRatio = density;
      addTearDown(t.view.reset);
      await t.runAsync(() async {
        final bytes = await cover(width, height);
        await t.pumpWidget(
          MaterialApp(
            home: Center(
              child: SizedBox(
                height: 300,
                child: ChapterPicture(
                  () async => bytes,
                  '',
                  ink: Colors.black,
                  alone: true,
                ),
              ),
            ),
          ),
        );
        for (var i = 0; i < 20; i++) {
          await Future<void>.delayed(const Duration(milliseconds: 20));
          await t.pump();
        }
      });
      final raw = t.widget<RawImage>(find.byType(RawImage));
      final box = t.getSize(find.byType(RawImage));
      final drawn = applyBoxFit(
        raw.fit!,
        Size(raw.image!.width / raw.scale, raw.image!.height / raw.scale),
        box,
      ).destination;
      expect(box, const Size(800, 288));
      expect(raw.alignment, Alignment.center);
      expect(drawn.width, closeTo(shown.width, 1.5));
      expect(drawn.height, closeTo(shown.height, 1.5));
      expect(raw.image!.height, lessThanOrEqualTo(288 * density));
    });
  }

  test('only a page without words gives its picture the whole height', () {
    PageLayout page(String words) => PageLayout(
      words,
      const TextStyle(fontSize: 20),
      TextScaler.noScaling,
      const Size(400, 800),
      markup: ChapterStyle(words, [
        {'kind': 'figure', 'start': 0, 'end': 0, 'image': 'cover.jpg'},
      ]),
    );
    expect(page('').pictureOnly, isTrue);
    expect(page('').figureHeight, 800);
    expect(page('Words.').pictureOnly, isFalse);
    expect(page('Words.').figureHeight, 400 * .62);
  });

  testWidgets("a picture that fails shows the book's own words", (t) async {
    await show(t, () => Future.error('gone'), 'A lamp in the snow');
    await t.pump();
    expect(find.text('A lamp in the snow'), findsOneWidget);
  });
}

Future<ui.Image> _first(ImageStream stream) {
  final done = Completer<ui.Image>();
  late final ImageStreamListener listener;
  listener = ImageStreamListener((info, _) {
    done.complete(info.image.clone());
    info.dispose();
    stream.removeListener(listener);
  }, onError: done.completeError);
  stream.addListener(listener);
  return done.future;
}
