import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/glass_tone.dart';
import 'package:wordperch_playground/domain/menu_drop.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/menu_hold.dart';
import 'package:wordperch_playground/ui/menu_look.dart';
import 'package:wordperch_playground/ui/menu_mark.dart';
import 'package:wordperch_playground/ui/menu_rows.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

const _appleWidth = 250.0;
const _appleRow = 42.0;
const _appleInset = 10.0;
const _appleIconCentre = 41.0;
const _appleTextStart = 64.0;
const _appleSeparator = 78.0;
const _appleCorner = 31.0;

Widget _menu({double scale = 1, Tones tone = Tones.phoneDark}) => MaterialApp(
  home: MediaQuery(
    data: MediaQueryData(
      size: const Size(402, 874),
      textScaler: TextScaler.linear(scale),
    ),
    child: ToneScope(
      tone,
      child: Material(
        child: Align(
          alignment: Alignment.topLeft,
          child: Builder(
            builder: (context) => SizedBox(
              width: MenuLook.widthOf(context),
              child: Padding(
                padding: const EdgeInsets.all(MenuLook.inset),
                child: MenuRows<String>(
                  const [
                    GlassMenuItem('contents', 'Contents', Icons.list),
                    GlassMenuItem('find', 'Find in book', Icons.search),
                    null,
                    GlassMenuItem(
                      'delete',
                      'Delete',
                      Icons.delete_outline,
                      destructive: true,
                    ),
                  ],
                  top: const [
                    GlassMenuItem('ask', 'Ask', Icons.chat_bubble_outline),
                    GlassMenuItem('talk', 'Talk', Icons.graphic_eq),
                    GlassMenuItem('xray', 'X-Ray', Icons.people_outline),
                  ],
                  choose: (_) {},
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  ),
);

Rect _row(WidgetTester tester, String label) => tester.getRect(
  find.ancestor(of: find.text(label), matching: find.byType(MenuChoice)),
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a phone menu keeps the measures of the iOS 27.2 menu', (
    tester,
  ) async {
    await tester.pumpWidget(_menu());
    final contents = _row(tester, 'Contents');
    final find1 = _row(tester, 'Find in book');
    final mark = tester.getCenter(
      find.descendant(
        of: find.ancestor(
          of: find.text('Contents'),
          matching: find.byType(MenuChoice),
        ),
        matching: find.byType(MenuMark),
      ),
    );

    expect(contents.left, _appleInset);
    expect(contents.right, _appleWidth - _appleInset);
    expect(contents.height, _appleRow);
    expect(find1.top, contents.bottom);
    expect(mark.dx, moreOrLessEquals(_appleIconCentre, epsilon: .6));
    expect(mark.dy, moreOrLessEquals(contents.center.dy, epsilon: .6));
    expect(
      tester.getTopLeft(find.text('Contents')).dx,
      moreOrLessEquals(_appleTextStart, epsilon: .6),
    );
    expect(MenuDrop.corner, _appleCorner);
  });

  testWidgets('the top choices sit above one line, evenly spaced', (
    tester,
  ) async {
    await tester.pumpWidget(_menu());
    final tiles = [
      for (final label in ['Ask', 'Talk', 'X-Ray']) _row(tester, label),
    ];
    final line = tester.getCenter(find.byType(Divider).first).dy;

    expect({for (final tile in tiles) tile.top}, {_appleInset});
    expect({for (final tile in tiles) tile.width.round()}, hasLength(1));
    expect(line, moreOrLessEquals(_appleSeparator, epsilon: 1.5));
  });

  testWidgets('large text turns the top choices into rows that grow', (
    tester,
  ) async {
    await tester.pumpWidget(_menu(scale: 2));
    final ask = _row(tester, 'Ask'), talk = _row(tester, 'Talk');

    expect(talk.top, ask.bottom);
    expect(ask.height, greaterThan(_appleRow));
    expect(tester.takeException(), isNull);
  });

  Future<(Color, Color, Color)> lightWords(
    WidgetTester tester, {
    bool contrast = false,
  }) async {
    late (Color, Color, Color) words;
    await tester.pumpWidget(
      MediaQuery(
        data: MediaQueryData(highContrast: contrast),
        child: ToneScope(
          Tones.paper,
          child: Builder(
            builder: (context) {
              final look = MenuLook.of(context);
              words = (
                Tones.paint(context, look.danger(context)),
                Tones.paint(context, look.ink),
                Tones.paint(context, look.quiet),
              );
              return const SizedBox();
            },
          ),
        ),
      ),
    );
    return words;
  }

  double on(GlassTone glass, double page, Color words) {
    final grey = glass.over(page);
    final under = Color.from(alpha: 1, red: grey, green: grey, blue: grey);
    return (under.computeLuminance() + .05) / (words.computeLuminance() + .05);
  }

  testWidgets('words of a light menu stay readable over a dark cover', (
    tester,
  ) async {
    final (_, ink, quiet) = await lightWords(tester);
    for (final glass in [GlassTone.largeDay, GlassTone.largeContrastDay]) {
      for (var page = 0.0; page <= 1; page += .05) {
        expect(on(glass, page, ink), greaterThan(5.8));
        expect(on(glass, page, quiet), greaterThan(4.5));
      }
    }
    final (danger, _, _) = await lightWords(tester, contrast: true);
    expect(on(GlassTone.largeContrastDay, 0, danger), greaterThan(4.5));
  });

  testWidgets('the red of a light menu is the red of iOS 27.2 on its glass', (
    tester,
  ) async {
    final (danger, _, _) = await lightWords(tester);
    for (final (glass, apple) in const [
      (Color(0xfffefefe), Color(0xffff383c)),
      (Color(0xffebebeb), Color(0xfff73236)),
      (Color(0xffcbcbcb), Color(0xffea292d)),
      (Color(0xffababab), Color(0xffdc1f23)),
      (Color(0xff888888), Color(0xffce1519)),
      (Color(0xff85b3ff), Color(0xffe62935)),
      (Color(0xffa7a992), Color(0xffd91d1e)),
    ]) {
      final ours = Color.alphaBlend(danger, glass);
      expect(ours.r, moreOrLessEquals(apple.r, epsilon: .07));
      expect(ours.g, moreOrLessEquals(apple.g, epsilon: .05));
      expect(ours.b, moreOrLessEquals(apple.b, epsilon: .05));
    }
  });

  testWidgets('a dark menu with Increase Contrast has a red that reads', (
    tester,
  ) async {
    late Color danger, quiet;
    await tester.pumpWidget(
      MediaQuery(
        data: const MediaQueryData(highContrast: true),
        child: ToneScope(
          Tones.phoneDark,
          child: Builder(
            builder: (context) {
              final look = MenuLook.of(context);
              danger = Tones.paint(context, look.danger(context));
              quiet = Tones.paint(context, look.quiet);
              return const SizedBox();
            },
          ),
        ),
      ),
    );
    for (var page = 0.0; page <= 1; page += .05) {
      final grey = GlassTone.largeContrastNight.over(page);
      final under = Color.from(alpha: 1, red: grey, green: grey, blue: grey);
      for (final ink in [danger, quiet]) {
        expect(
          (ink.computeLuminance() + .05) / (under.computeLuminance() + .05),
          greaterThan(4.5),
        );
      }
    }
  });

  testWidgets('one held fill serves every row', (tester) async {
    await tester.pumpWidget(_menu());
    final finger = await tester.startGesture(
      tester.getCenter(find.text('Contents')),
    );
    await tester.pump(const Duration(milliseconds: 200));
    expect(find.byType(MenuHold), findsOneWidget);
    expect(
      tester.state<MenuHoldState>(find.byType(MenuHold)).places,
      hasLength(6),
    );
    await finger.up();
    await tester.pumpAndSettle();
  });
}
