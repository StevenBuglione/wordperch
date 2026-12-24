import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/setup.dart';
import 'package:wordperch_playground/reader/account_enrollment.dart';
import 'package:wordperch_playground/reader/perch/look.dart';
import 'package:wordperch_playground/reader/settings/choose_password.dart';
import 'package:wordperch_playground/reader/setup/account_step.dart';

import 'support/first_start.dart';
import 'support/phone_tour.dart';

const _password = 'six blue lanterns by the sea';

List<bool> _saves(WidgetTester tester) => [
  for (final call in tester.testTextInput.log)
    if (call.method == 'TextInput.finishAutofillContext')
      call.arguments as bool,
];

Map<String, String> _offered(WidgetTester tester) {
  final set = tester.testTextInput.log.lastWhere(
    (call) => call.method == 'TextInput.setClient',
  );
  final fields = ((set.arguments as List).last as Map)['fields'] as List;
  return {
    for (final field in fields.cast<Map<Object?, Object?>>())
      if (field['autofill'] case {
        'hints': [final String hint, ...],
        'editingValue': {'text': final String text},
      })
        hint: text,
  };
}

Future<void> _signIn(WidgetTester tester) async {
  await tester.enterText(find.byType(TextField).first, 'avery');
  await tester.enterText(find.byType(TextField).last, _password);
  tester.testTextInput.log.clear();
  await tester.tap(find.text('Sign in'));
}

void main() {
  final address = Uri.https('books.example.com');

  testWidgets('signing in offers to save once the server accepts it', (
    tester,
  ) async {
    await FirstStart.run(tester, remembered: address, (start) async {
      await start.frames(30);
      await _signIn(tester);
      await start.frames(30);
      expect(_saves(tester), [true]);
    });
  });

  testWidgets('a refused password is never offered for saving', (tester) async {
    await FirstStart.run(tester, remembered: address, (start) async {
      start.refuse['auth/wordperch'] = 401;
      await start.frames(30);
      await _signIn(tester);
      await start.frames(10);
      expect(find.textContaining('Check your username'), findsOne);
      expect(_saves(tester), isEmpty);
      await tester.tap(find.text('Rosewood Library'));
      await start.frames(20);
      expect(
        tester.widgetList<ModalBarrier>(find.byType(ModalBarrier)).last.color,
        isNull,
        reason: 'the menu leaves the page as bright as it was',
      );
      await tester.tap(find.text('Use a different server'));
      await start.frames(40);
      expect(_saves(tester), isNot(contains(true)));
    });
  });

  Future<void> tour(
    WidgetTester tester,
    Widget Function(PhoneTour tour) page,
    Future<void> Function(PhoneTour tour) body,
  ) => PhoneTour.run(tester, screen: const Size(393, 852), (tour) async {
    await tour.show(page(tour));
    await body(tour);
  });

  testWidgets('the first account is saved with its username', (tester) async {
    await tour(
      tester,
      (tour) => PerchLook(
        child: AccountStep(
          SetupSession(tour.session.access, reading: false),
          done: () {},
          later: () {},
        ),
      ),
      (tour) async {
        await tester.enterText(find.byType(TextField).first, 'avery');
        await tester.enterText(find.byType(TextField).last, _password);
        await tour.settle();
        expect(_offered(tester).keys, [
          AutofillHints.username,
          AutofillHints.newPassword,
        ]);
        tester.testTextInput.log.clear();
        await tester.tap(find.text('Continue'));
        await tour.settle();
        expect(find.text('Save your password and code'), findsOne);
        expect(_saves(tester), [true]);
      },
    );
  });

  const platforms = TargetPlatformVariant({
    TargetPlatform.iOS,
    TargetPlatform.android,
  });
  testWidgets('a new password is saved for the right username', (tester) async {
    final iPhone = defaultTargetPlatform == TargetPlatform.iOS;
    await tour(
      tester,
      (tour) => ChoosePasswordPage(tour.session.access, 'avery'),
      (tour) async {
        await tester.enterText(find.byType(TextField).at(1), 'the old one');
        await tester.enterText(find.byType(TextField).last, _password);
        await tour.settle();
        final offered = _offered(tester);
        expect(offered[AutofillHints.username], 'avery');
        expect(offered.keys, [
          AutofillHints.username,
          if (!iPhone) AutofillHints.password,
          AutofillHints.newPassword,
        ], reason: 'iOS saves nothing when it is given two passwords');
        tester.testTextInput.log.clear();
        await tester.testTextInput.receiveAction(TextInputAction.go);
        await tour.settle();
        expect(find.text('Save your password and code'), findsOne);
        expect(_saves(tester), [true]);
      },
    );
  }, variant: platforms);

  testWidgets('an invitation code never reaches the password manager', (
    tester,
  ) async {
    await tour(
      tester,
      (tour) => AccountEnrollment(
        tour.session.access,
        EnrollmentKind.invitation,
        invitation: 'k' * 43,
      ),
      (tour) async {
        await tester.enterText(find.byType(TextField).at(1), 'avery');
        await tester.enterText(find.byType(TextField).last, _password);
        await tour.settle();
        expect(_offered(tester).keys, [
          AutofillHints.username,
          AutofillHints.newPassword,
        ]);
        expect(_offered(tester).values, isNot(contains('k' * 43)));
      },
    );
  });
}
