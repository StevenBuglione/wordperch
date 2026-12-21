import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reader_account.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/account_controls.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/inbox.dart';
import 'package:wordperch_playground/reader/settings/heading.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';
import 'package:wordperch_playground/studio/fixture.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

import 'library_test.dart' show click;
import 'reader_settings_test.dart' show back, tap;
import 'review_test.dart' show button;

Future<ReaderAccount> openSettings(
  WidgetTester t,
  Display d, {
  String state = 'missing',
}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(
    top: d.top,
    bottom: d.bottom,
    left: d.side,
    right: d.side,
  );
  addTearDown(t.view.reset);
  final api = StudioLibrary(state).open(tv: false);
  addTearDown(api.close);
  await t.pumpWidget(ReaderApplication(api));
  await t.pumpAndSettle();
  await click(t, 'Account');
  await tap(t, 'Settings');
  return ReaderAccount(api);
}

void main() {
  testWidgets(
    'Landscape lists scroll beneath the pinned title and keep their offset',
    (t) async {
      await openSettings(t, Display.landscape);
      await tap(t, 'Notifications');
      final header = find.descendant(
        of: find.byType(SettingsHeading),
        matching: find.text('Notifications'),
      );
      final title = t.getCenter(header);
      final blur = find.descendant(
        of: find.byType(AccountList),
        matching: find.byType(BackdropFilter),
      );
      expect(t.widget<BackdropFilter>(blur.first).enabled, isFalse);
      await t.drag(find.byType(AccountList), const Offset(0, -224));
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Inbox'));
      await t.pumpAndSettle();
      expect(t.widget<BackdropFilter>(blur.first).enabled, isTrue);
      expect(t.getCenter(header), title);
      final inbox = t.getCenter(find.text('Inbox').hitTestable());
      await t.tapAt(inbox);
      await t.pumpAndSettle();
      expect(find.text('Your reply'), findsOneWidget);
      await back(t);
      expect(t.getCenter(header), title);
      expect(t.getCenter(find.text('Inbox').hitTestable()), inbox);
    },
  );

  testWidgets('The outgoing title clears the back button on a nested push', (
    t,
  ) async {
    await openSettings(t, Display.phone);
    await tap(t, 'Notifications');
    await t.ensureVisible(find.text('Inbox'));
    await t.pumpAndSettle();
    await t.tap(find.text('Inbox'));
    await t.pump();
    await t.pump(const Duration(milliseconds: 128));
    final label = find.descendant(
      of: find.byType(SettingsHeading),
      matching: find.text('Notifications'),
    );
    final opacity = find.ancestor(
      of: label,
      matching: find.byType(FadeTransition),
    );
    expect(t.widget<FadeTransition>(opacity.first).opacity.value, 0);
    await t.pumpAndSettle();
    await back(t);
    expect(t.widget<FadeTransition>(opacity.first).opacity.value, 1);
  });

  testWidgets(
    'Pulling a short list reloads delivery without leaving the sheet',
    (t) async {
      final account = await openSettings(t, Display.phone);
      await tap(t, 'Notifications');
      expect(button('Refresh'), findsNothing);
      await account.change('notify.newBooks', 'phone');
      expect(find.text('Phones only'), findsNothing);
      await t.drag(find.text('New books'), const Offset(0, 360));
      await t.pumpAndSettle();
      expect(find.text('Phones only'), findsOneWidget);
      expect(find.text('Inbox only'), findsNWidgets(2));
      await back(t);
      expect(find.text('Notifications'), findsOneWidget);
    },
  );

  testWidgets('Accessible navigation keeps a visible refresh button', (
    t,
  ) async {
    t.binding.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(accessibleNavigation: true);
    addTearDown(
      t.binding.platformDispatcher.clearAccessibilityFeaturesTestValue,
    );
    final account = await openSettings(t, Display.phone);
    await tap(t, 'Notifications');
    await account.change('notify.newBooks', 'phone');
    await click(t, 'Refresh');
    expect(find.text('Phones only'), findsOneWidget);
  });

  testWidgets(
    'Delivery choices, quiet hours and reading silence are independent',
    (t) async {
      final account = await openSettings(t, Display.phone);
      await tap(t, 'Notifications');
      expect(find.text('Default'), findsNothing);
      expect(find.text('Inbox only'), findsNWidgets(3));
      expect(find.text('Hide missing volumes'), findsNothing);
      await tap(t, 'New books');
      final choices = t.widget<GlassMenuChoices<String>>(
        find.byType(GlassMenuChoices<String>),
      );
      expect(choices.items, hasLength(4));
      expect(
        choices.items.where((i) => i?.checked == true).single!.label,
        'Inbox only',
      );
      expect(find.byType(GlassMenuReveal), findsOneWidget);
      await tap(t, 'Phones only');
      expect(find.text('Phones only'), findsOneWidget);
      await tap(t, 'Silence while reading');
      expect(
        t.widget<PhoneSwitch>(find.byType(PhoneSwitch).first).value,
        isFalse,
      );
      await tap(t, 'Reading reminder');
      await tap(t, '8 PM');
      final prefs = await account.preferences();
      expect(prefs['notify.newBooks'], 'phone');
      expect(prefs['notify.admin'], 'inbox');
      expect(prefs['notify.xray'], 'inbox');
      expect(prefs['notify.quiet'], '22-7');
      expect(prefs['notify.whileReading'], 'alert');
      expect(prefs['notify.reminder'], '20:00');
      await back(t);
      await tap(t, 'Library and server');
      await tap(t, 'Hide missing volumes');
      expect((await account.preferences())['library.missingVolumes'], 'hide');
      await back(t);
      await tap(t, 'Library and server');
      expect(
        t.widget<PhoneSwitch>(find.byType(PhoneSwitch).first).value,
        isTrue,
      );
    },
  );
  testWidgets(
    'Inbox returns to Notifications without revealing spoilers after marking read',
    (t) async {
      final account = await openSettings(t, Display.phone);
      await tap(t, 'Notifications');
      await tap(t, 'Inbox');
      expect(find.text('2 new'), findsOneWidget);
      expect(find.textContaining('future spoiler'), findsNothing);
      expect(find.text('Available after chapter 3'), findsOneWidget);
      final y = t.getTopLeft(find.text('Your reply')).dy;
      await click(t, 'Mark all as read');
      expect((await account.inbox()).any((row) => row.unread), isFalse);
      expect(t.getTopLeft(find.text('Your reply')).dy, closeTo(y, 1));
      expect(find.text('You’re caught up.'), findsOneWidget);
      expect(find.textContaining('future spoiler'), findsNothing);
      expect(find.text('Available after chapter 3'), findsOneWidget);
      await tap(t, 'X-Ray is ready');
      expect(find.text('Chapters'), findsOneWidget);
      await back(t);
      expect(find.text('Your reply'), findsOneWidget);
      await back(t);
      expect(find.text('Inbox').hitTestable(), findsOneWidget);
      await back(t);
      expect(find.text('Notifications').hitTestable(), findsOneWidget);
    },
  );
  testWidgets('An empty inbox explains where updates appear', (t) async {
    await openSettings(t, Display.phone, state: 'empty');
    await tap(t, 'Notifications');
    await tap(t, 'Inbox');
    expect(find.text('Nothing new'), findsOneWidget);
    expect(button('Mark all as read'), findsNothing);
  });
  for (final display in [Display.phone, Display.small, Display.landscape]) {
    testWidgets(
      'Feedback can be edited or discarded with the keyboard on ${display.name}',
      (t) async {
        await openSettings(t, display);
        await tap(t, 'About');
        await tap(t, 'Contact administrator');
        expect(button('Send'), findsNothing);
        await click(t, 'Problem');
        expect(find.text('What happened?'), findsOneWidget);
        final field = find.byType(TextField);
        await t.ensureVisible(field);
        await t.enterText(field, 'Sample with a missing page');
        final inset = display.short ? 175.0 : 310.0;
        t.view.viewInsets = FakeViewPadding(bottom: inset);
        await t.pumpAndSettle();
        expect(
          t.getBottomRight(button('Send')).dy,
          lessThan(display.h - inset),
        );
        await click(t, 'Back');
        expect(find.text('Discard your message?'), findsOneWidget);
        await tap(t, 'Cancel');
        expect(find.text('Sample with a missing page'), findsOneWidget);
        await click(t, 'Back');
        await tap(t, 'Discard');
        t.view.resetViewInsets();
        await t.pumpAndSettle();
        expect(find.text('Contact administrator'), findsOneWidget);
        await tap(t, 'Contact administrator');
        expect(find.text('Sample with a missing page'), findsNothing);
        expect(button('Send'), findsNothing);
        expect(t.takeException(), isNull);
      },
    );
  }
  testWidgets('A book report keeps the book id and prevents duplicate sends', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
    final request = Completer<http.Response>();
    final sent = <Object?>[];
    final api = fixture(
      intercept: (r) async {
        if (!r.url.path.endsWith('/me/feedback')) return null;
        sent.add(jsonDecode(r.body));
        return request.future;
      },
    );
    addTearDown(api.close);
    await t.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (c) => TextButton(
            onPressed: () => Navigator.push<void>(
              c,
              MaterialPageRoute<void>(
                builder: (_) => FeedbackPage(ReaderAccount(api), book: 'test'),
              ),
            ),
            child: const Text('Open'),
          ),
        ),
      ),
    );
    await tap(t, 'Open');
    expect(find.text('Idea'), findsNothing);
    await t.enterText(find.byType(TextField), '  Missing page  ');
    await t.pumpAndSettle();
    await t.tap(button('Send'));
    await t.pump();
    expect(button('Send'), findsNothing);
    await t.binding.handlePopRoute();
    await t.pump();
    expect(find.byType(FeedbackPage), findsOneWidget);
    expect(sent, [
      {'bookId': 'test', 'body': 'Missing page', 'kind': 'book'},
    ]);
    request.complete(
      jsonReply({
        'id': 'z',
        'reader': 'Reader',
        'kind': 'book',
        'body': 'Missing page',
        'bookId': 'test',
        'state': 'new',
        'createdAt': 3,
      }),
    );
    await t.pumpAndSettle();
    expect(find.byType(FeedbackPage), findsNothing);
    expect(find.text('Discard your message?'), findsNothing);
  });
}
