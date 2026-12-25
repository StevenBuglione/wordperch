import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/print_camera.dart';

const screen = Size(1920, 1080);

void main() {
  final pair = PrintCamera.fit([.7, .7], const Size(1920, 1080));

  PrintCamera close({
    bool rtl = false,
    bool atEnd = false,
    double zoom = 1.6,
  }) => PrintCamera.opening(
    screen: screen,
    pages: pair,
    zoom: zoom,
    rtl: rtl,
    atEnd: atEnd,
  );

  test('two pages fill the height and meet in the middle', () {
    expect(pair.first.height, 1080);
    final whole = close(zoom: 1);
    expect(whole.origin.dx + pair.first.width, closeTo(960, .001));
    expect(whole.origin.dy, 0);
  });

  test('a wide page is as wide as the screen and centred', () {
    final wide = PrintCamera.fit([2.4], screen);
    expect(wide.single.width, 1920);
    final camera = PrintCamera(screen: screen, pages: wide, zoom: 1);
    expect(camera.origin.dy, (1080 - 800) / 2);
  });

  test('Down reads a page to its foot, then the page beside it', () {
    PrintCamera? camera = close();
    final read = <(int, double)>[];
    while (camera != null) {
      read.add((camera.page, camera.down));
      camera = camera.vertically(1);
    }
    expect(read.first, (0, 0.0));
    expect(read.map((at) => at.$1).toSet(), {0, 1});
    expect(read.last, (1, 1.0));
    expect(read.indexOf((0, 1.0)) + 1, read.indexOf((1, 0.0)));
  });

  test('Up goes back the same way', () {
    PrintCamera? camera = close(atEnd: true);
    var steps = 0;
    while (camera!.vertically(-1) != null) {
      camera = camera.vertically(-1);
      steps++;
      expect(steps, lessThan(20));
    }
    expect((camera.page, camera.down), (0, 0.0));
  });

  test('a page read from the right starts at its right', () {
    final broad = PrintCamera.fit([.9, .9], screen);
    final camera = PrintCamera.opening(
      screen: screen,
      pages: broad,
      zoom: 2.4,
      rtl: true,
    );
    expect(camera.page, 0);
    expect(camera.across, 1);
    final right = camera.origin.dx + 2 * broad.first.width * 2.4;
    expect(right, closeTo(1920, .001));
    expect(camera.sideways(1), isNull);
    PrintCamera? at = camera;
    while (at!.page == 0) {
      at = at.sideways(-1);
    }
    expect(at.page, 1);
  });

  test('the page never leaves the screen', () {
    for (final rtl in [false, true]) {
      for (final zoom in [1.6, 2.4]) {
        PrintCamera? camera = close(rtl: rtl, zoom: zoom);
        while (camera != null) {
          expect(camera.origin.dy, lessThanOrEqualTo(.001));
          expect(
            camera.origin.dy + pair.first.height * zoom,
            greaterThanOrEqualTo(1080 - .001),
          );
          camera = camera.vertically(1);
        }
      }
    }
  });

  test('OK comes closer twice and then shows the whole page', () {
    expect(PrintCamera.after(1), 1.6);
    expect(PrintCamera.after(1.6), 2.4);
    expect(PrintCamera.after(2.4), 1);
  });
}
