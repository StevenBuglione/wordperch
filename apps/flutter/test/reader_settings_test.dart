import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/primary_bar.dart';
import 'package:wordperch_playground/reader/settings/frame.dart';
import 'package:wordperch_playground/reader/settings/menu.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';
import 'package:wordperch_playground/reader/settings/reading.dart';
import 'package:wordperch_playground/studio/owner.dart';

import 'library_test.dart' show click;
import 'reader_language_test.dart' show stored;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

Future<Map<String, String>> settings(
  WidgetTester t,
  Display d, {
  bool owner = false,
  bool? browser,
}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  addTearDown(t.view.reset);
  final entries = {
    'welcomed': '1',
    'appearance.v1': '{"labels":true,"unknown":123}',
  };
  final style = await stored(entries);
  await t.pumpWidget(
    ReaderApplication(
      fixture(
        tv: d.couch,
        intercept: (request) async {
          if (owner) {
            final path = request.url.path.split('/api/v2/').last;
            if (path.startsWith('admin/')) {
              expect(request.method, 'GET');
              return http.Response(jsonEncode(ownerData(path)), 200);
            }
          }
          if (request.url.path.endsWith('/admin/overview')) {
            return http.Response('{"code":"owner_required"}', 403);
          }
          if (request.url.path.endsWith('/me/credentials')) {
            expect(request.method, 'GET');
            return http.Response('{"slots":[],"credentials":[]}', 200);
          }
          if (request.url.path.endsWith('/fonts')) {
            return http.Response('{}', 503);
          }
          if (request.url.path.endsWith('/showcase')) {
            return http.Response('{"name":"Study library"}', 200);
          }
          return null;
        },
      ),
      browser: browser ?? owner,
      style: style,
    ),
  );
  await t.pumpAndSettle();
  await click(t, 'Account');
  await tap(t, 'Settings');
  return entries;
}

Future<void> tap(WidgetTester t, String label) async {
  final item = find.text(label).first;
  await t.ensureVisible(item);
  await t.pumpAndSettle();
  await t.tap(item);
  await t.pumpAndSettle();
}

Future<void> back(WidgetTester t) async {
  await t.binding.handlePopRoute();
  await t.pumpAndSettle();
}

void main() {
  testWidgets('The account button is its own control on a phone Home', (
    t,
  ) async {
    final semantics = t.ensureSemantics();
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
    await t.pumpWidget(
      ReaderApplication(fixture(), style: await stored({'welcomed': '1'})),
    );
    await t.pumpAndSettle();
    final account = find.semantics.byLabel('Account');
    expect(account, findsOne);
    expect(account.evaluate().single.rect.size, const Size(44, 44));
    semantics.dispose();
  });
  for (final d in Display.values) {
    testWidgets(
      'Account shortcuts respect dismissal and open Reading on ${d.name}',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final style = await stored({'welcomed': '1'});
        await t.pumpWidget(
          ReaderApplication(fixture(tv: d.couch), style: style),
        );
        await t.pumpAndSettle();
        await click(t, 'Account');
        await click(t, 'Quick settings');
        expect(find.text('Reading'), findsOneWidget);
        await back(t);
        expect(button('Inbox').hitTestable(), findsOneWidget);
        await click(t, 'Quick settings');
        await click(t, 'Reading');
        expect(find.byType(ReadingSettingsPage), findsOneWidget);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );

    testWidgets(
      'Settings layout, reading pace and listening rate on ${d.name}',
      (t) async {
        final entries = await settings(t, d);
        final both = !d.mobile;
        expect(
          find.descendant(
            of: find.byType(SettingsFrame),
            matching: find.byType(PrimaryBar),
          ),
          both && !d.couch ? findsOneWidget : findsNothing,
        );
        expect(
          find.byType(DetailHeading),
          both ? findsOneWidget : findsNothing,
        );
        expect(entries['serverName'], 'Study library');
        if (d.mobile) {
          expect(find.text('250 words a minute'), findsOneWidget);
          expect(find.text('5-day streak'), findsOneWidget);
          expect(find.text('5'), findsOneWidget);
          expect(find.text('Study library'), findsOneWidget);
          await tap(t, 'Reading');
          expect(find.byType(SettingsMenu), findsNothing);
        }
        expect(find.byType(ReadingSettingsPage), findsOneWidget);
        final progress = find.byType(d.mobile ? PhoneSwitch : Switch).first;
        expect(
          d.mobile
              ? t.widget<PhoneSwitch>(progress).value
              : t.widget<Switch>(progress).value,
          isFalse,
        );
        await tap(t, 'Reading speed');
        await tap(t, '300 words a minute');
        expect(entries['reader.wpm'], '300');
        expect(entries['reader.focusWpm'], isNull);
        expect(entries['listen.rate'], isNull);
        await t.ensureVisible(progress);
        await t.pumpAndSettle();
        await t.tap(progress);
        await t.pumpAndSettle();
        final prefs = jsonDecode(entries['appearance.v1']!) as Map;
        expect(prefs['playerProgress'], true);
        if (d.mobile) {
          final clock = find.byType(PhoneSwitch).at(1);
          expect(t.widget<PhoneSwitch>(clock).value, isTrue);
          await t.ensureVisible(clock);
          await t.pumpAndSettle();
          await t.tap(clock);
          await t.pumpAndSettle();
          final after = jsonDecode(entries['appearance.v1']!) as Map;
          expect(after['focusProgress'], false);
          expect(after['playerProgress'], true);
        }
        expect(prefs['unknown'], 123);
        if (d.mobile) {
          await back(t);
          expect(find.text('300 words a minute'), findsOneWidget);
        }
        await tap(t, 'Voice and Ask');
        await tap(t, 'Speed');
        await tap(t, '1.2×');
        expect(entries['listen.rate'], '1.2');
        expect(entries['reader.wpm'], '300');
        expect(entries['reader.focusWpm'], isNull);
        if (d.mobile) await back(t);
        await tap(t, 'Notes and export');
        if (d.couch) expect(find.text('Export your data'), findsNothing);
        await tap(t, 'Open your Notebook');
        expect(find.byType(SettingsMenu), findsNothing);
        expect(t.takeException(), isNull);
        await t.pumpWidget(const SizedBox.shrink());
        await t.pumpAndSettle();
      },
    );
  }
  testWidgets(
    'TV moves between categories and options without activating a setting',
    (t) async {
      final entries = await settings(t, Display.tv);
      Future<void> key(LogicalKeyboardKey key) async {
        await t.sendKeyEvent(key);
        await t.pumpAndSettle();
      }

      bool focused(String label) =>
          Focus.of(t.element(find.text(label).first)).hasFocus;
      expect(focused('Reading'), isTrue);
      await key(LogicalKeyboardKey.arrowDown);
      expect(focused('Personalize'), isTrue);
      expect(find.text('Show labels'), findsOneWidget);
      await key(LogicalKeyboardKey.arrowUp);
      expect(focused('Reading'), isTrue);
      await key(LogicalKeyboardKey.arrowRight);
      expect(focused('Dark'), isTrue);
      await key(LogicalKeyboardKey.arrowLeft);
      expect(focused('Reading'), isTrue);
      expect(entries['mode'], isNull);
    },
  );
}
