import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/helpers/parts.dart';
import 'package:wordperch_playground/reader/music/cover.dart';
import 'package:wordperch_playground/reader/phone_sign_in.dart';
import 'package:wordperch_playground/ui/button_width.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

const _tablets = [Size(834, 1194), Size(1194, 834)];
const _phone = Size(402, 874);

void _on(
  String name,
  Size screen,
  void Function(WidgetTester tester) check, {
  double scale = 1,
}) {
  final page = phonePages.singleWhere((page) => page.name == name);
  testWidgets('$name at $screen with text at $scale', (tester) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        await page.open(tour);
        await tour.settle();
        check(tester);
      },
      screen: screen,
      textScale: scale,
      state: page.state,
      replies: page.replies,
      music: page.sampleMusic,
    );
  });
}

double _widest(WidgetTester tester) => [
  for (final cover in find.byType(MusicCover).evaluate()) cover.size!.width,
].reduce((a, b) => a > b ? a : b);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in _tablets) {
    for (final scale in [1.0, 1.9]) {
      _on('Music for a book', scale: scale, screen, (tester) {
        expect(_widest(tester), lessThan(290));
      });
    }
    _on('Is it you at the TV', screen, (tester) {
      final button = tester.getRect(find.byType(PhoneSignInButton));
      expect(button.width, ButtonWidth.most);
      expect(button.center.dx, screen.width / 2);
    });
    _on('A helper to keep', screen, (tester) {
      final button = tester.getRect(find.byType(HelperButton));
      expect(button.width, ButtonWidth.most);
      expect(button.center.dx, screen.width / 2);
    });
  }

  _on('Music for a book', _phone, (tester) {
    expect(_widest(tester), (_phone.width - 40 - 16) / 2);
  });
  _on('Is it you at the TV', _phone, (tester) {
    expect(
      tester.getSize(find.byType(PhoneSignInButton)).width,
      _phone.width - 40,
    );
  });
}
