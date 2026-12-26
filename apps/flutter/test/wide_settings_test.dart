import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/inbox.dart';
import 'package:wordperch_playground/reader/navigation.dart';
import 'package:wordperch_playground/reader/owner_page.dart';
import 'package:wordperch_playground/reader/settings/phone_account_page.dart';
import 'package:wordperch_playground/reader/settings/phone_notifications.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/reader/settings/phone_theme.dart';
import 'package:wordperch_playground/reader/shelf_player.dart';
import 'package:wordperch_playground/reader/typefaces.dart';
import 'package:wordperch_playground/reader/wide/settings.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _side = Size(1194, 834), _up = Size(834, 1194), _web = Size(1440, 900);

Future<void> _in(
  WidgetTester tester,
  Size window,
  Future<void> Function(PhoneTour tour) body, {
  List<String> path = const ['settings'],
  double scale = 1,
}) => PhoneTour.run(tester, screen: window, textScale: scale, (tour) async {
  await tour.visit(path);
  await tour.settle(20);
  await body(tour);
});

Finder _row(String name) =>
    find.descendant(of: find.byType(SettingsIndex), matching: find.text(name));

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in [_side, _web]) {
    testWidgets('the list stays while its pages change at $window', (
      tester,
    ) async {
      await _in(tester, window, (tour) async {
        expect(find.byType(PhoneAccountPage), findsOneWidget);
        final list = tester.getRect(find.byType(SettingsIndex));
        await tester.tap(_row('Theme & text'));
        await tour.settle(20);
        expect(find.byType(PhoneThemePage), findsOneWidget);
        expect(tester.getRect(find.byType(SettingsIndex)), list);
        final page = tester.getRect(find.byType(PhoneThemePage));
        expect(page.left, greaterThanOrEqualTo(list.right));
        expect(find.bySemanticsLabel('Back'), findsNothing);
        await tester.tap(_row('Notifications'));
        await tour.settle(20);
        expect(find.byType(PhoneNotificationsPage), findsOneWidget);
        expect(find.byType(PhoneThemePage), findsNothing);
      });
    });
  }

  for (final (window, own, other) in const [
    (_side, 'This device’s own settings', 'phone'),
    (_web, 'This device’s own settings', 'phone'),
    (_phone, 'Your phone’s own settings', 'This device’s'),
  ]) {
    testWidgets('notifications name the right device at $window', (
      tester,
    ) async {
      await _in(tester, window, path: ['settings', 'notifications'], (
        tour,
      ) async {
        final page = find.byType(PhoneNotificationsPage);
        Finder says(String words) =>
            find.descendant(of: page, matching: find.textContaining(words));
        expect(says(own), findsOneWidget);
        expect(
          says('New books, guides and replies count for all your devices.'),
          findsOneWidget,
        );
        expect(says(other), findsNothing);
      });
    });
  }

  for (final window in const [_up, _side, _web, _phone]) {
    testWidgets('turning on a kind of news alerts this device at $window', (
      tester,
    ) async {
      await _in(tester, window, path: ['settings', 'notifications'], (
        tour,
      ) async {
        final page = find.byType(PhoneNotificationsPage);
        final account = tester
            .widget<PhoneNotificationsPage>(page)
            .session
            .account;
        Future<String?> kept() async =>
            (await account.preferences())['notify.newBooks'];
        final row = find.descendant(
          of: page,
          matching: find.byWidgetPredicate(
            (w) => w is PhoneToggle && w.title == 'New books',
          ),
        );
        bool on() => tester.widget<PhoneToggle>(row).value;
        if (on()) {
          await tester.tap(row);
          await tour.settle(20);
        }
        expect(on(), isFalse);
        await tester.tap(row);
        await tour.settle(20);
        expect(on(), isTrue);
        expect(await kept(), 'every');
        await tester.tap(row);
        await tour.settle(20);
        expect(on(), isFalse);
        expect(await kept(), 'inbox');
      });
    });
  }

  testWidgets('news kept for phones stays on there when an iPad turns it on', (
    tester,
  ) async {
    var kept = 'phone';
    final row = find.descendant(
      of: find.byType(PhoneNotificationsPage),
      matching: find.byWidgetPredicate(
        (w) => w is PhoneToggle && w.title == 'New books',
      ),
    );
    bool on() => tester.widget<PhoneToggle>(row).value;
    Future<void> openOn(Size window, Future<void> Function() body) =>
        PhoneTour.run(
          tester,
          screen: window,
          replies: {
            'me/preferences': (http.BaseRequest request) {
              if (request is http.Request && request.method == 'PUT') {
                final sent = jsonDecode(request.body) as Map<String, dynamic>;
                final values = sent['values'] as Map<String, dynamic>;
                kept = values['notify.newBooks'] as String;
              }
              return http.Response(
                jsonEncode({
                  'values': {'notify.newBooks': kept},
                }),
                200,
              );
            },
          },
          (tour) async {
            await tour.visit(['settings', 'notifications']);
            await tour.settle(20);
            await body();
          },
        );
    await openOn(_phone, () async => expect(on(), isTrue));
    await openOn(_side, () async {
      expect(on(), isFalse);
      await tester.tap(row);
      for (var i = 0; i < 20; i++) {
        await tester.pump(const Duration(milliseconds: 120));
      }
      expect(on(), isTrue);
      expect(kept, 'every');
    });
    await openOn(_phone, () async => expect(on(), isTrue));
  });

  for (final (window, scale) in const [
    (Size(1000, 800), 1.0),
    (_side, 1.0),
    (_side, 1.9),
    (_web, 1.0),
    (Size(1920, 1080), 1.0),
  ]) {
    testWidgets('the book bar keeps to the page at $window, $scale', (
      tester,
    ) async {
      await _in(tester, window, scale: scale, (tour) async {
        final bar = tester.getRect(
          find.byWidgetPredicate((part) => part is ShelfPlayer).hitTestable(),
        );
        final list = tester.getRect(find.byType(SettingsIndex));
        final page = tester.getRect(find.byType(PhoneAccountPage));
        expect(bar.left, greaterThan(list.right));
        expect(bar.right, lessThanOrEqualTo(page.right));
        expect(bar.center.dx, moreOrLessEquals(page.center.dx, epsilon: 1));
        await tester.scrollUntilVisible(
          _row('Help'),
          120,
          scrollable: find
              .descendant(
                of: find.byType(SettingsIndex),
                matching: find.byType(Scrollable),
              )
              .first,
        );
        await tour.settle(10);
        expect(_row('Help').hitTestable(), findsOneWidget);
      });
    });
  }

  testWidgets('an upright iPad has one column and a way back', (tester) async {
    await _in(tester, _up, (tour) async {
      expect(find.byType(PhoneAccountPage), findsNothing);
      await tester.tap(_row('Theme & text'));
      await tour.settle(20);
      expect(find.byType(PhoneThemePage), findsOneWidget);
      expect(_row('Devices').hitTestable(), findsNothing);
      await tester.tap(find.bySemanticsLabel('Back').hitTestable());
      await tour.settle(20);
      expect(_row('Devices').hitTestable(), findsOneWidget);
    });
  });

  testWidgets('a link opens its page with the list beside it', (tester) async {
    await _in(tester, _side, path: const ['inbox'], (tour) async {
      expect(find.byType(Inbox), findsOneWidget);
      expect(find.byType(SettingsIndex), findsOneWidget);
    });
  });

  testWidgets('Escape goes back one page, then leaves', (tester) async {
    await _in(tester, _side, path: const ['settings', 'fonts'], (tour) async {
      expect(find.byType(Typefaces), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tour.settle(20);
      expect(find.byType(Typefaces), findsNothing);
      expect(find.byType(PhoneThemePage), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tour.settle(20);
      expect(find.byType(WideSettings), findsNothing);
    });
  });

  testWidgets('the page stays when the window is turned', (tester) async {
    await _in(tester, _side, (tour) async {
      await tester.ensureVisible(_row('Your server'));
      await tour.settle();
      await tester.tap(_row('Your server'));
      await tour.settle(20);
      expect(find.byType(OwnerPage), findsOneWidget);
      tester.view.physicalSize = _up;
      await tour.settle(20);
      expect(find.byType(OwnerPage), findsOneWidget);
      expect(_row('Devices').hitTestable(), findsNothing);
      tester.view.physicalSize = _side;
      await tour.settle(20);
      expect(find.byType(OwnerPage), findsOneWidget);
      expect(_row('Devices').hitTestable(), findsOneWidget);
    });
  });

  testWidgets('the address follows the page that is open', (tester) async {
    String address() => ReaderNavigation.of(
      tester.element(find.byType(WideSettings)),
    )!.address.hash;
    await _in(tester, _side, path: const ['admin', 'plugins'], (tour) async {
      expect(address(), '#/admin/plugins');
      tester.view.physicalSize = _up;
      await tour.settle(20);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tour.settle(20);
      expect(address(), '#/admin');
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tour.settle(20);
      expect(address(), '#/settings');
      await tester.tap(_row('Theme & text'));
      await tour.settle(20);
      expect(address(), '#/settings/theme');
    });
  });

  for (final window in [_side, _up]) {
    testWidgets('large letters fit at $window', (tester) async {
      await _in(tester, window, scale: 1.9, (tour) async {
        expect(tester.takeException(), isNull);
        await tester.tap(_row('Account'));
        await tour.settle(20);
        expect(tester.takeException(), isNull);
      });
    });
  }
}
