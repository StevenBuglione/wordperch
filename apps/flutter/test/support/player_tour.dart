import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/corners/host.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'phone_tour.dart';
import 'targets.dart';

const playerCorners = ['Close book', 'Add bookmark', 'More', 'Reading mode'];
const wayNames = {
  ReadingWay.page: 'Page',
  ReadingWay.listen: 'Listen',
  ReadingWay.focus: 'Focus',
};

class PlayerTour {
  PlayerTour(this.tour);
  final PhoneTour tour;
  WidgetTester get tester => tour.tester;
  int actions = 0;

  ReadingSession get r =>
      tester.widget<CornersHost>(find.byType(CornersHost)).r;
  List<Target> get targets {
    final screen = Offset.zero & tester.view.physicalSize;
    return [
      for (final target in targetsOn(tester))
        if (target.place.width < screen.width * .8 ||
            target.place.height < screen.height * .5)
          target,
    ];
  }

  Rect? place(String name) => [
    for (final target in targets)
      if (target.name == name) target.place,
  ].firstOrNull;

  Future<void> tap(String name) async {
    final at = place(name);
    expect(at, isNotNull, reason: '$name among ${targets.map((t) => t.name)}');
    actions++;
    await tester.tapAt(at!.center);
    await tour.settle(40);
  }

  Future<void> choose(ReadingWay way) async {
    await tap('Reading mode');
    await tap(wayNames[way]!);
    await tour.settle(40);
  }

  Future<void> back() async {
    actions++;
    await tester.binding.handlePopRoute();
    await tour.settle(40);
  }

  int spent() {
    final made = actions;
    actions = 0;
    return made;
  }

  void clear(String where) {
    final screen = Offset.zero & tester.view.physicalSize;
    final all = targets;
    for (final (i, one) in all.indexed) {
      final seen = one.place.intersect(screen);
      final essential =
          playerCorners.contains(one.name) ||
          const {'Play', 'Pause', 'Chapters'}.contains(one.name) ||
          one.name.contains(' sentence') ||
          one.name.startsWith('Playback speed');
      if (essential) {
        expect(
          seen.width >= 44 && seen.height >= 44,
          isTrue,
          reason: '${one.name} is only ${seen.size} in $where',
        );
      }
      for (final other in all.skip(i + 1)) {
        if (other.name == one.name) continue;
        final both = one.place.intersect(other.place);
        expect(
          both.width > .5 && both.height > .5,
          isFalse,
          reason:
              '${one.name} at ${one.place} lies on '
              '${other.name} at ${other.place} in $where',
        );
      }
    }
  }
}

Future<void> openPlayer(
  WidgetTester tester,
  Future<void> Function(PlayerTour player) body, {
  Size screen = const Size(402, 874),
  FakeViewPadding? edges,
  double text = 1,
}) => PhoneTour.run(tester, screen: screen, edges: edges, textScale: text, (
  tour,
) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  final book = await tour.session.catalog.book('test');
  await tour.show(ReadingPage(tour.session, book, null));
  await tour.settle(40);
  await body(PlayerTour(tour));
});
