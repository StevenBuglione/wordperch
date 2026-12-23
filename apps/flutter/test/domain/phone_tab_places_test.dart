import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/portrait_dock.dart';
import 'package:wordperch_playground/ui/phone_tab_places.dart';

void main() {
  const screen = 402.0, tall = 874.0, safe = 34.0;
  final edge = PortraitDock.edge(screen);
  final width = screen - 2 * edge;
  final bottom = tall - PortraitDock.floor(safe);
  final top = bottom - PortraitDock.tabs;

  Rect onScreen(Rect rect) => rect.shift(Offset(edge, top));

  void near(Rect ours, Rect apple) {
    for (final (a, b) in [
      (ours.left, apple.left),
      (ours.top, apple.top),
      (ours.width, apple.width),
      (ours.height, apple.height),
    ]) {
      expect(a, closeTo(b, 1), reason: '$ours beside $apple');
    }
  }

  test('the open bar sits where the native one does', () {
    near(
      onScreen(PortraitDock.row(width, 0)),
      const Rect.fromLTWH(21, 791, 290, 62),
    );
    near(
      onScreen(PortraitDock.search(width, 0)),
      const Rect.fromLTWH(319, 791, 62, 62),
    );
    final player = PortraitDock.player(0);
    near(
      Rect.fromLTRB(
        edge + player.inset,
        bottom - player.bottom - PortraitDock.height,
        screen - edge - player.inset,
        bottom - player.bottom,
      ),
      const Rect.fromLTWH(21, 735, 360, 48),
    );
  });

  test('each tab is where the native one is', () {
    final row = TabRow(PortraitDock.row(width, 0).width, 4);
    expect(row.capsule, closeTo(76, 1));
    for (final (i, left) in [25.0, 93.67, 162.33, 231.0].indexed) {
      expect(
        edge + row.center(i.toDouble()) - row.capsule / 2,
        closeTo(left, 1),
      );
      expect(row.indexAt(row.center(i.toDouble())), closeTo(i, .001));
    }
  });

  test('the folded bar sits where the native one does', () {
    near(
      onScreen(PortraitDock.row(width, 1)),
      const Rect.fromLTWH(28, 798, 48, 48),
    );
    near(
      onScreen(PortraitDock.search(width, 1)),
      const Rect.fromLTWH(326, 798, 48, 48),
    );
    final player = PortraitDock.player(1);
    expect(edge + player.inset, closeTo(84, 1));
    expect(bottom - player.bottom - PortraitDock.height, closeTo(798, 1));
  });

  test('the pieces melt together only while they move', () {
    expect(PortraitDock.melt(0), 0);
    expect(PortraitDock.melt(1), closeTo(0, .001));
    expect(PortraitDock.melt(.5), greaterThan(8));
  });

  test('the bar keeps clear of the bottom of every phone', () {
    expect(PortraitDock.floor(0), 12);
    expect(PortraitDock.floor(34), 21);
    expect(PortraitDock.floor(48), 56);
    expect(PortraitDock.floor(34, keyboard: true), 10);
  });
}
