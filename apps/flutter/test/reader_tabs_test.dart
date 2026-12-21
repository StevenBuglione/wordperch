import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/personalization.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/chat/pane_motion.dart';
import 'package:wordperch_playground/reader/components.dart'
    show browserDisplay;
import 'package:wordperch_playground/reader/primary_bar.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/reader/search_groups.dart';

import 'library_test.dart' show click;
import 'reader_language_test.dart' show stored;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  test(
    'Narrowing a touch tablet retains portrait tools without changing desktop',
    () {
      for (final width in [600.0, 640.0, 799.0, 800.0]) {
        final size = Size(width, 1280);
        final tablet = browserDisplay(
          size,
          phoneScreen: false,
          tabletScreen: true,
        );
        expect(tablet.portraitTablet, isTrue);
        expect(tablet.mobile, isFalse);
        if (width < 800) {
          expect(browserDisplay(size, phoneScreen: false).tabletTools, isFalse);
        }
      }
    },
  );

  test('A short browser window is not always a rotated phone', () {
    const landscape = Size(874, 402);
    expect(browserDisplay(landscape, phoneScreen: true).short, isTrue);
    expect(browserDisplay(landscape, phoneScreen: false).short, isFalse);
    expect(
      browserDisplay(const Size(1100, 500), phoneScreen: true).mobile,
      isFalse,
    );
    expect(
      browserDisplay(const Size(500, 870), phoneScreen: false).mobile,
      isTrue,
    );
    expect(
      browserDisplay(const Size(599, 350), phoneScreen: false).short,
      isTrue,
    );
    expect(
      browserDisplay(const Size(600, 400), phoneScreen: false).mobile,
      isFalse,
    );
  });
  test(
    'The tablet conversation opens, expands and slides back to either edge',
    () {
      const size = Size(1194, 834);
      final motion = PaneMotion(const TestVSync());
      addTearDown(motion.dispose);
      Rect dock({bool left = false}) => motion.dock(size, 440, fromLeft: left);
      expect(dock().left, 1194);
      expect(dock(left: true).right, 0);
      motion.level.value = .5;
      expect(dock().left, 974);
      motion.level.value = 1;
      expect(dock(), const Rect.fromLTWH(754, 0, 440, 834));
      expect(dock(left: true).left, 0);
      motion.level.value = 2;
      expect(dock(), Offset.zero & size);
      expect(dock(left: true), dock());
    },
  );
  test('The landscape tablet keeps its touch tools at desktop widths', () {
    const size = Size(1194, 834);
    final tablet = browserDisplay(size, phoneScreen: false, tabletScreen: true);
    expect(tablet.landscapeTablet, isTrue);
    expect(tablet.tabletTools, isTrue);
    expect(tablet.touchTools, isTrue);
    expect(tablet.mobile, isFalse);
    expect(tablet.portraitTablet, isFalse);
    expect(browserDisplay(size, phoneScreen: false).touchTools, isFalse);
    expect(
      browserDisplay(
        size.flipped,
        phoneScreen: false,
        tabletScreen: true,
      ).portraitTablet,
      isTrue,
    );
    expect(Display.tv.touchTools, isFalse);
    expect(Display.web.touchTools, isFalse);
    expect(Display.mini.landscapeTablet, isTrue);
    const small = Size(1024, 600);
    expect(browserDisplay(small, phoneScreen: false).touchTools, isFalse);
    expect(
      browserDisplay(
        small,
        phoneScreen: false,
        tabletScreen: true,
      ).landscapeTablet,
      isTrue,
    );
    expect(
      browserDisplay(
        small.flipped,
        phoneScreen: false,
        tabletScreen: true,
      ).portraitTablet,
      isTrue,
    );
    expect(
      browserDisplay(
        const Size(1024, 480),
        phoneScreen: false,
        tabletScreen: true,
      ).tabletTools,
      isFalse,
    );
  });
  test('tab preference keeps hidden tab positions when reordering a phone', () {
    final prefs = Personalization.read(
      '{"order":["library","series","authors","home","notebook"],"start":"unknown","compactNotes":true}',
    );
    expect(prefs.start, 'home');
    expect(prefs.tabs(phone: true, chats: true), [
      'library',
      'home',
      'chats',
      'notebook',
    ]);
    final moved = prefs.move(1, -1, phone: true, chats: false);
    expect(moved.order, [
      'home',
      'series',
      'authors',
      'library',
      'chats',
      'notebook',
    ]);
    expect(moved.enabled('compactNotes'), isTrue);
    expect(
      Personalization.read('malformed').order,
      Personalization.destinations,
    );
    expect(
      Personalization.read('{"order":["home","home","unknown",null]}').order,
      Personalization.destinations,
    );
  });
  testWidgets(
    'saved start and device-only changes survive launch, rotation and hiding the selected series tab',
    (t) async {
      t.view.physicalSize = const Size(1194, 834);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final storage = {
        'welcomed': '1',
        Personalization.key:
            '{"start":"library","libraryTabs":true,"compactNotes":true,"playerProgress":true}',
      };
      final style = await stored(storage);
      await t.pumpWidget(ReaderApplication(fixture(), style: style));
      await t.pumpAndSettle();
      final nav = find.byType(PrimaryBar);
      Finder tab(String name) =>
          find.descendant(of: nav, matching: button(name));
      expect(tab('Series'), findsOneWidget);
      expect(tab('Authors'), findsOneWidget);
      expect(button('The Lantern'), findsOneWidget);
      await t.tap(tab('Series'));
      await t.pumpAndSettle();
      expect(find.byType(GroupIndex), findsOneWidget);
      await t.enterText(find.byType(TextField), 'Cycle');
      t.view.physicalSize = const Size(402, 874);
      await t.pumpAndSettle();
      expect(tab('Series'), findsNothing);
      expect(find.text('Cycle'), findsOneWidget);
      t.view.physicalSize = const Size(1194, 834);
      await t.pumpAndSettle();
      expect(find.text('Cycle'), findsOneWidget);
      await click(t, 'Home');
      await click(t, 'Account');
      await t.tap(find.text('Settings').first);
      await t.pumpAndSettle();
      await t.tap(find.text('Personalize'));
      await t.pumpAndSettle();
      await t.tap(find.text('Show labels'));
      await t.pumpAndSettle();
      await t.tap(find.text('Arrange tabs'));
      await t.pumpAndSettle();
      await t.tap(find.byTooltip('Move Library left'));
      await t.pumpAndSettle();
      final prefs = jsonDecode(storage[Personalization.key]!) as Map;
      expect(prefs['labels'], false);
      expect(prefs['compactNotes'], true);
      expect(prefs['playerProgress'], true);
      expect(prefs['order'], [
        'library',
        'home',
        'series',
        'authors',
        'chats',
        'notebook',
      ]);
      await t.pumpWidget(const SizedBox.shrink());
      await t.pump();
    },
  );
  for (final d in Display.values) {
    testWidgets(
      '${d.name} hides both intelligence entry points for a restricted reader',
      (t) async {
        t.view.physicalSize = Size(d.w, d.h);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        await t.pumpWidget(
          ReaderApplication(
            fixture(ask: false, tv: d.couch),
            style: await stored({
              'welcomed': '1',
              Personalization.key: '{"resume":true}',
            }),
          ),
        );
        await t.pumpAndSettle();
        expect(button('Chats'), findsNothing);
        expect(button('Ask'), findsNothing);
        expect(button('Account').hitTestable(), findsOneWidget);
        expect(button('Library').hitTestable(), findsOneWidget);
        await click(t, 'Library');
        if (d.mobile && !d.short) {
          expect(find.byType(ResumeStrip), findsOneWidget);
          await t.fling(find.byType(ResumeStrip), const Offset(0, 90), 700);
          await t.pumpAndSettle();
          expect(find.byType(ResumeStrip), findsNothing);
        }
        await t.pumpWidget(const SizedBox.shrink());
        await t.pump();
      },
    );
  }
}
