import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/ground.dart';
import 'package:wordperch_playground/ui/ground_sheet.dart';
import 'package:wordperch_playground/ui/phone_tabs.dart';
import 'package:wordperch_playground/ui/tones.dart';

void main() {
  testWidgets('the chosen tab follows a page that stops at once', (
    tester,
  ) async {
    tester.view
      ..physicalSize = const Size(402, 874)
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final page = ValueNotifier(Colors.black);
    addTearDown(page.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: ToneScope(
          Tones.phoneDark,
          child: GroundSheet(
            child: Material(
              child: Stack(
                children: [
                  Positioned.fill(
                    child: ValueListenableBuilder(
                      valueListenable: page,
                      builder: (_, color, _) => ToneGround(color),
                    ),
                  ),
                  Positioned(
                    left: 21,
                    top: 791,
                    width: 360,
                    height: 62,
                    child: PhoneTabs(
                      chosen: 0,
                      labels: true,
                      search: null,
                      tabs: [
                        for (final (i, title) in ['Home', 'Library'].indexed)
                          (
                            title: title,
                            icon: Icons.home,
                            open: () {},
                            selected: i == 0,
                          ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    double green() => tester.widget<Text>(find.text('Home')).style!.color!.g;
    Future<double> settled() async {
      await tester.pumpAndSettle(const Duration(milliseconds: 8));
      return green();
    }

    final overBlack = await settled();
    page.value = Colors.white;
    final overWhite = await settled();
    expect(overWhite, greaterThan(overBlack + .1));

    page.value = Colors.black;
    await tester.pump(const Duration(milliseconds: 60));
    page.value = Colors.white;
    await tester.pump(const Duration(milliseconds: 8));
    expect(await settled(), closeTo(overWhite, .001));
  });
}
