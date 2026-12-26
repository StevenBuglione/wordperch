import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/setup.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/reader/account_enrollment.dart';
import 'package:wordperch_playground/reader/perch/look.dart';
import 'package:wordperch_playground/reader/perch/pieces.dart';
import 'package:wordperch_playground/reader/perch/still.dart';
import 'package:wordperch_playground/reader/settings/choose_password.dart';
import 'package:wordperch_playground/reader/setup/owner_step.dart';
import 'package:wordperch_playground/reader/setup/step_page.dart';
import 'package:wordperch_playground/ui/scan_code.dart';
import 'package:wordperch_playground/ui/tokens.dart';

import 'support/first_start.dart';
import 'support/page_look.dart';
import 'support/phone_tour.dart';

const _phone = Size(393, 852);
final _code = 'wp-${'kQ7' * 14}k';

Color? _ground(WidgetTester tester) => tester
    .widget<Scaffold>(
      find.descendant(
        of: find.byType(SetupStepPage),
        matching: find.byType(Scaffold),
      ),
    )
    .backgroundColor;

void _sharedSizes(WidgetTester tester, String step) {
  final sizes = {for (final size in PhoneText.values) size.size};
  final strays = [
    for (final look in PageLook(tester).found)
      if (look.kind == 'words' &&
          !look.owner.startsWith('lib/reader/perch/entrance.dart') &&
          !sizes.contains(double.parse(look.value.split(' ').first)))
        '${look.value} at ${look.owner} “${look.what}”',
  ];
  expect(strays, isEmpty, reason: step);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('connecting and scanning use the phone’s sizes', (tester) async {
    await FirstStart.run(tester, (start) async {
      start.director.finish();
      await start.frames(4);
      _sharedSizes(tester, 'the server step');
      await tester.tap(find.text('Where do I find this?'));
      await start.frames(20);
      _sharedSizes(tester, 'where the address is');
      Navigator.of(tester.element(find.text('You run the server'))).pop();
      await start.frames(20);
      await tester.tap(find.text('Scan QR code'));
      await start.frames(20);
      _sharedSizes(tester, 'the scanner');
      await tester.tap(find.text('Enter the address instead'));
      await start.frames(20);
      await start.connect('books.example.com');
      _sharedSizes(tester, 'the account step');
      await tester.tap(find.text('Rosewood Library'));
      await start.frames(20);
      _sharedSizes(tester, 'the library menu');
    });
    await FirstStart.run(tester, (start) async {
      start.replies['setup/status'] = {'state': 'claim_required'};
      start.director.finish();
      await start.frames(4);
      await start.connect('books.example.com');
      expect(find.text('Set up this server'), findsOne);
      _sharedSizes(tester, 'a new server');
    });
  });

  Widget invitation(PhoneTour tour) => AccountEnrollment(
    tour.session.access,
    EnrollmentKind.invitation,
    invitation: _code,
  );
  Widget owner(PhoneTour tour) => PerchLook(
    child: OwnerStep(
      SetupSession(tour.session.access, reading: false),
      code: _code,
      entered: () {},
      back: () {},
    ),
  );

  for (final (name, page) in [('owner', owner), ('invitation', invitation)]) {
    for (final (mode, ground) in const [
      ('DARK', Color(0xff05060a)),
      ('PAPER', Color(0xffffffff)),
    ]) {
      testWidgets('$name looks like the sign-in page in $mode', (tester) async {
        await PhoneTour.run(tester, screen: _phone, appearance: mode, (
          tour,
        ) async {
          await tour.show(page(tour));
          expect(_ground(tester), ground);
          expect(find.byType(PerchStill), findsOne);
          expect(find.widgetWithText(PerchButton, 'Continue'), findsOne);
          expect(
            tester.binding.transientCallbackCount,
            0,
            reason: 'nothing on the page moves by itself',
          );
        });
      });
    }

    for (final scale in [1.0, 2.0]) {
      testWidgets('$name shows the whole code at $scale', (tester) async {
        await PhoneTour.run(tester, screen: _phone, textScale: scale, (
          tour,
        ) async {
          await tour.show(page(tour));
          final field = find.widgetWithText(TextField, _code);
          final code = tester.renderObject<RenderEditable>(
            find.descendant(
              of: field,
              matching: find.byWidgetPredicate(
                (w) => w.runtimeType.toString() == '_Editable',
              ),
            ),
          );
          expect(code.maxScrollExtent, 0);
          expect(code.size.height, greaterThan(code.preferredLineHeight * 1.5));
        });
      });
    }
  }

  testWidgets('the bird makes room for the keyboard', (tester) async {
    await PhoneTour.run(tester, screen: _phone, (tour) async {
      await tour.show(invitation(tour));
      tester.view.viewInsets = const FakeViewPadding(bottom: 336);
      await tester.tap(find.byType(TextField).last);
      await tour.settle();
      expect(find.byType(PerchStill), findsNothing);
      expect(tester.getRect(find.byType(PerchButton)).bottom, lessThan(516));
    });
  });

  testWidgets('a tablet has the bird too and Settings keeps its own look', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(1024, 1366), (tour) async {
      await tour.show(invitation(tour));
      expect(find.byType(PerchStill), findsOneWidget);
      expect(find.byType(PerchButton), findsWidgets);
    });
    await PhoneTour.run(tester, screen: _phone, (tour) async {
      await tour.show(ChoosePasswordPage(tour.session.access, 'avery'));
      expect(find.byType(PerchStill), findsNothing);
      expect(find.byType(PerchButton), findsNothing);
    });
  });

  testWidgets('Connect a phone shows a code the app can scan', (tester) async {
    await PhoneTour.run(tester, screen: _phone, (tour) async {
      await tour.visit(['settings', 'devices']);
      await tour.tap('Connect a phone');
      await tour.settle();
      final shown = tester.widget<ScanCode>(find.byType(ScanCode)).url;
      final read = scannedCode(
        shown,
        installations: Installations(SampleVault()),
      );
      expect(read.destination?.server, tour.api.server);
      expect(read.destination?.invitation, isNull);
      expect(read.destination?.setupCode, isNull);
    });
  });
}
