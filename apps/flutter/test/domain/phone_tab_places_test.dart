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

  test('each tab is where the one on iOS 27.2 is', () {
    final row = TabRow(PortraitDock.row(width, 0).width, [
      ...[28.7, 34, 28, 47.7],
    ]);
    expect(row.capsule(0), closeTo(83.7, .5));
    expect(row.capsule(3), closeTo(91.2, .5));
    for (final (i, middle) in [66.9, 130.4, 194.3, 261.4].indexed) {
      expect(edge + row.center(i.toDouble()), closeTo(middle, .5));
      expect(row.indexAt(row.center(i.toDouble())), closeTo(i, .001));
    }
  });

  test('every tab keeps room for a finger on the narrowest phone', () {
    final row = TabRow(PortraitDock.row(320 - 2 * edge, 0).width, [
      ...[28.7, 34, 28, 47.7],
    ]);
    for (var i = 0; i < 4; i++) {
      final (from, to) = row.touch(i);
      expect(to - from, greaterThan(44));
      expect(row.center(i.toDouble()), inInclusiveRange(from, to));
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

  test('halfway down the player is nearly as narrow as the native one', () {
    final half = PortraitDock.player(.5), end = PortraitDock.player(1);
    expect(half.inset / end.inset, closeTo(.88, .03));
    final row = PortraitDock.row(width, .5);
    expect(row.width, lessThan(PortraitDock.tabs));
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
