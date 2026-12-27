import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/top_veil.dart';
import 'package:wordperch_playground/ui/clear_top.dart';
import 'package:wordperch_playground/ui/ground.dart';
import 'package:wordperch_playground/ui/ground_sheet.dart';
import 'package:wordperch_playground/ui/riding_title.dart';
import 'package:wordperch_playground/ui/tones.dart';
import 'package:wordperch_playground/ui/typography.dart';

import 'support/titles_through.dart';

const _wide = 402, _high = 500, _beside = 60, _letter = 9.0, _words = 21.0;

void main() {
  late ScrollController scroll;
  late GlobalKey sheet;

  Future<void> open(
    WidgetTester tester, {
    required double clock,
    required bool paper,
    double? title,
    bool listed = false,
    Widget Function(Widget title) worn = _still,
  }) async {
    tester.view
      ..physicalSize = Size(_wide.toDouble(), _high.toDouble())
      ..devicePixelRatio = 1
      ..padding = FakeViewPadding(top: clock);
    addTearDown(tester.view.reset);
    scroll = ScrollController();
    addTearDown(scroll.dispose);
    sheet = GlobalKey();
    final tones = paper ? Tones.paper : Tones.phoneDark;
    final ink = paper ? Colors.black : Colors.white;
    await tester.pumpWidget(
      MaterialApp(
        home: MediaQuery(
          data: MediaQueryData(size: Size(_wide.toDouble(), _high.toDouble())),
          child: RepaintBoundary(
            key: sheet,
            child: ToneScope(
              tones,
              child: GroundSheet(
                child: ToneGround(
                  tones.canvas,
                  child: RidingTitles(
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                        ColoredBox(color: tones.canvas),
                        ClearTop(
                          clock: clock,
                          child: ListView.builder(
                            controller: scroll,
                            padding: EdgeInsets.zero,
                            itemExtent: _letter,
                            itemBuilder: (_, i) => ColoredBox(
                              color: i.isEven ? ink : tones.canvas,
                              child: listed && i == 4
                                  ? const BarTitle(SizedBox.expand())
                                  : null,
                            ),
                          ),
                        ),
                        if (title != null)
                          Positioned(
                            top: clock + title,
                            left: 150,
                            width: 100,
                            height: _words,
                            child: worn(const BarTitle(SizedBox.expand())),
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Future<List<Color>> column(WidgetTester tester, double scrolled) async {
    scroll.jumpTo(scrolled);
    for (var i = 0; i < 4; i++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    final picture =
        sheet.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    final bytes = await tester.runAsync(() async {
      final image = await picture.toImage();
      final data = await image.toByteData();
      image.dispose();
      return data!;
    });
    return [
      for (var y = 0; y < _high; y++)
        Color(0xff000000 | bytes!.getUint32((y * _wide + _beside) * 4) >> 8),
    ];
  }

  double between(List<Color> rows) {
    final light = rows.reduce(
      (a, b) => a.computeLuminance() > b.computeLuminance() ? a : b,
    );
    final dark = rows.reduce(
      (a, b) => a.computeLuminance() < b.computeLuminance() ? a : b,
    );
    return contrast(light, dark);
  }

  for (final paper in [false, true]) {
    final look = paper ? 'light' : 'dark';
    for (final (where, clock) in [('no clock', 0.0), ('a clock', 59.0)]) {
      for (final title in [6.0, 11.5, 28.0, 44.0]) {
        testWidgets(
          'letters never show through a title $title down, $where, $look',
          (tester) async {
            await open(tester, clock: clock, paper: paper, title: title);
            final from = (clock + title).ceil();
            for (var by = TopVeil.arrives; by < 40; by++) {
              final rows = await column(tester, by);
              expect(
                between(rows.sublist(from, from + _words.floor())),
                lessThan(faintest),
                reason: 'scrolled by $by',
              );
            }
          },
        );
      }
    }

    testWidgets('a page at rest is whole under its title, $look', (
      tester,
    ) async {
      await open(tester, clock: 0, paper: paper, title: 28);
      expect(
        between((await column(tester, 0)).sublist(0, 100)),
        greaterThan(12),
      );
    });

    for (final (name, title, worn) in [
      ('without a title', null, _still),
      ('whose title rides away', 6.0, RidingTitle.new),
      ('whose title has not arrived', 6.0, _unseen),
    ]) {
      testWidgets('a page $name has no band without a clock, $look', (
        tester,
      ) async {
        await open(tester, clock: 0, paper: paper, title: title, worn: worn);
        for (final by in [8.0, 20.0, 60.0, 200.0]) {
          final rows = await column(tester, by);
          for (var y = 0; y < 100; y += 18) {
            expect(
              between(rows.sublist(y, y + 18)),
              greaterThan(12),
              reason: '$y down, scrolled by $by',
            );
          }
        }
      });
    }
  }

  testWidgets('a title in the list or far down leaves the page whole', (
    tester,
  ) async {
    await open(tester, clock: 0, paper: false, title: 300, listed: true);
    final rows = await column(tester, 20);
    for (var y = 0; y < _high - 18; y += 18) {
      expect(between(rows.sublist(y, y + 18)), greaterThan(12), reason: '$y');
    }
  });

  test('the fade only moves for a title that stands low', () {
    double under(double foot, [double shown = 1]) =>
        TopVeil.under(foot, clock: 59, shown: shown);
    const apple = 31.0, library = 38.5, chats = 40.5;
    const large = 41.0, settings = 48.5;
    expect(under(59 + apple), 59);
    expect(under(59 + library), 59);
    expect(under(59 + chats), 59);
    expect(under(59 + large), 59 + large - TopVeil.holds);
    expect(under(59 + settings), 59 + settings - TopVeil.holds);
    expect(
      under(59 + settings, .5),
      closeTo(59 + (settings - TopVeil.holds) / 2, .001),
    );
    expect(under(59 + settings, 0), 59);
    for (var foot = apple; foot < 80; foot += .5) {
      final covered = TopVeil.share(foot - (under(59 + foot) - 59));
      expect(covered, greaterThan(.93), reason: 'a title ending at $foot');
    }
  });
}

Widget _still(Widget title) => title;
Widget _unseen(Widget title) => ArrivingTitle(title, under: 0);
