import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/admin/server_home.dart';
import 'package:wordperch_playground/reader/front/cover_faces.dart';
import 'package:wordperch_playground/reader/front/group_light.dart';
import 'package:wordperch_playground/reader/helpers/list_page.dart';
import 'package:wordperch_playground/reader/inbox.dart';
import 'package:wordperch_playground/reader/navigation.dart';
import 'package:wordperch_playground/reader/owner_page.dart';
import 'package:wordperch_playground/reader/settings/pane.dart';
import 'package:wordperch_playground/reader/settings/phone_account_page.dart';
import 'package:wordperch_playground/reader/settings/phone_notifications.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/reader/settings/phone_theme.dart';
import 'package:wordperch_playground/reader/shelf_player.dart';
import 'package:wordperch_playground/reader/typefaces.dart';
import 'package:wordperch_playground/reader/wide/settings.dart';
import 'package:wordperch_playground/reader/wide/settings_index.dart';

import 'support/helpers.dart';
import 'support/phone_tour.dart';
import 'support/sample_browser.dart';

const _phone = Size(402, 874);
const _narrow = Size(680, 900);
const _side = Size(1194, 834), _up = Size(834, 1194), _web = Size(1440, 900);

Future<void> _in(
  WidgetTester tester,
  Size window,
  Future<void> Function(PhoneTour tour) body, {
  List<String> path = const ['settings'],
  double scale = 1,
  String state = 'owner',
}) => PhoneTour.run(tester, screen: window, textScale: scale, state: state, (
  tour,
) async {
  await tour.visit(path);
  await tour.settle(20);
  await body(tour);
});

Finder _row(String name) =>
    find.descendant(of: find.byType(SettingsIndex), matching: find.text(name));

final _search = find.descendant(
  of: find.byType(SettingsIndex),
  matching: find.byType(TextField),
);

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

  for (final window in const [_up, _side, _web, _phone]) {
    testWidgets('helpers open from the list at $window', (tester) async {
      await _in(tester, window, state: 'helped', (tour) async {
        await tester.tap(find.text('Helpers').first);
        await tour.settle(20);
        expect(find.byType(HelpersPage), findsOneWidget);
      });
    });
  }

  for (final window in const [_up, _side, _web]) {
    testWidgets('a helper lights the page to its edges at $window', (
      tester,
    ) async {
      deviceIn(tester, 'America/New_York');
      await _in(tester, window, state: 'helped', (tour) async {
        await tester.tap(find.text('Helpers').first);
        await tour.settle(20);
        await tour.tapStarting('Sunday pick');
        await tour.settle(20);
        final light = tester.getRect(
          find.descendant(
            of: find.byType(GroupLight),
            matching: find.byType(CoverTinted),
          ),
        );
        final settings = tester.getRect(find.byType(SettingsPane));
        expect(light.top, 0);
        expect(light.bottom, window.height);
        expect(light.left, moreOrLessEquals(settings.left, epsilon: .5));
        expect(light.right, moreOrLessEquals(window.width, epsilon: .5));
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

  for (final window in const [Size(1000, 800), _up, _side, _web]) {
    testWidgets('no book bar and no tabs lie over settings at $window', (
      tester,
    ) async {
      await _in(tester, window, (tour) async {
        expect(find.byType(SettingsIndex), findsOneWidget);
        expect(
          find.byWidgetPredicate((part) => part is ShelfPlayer).hitTestable(),
          findsNothing,
        );
      });
    });
  }

  testWidgets('a narrow window has one column and a way back', (tester) async {
    await _in(tester, _narrow, (tour) async {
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

  Future<void> look(WidgetTester tester, PhoneTour tour, String words) async {
    await tester.enterText(_search, words);
    await tour.settle(6);
  }

  testWidgets('the search finds pages by the words people use', (tester) async {
    await _in(tester, _web, (tour) async {
      for (final (words, page) in const [
        ('dark', 'Theme & text'),
        ('PASSWORD', 'Account'),
        ('offline', 'Library & downloads'),
        ('restore', 'Backups'),
      ]) {
        await look(tester, tour, words);
        expect(_row(page), findsOneWidget, reason: words);
        expect(_row('Help'), findsNothing, reason: words);
      }
      await look(tester, tour, 'zebra');
      expect(_row('No setting is called “zebra”.'), findsOneWidget);
    });
  });

  testWidgets('Enter opens the first setting found and Escape clears', (
    tester,
  ) async {
    await _in(tester, _web, (tour) async {
      await tester.tap(_search);
      await look(tester, tour, 'text size');
      await tester.testTextInput.receiveAction(TextInputAction.search);
      await tour.settle(40);
      expect(find.byType(PhoneThemePage), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tour.settle(6);
      expect(tester.widget<TextField>(_search).controller!.text, isEmpty);
      expect(find.byType(WideSettings), findsOneWidget);
      expect(_row('Help'), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tour.settle(20);
      expect(find.byType(WideSettings), findsNothing);
    });
  });

  testWidgets('a found server page opens under Your server', (tester) async {
    await _in(tester, _web, (tour) async {
      await look(tester, tour, 'backups');
      await tester.tap(_row('Backups'));
      await tour.settle(40);
      final address = ReaderNavigation.of(
        tester.element(find.byType(WideSettings)),
      )!.address.hash;
      expect(address, '#/admin/backups');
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
      tester.view.physicalSize = _narrow;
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
      tester.view.physicalSize = _narrow;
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

  testWidgets('a server address opened again keeps the list and its history', (
    tester,
  ) async {
    final browser = SampleBrowser();
    await PhoneTour.run(
      tester,
      screen: _web,
      path: const ['admin', 'readers'],
      history: browser,
      browser: true,
      (tour) async {
        await tour.settle(40);
        expect(find.byType(SettingsIndex), findsOneWidget);
        expect(browser.place.hash, '#/admin/readers');
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tour.settle(40);
        expect(browser.place.hash, '#/admin');
        await tester.tap(
          find.descendant(
            of: find.byType(ServerHome),
            matching: find.text('Libraries'),
          ),
        );
        await tour.settle(40);
        expect(browser.place.hash, '#/admin/libraries');
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tour.settle(40);
        expect(browser.place.hash, '#/admin');
        await tester.tap(
          find.descendant(
            of: find.byType(ServerHome),
            matching: find.text('Backups'),
          ),
        );
        await tour.settle(40);
        expect(browser.place.hash, '#/admin/backups');
      },
    );
  });

  for (final window in [_side, _up, _narrow]) {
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
