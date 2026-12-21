import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/studio/fixture.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'review_test.dart' show button;

void main() {
  Future<StudioLibrary> start(
    WidgetTester t,
    String state, {
    bool large = false,
  }) async {
    const d = Display.phone;
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = Size(d.w, d.h);
    t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
    addTearDown(t.view.reset);
    if (large) {
      t.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    }
    final library = StudioLibrary(state);
    final api = fixture(
      strict: false,
      ask: state != 'restricted',
      intercept: (request) async {
        if (request.url.path.endsWith('/cover')) return http.Response('', 404);
        return library.handle(request);
      },
    );
    addTearDown(api.close);
    await t.pumpWidget(ReaderApplication(api));
    await t.pumpAndSettle();
    return library;
  }

  for (final d in [Display.pad, Display.tablet, Display.web, Display.tv]) {
    testWidgets('Missing access keeps recovery in view on ${d.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final api = StudioLibrary('unshared').open(tv: d.couch);
      addTearDown(api.close);
      await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
      await t.pumpAndSettle();
      expect(find.text('No library access'), findsOneWidget);
      final retry = button('Check again').hitTestable();
      expect(retry, findsOneWidget);
      if (d.couch) expect(t.getSize(retry).height, greaterThan(60));
      await click(t, 'Check again');
      expect(find.text('No library access'), findsOneWidget);
    });
  }
  for (final state in ['empty', 'unshared']) {
    testWidgets(
      'Phone distinguishes $state from failure and recovers in place',
      (t) async {
        final library = await start(t, state, large: state == 'unshared');
        final title = state == 'empty' ? 'No books yet' : 'No library access';
        expect(find.text(title), findsOneWidget);
        expect(button('Try again'), findsNothing);
        await click(t, 'Library');
        expect(find.text(title), findsOneWidget);
        expect(find.text('Authors'), findsNothing);
        await click(t, 'Notebook');
        expect(find.text(title), findsOneWidget);
        expect(button('Choose a book'), findsNothing);
        await click(t, 'Ask');
        expect(find.textContaining('Pick a book, or ask'), findsNothing);
        await click(t, 'Home');
        await click(t, 'Check again');
        expect(find.text(title), findsOneWidget);
        if (state == 'empty') {
          library.books.addAll(StudioLibrary('standard').books);
          await click(t, 'Check again');
          expect(button('Continue reading'), findsOneWidget);
        }
        expect(t.takeException(), isNull);
      },
    );
  }

  testWidgets('A failed request can be retried without another sign-in', (
    t,
  ) async {
    await start(t, 'error');
    expect(find.text("Can't reach your server"), findsOneWidget);
    await click(t, 'Try again');
    expect(button('Continue reading'), findsOneWidget);
    expect(button('Try again'), findsNothing);
  });

  testWidgets('Restricted account has neither Ask nor owner controls', (
    t,
  ) async {
    await start(t, 'restricted');
    expect(button('Ask'), findsNothing);
    await click(t, 'Account');
    expect(button('Settings'), findsOneWidget);
    expect(button('Administration'), findsNothing);
    expect(button('Sign out'), findsOneWidget);
  });
  testWidgets(
    'Sign-in keeps the server and credentials still during recovery',
    (t) async {
      const d = Display.phone;
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
      addTearDown(t.view.reset);
      final library = StudioLibrary('standard', signedOut: true);
      final reply = Completer<http.Response>();
      var calls = 0;
      final api = fixture(
        strict: false,
        intercept: (request) async {
          if (request.url.path.endsWith('/auth/kavita')) {
            calls++;
            return reply.future;
          }
          return library.handle(request);
        },
      );
      addTearDown(api.close);
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      final fields = find.byType(TextField);
      final alternate = find.widgetWithText(TextButton, 'More sign-in options');
      final host = find.text('example.test');
      await t.enterText(fields.first, 'Sample');
      await t.enterText(fields.last, 'invalid');
      await t.pumpAndSettle();
      final server = t.getTopLeft(host);
      final password = t.getTopLeft(fields.last);
      final method = t.getTopLeft(alternate);
      await t.tap(button('Sign in'));
      await t.pump();
      await t.pump(const Duration(milliseconds: 300));
      expect(calls, 1);
      expect(t.getTopLeft(host), server);
      expect(t.getTopLeft(fields.last), password);
      expect(t.getTopLeft(alternate), method);
      expect(t.widget<TextButton>(alternate).onPressed, isNull);
      expect(button('Sign in'), findsNothing);
      reply.complete(http.Response('{}', 401));
      await t.pumpAndSettle();
      expect(find.text('Check your details and try again.'), findsOneWidget);
      expect(t.getTopLeft(host), server);
      expect(t.getTopLeft(fields.last), password);
      expect(t.widget<TextField>(fields.first).controller!.text, 'Sample');
      expect(button('Sign in'), findsOneWidget);
      await t.tap(alternate);
      await t.pumpAndSettle();
      await t.tap(find.text('Use a Kavita API key'));
      await t.pumpAndSettle();
      expect(t.getTopLeft(host), server);
      expect(fields, findsOneWidget);
      expect(t.widget<TextField>(fields).controller!.text, isEmpty);
      expect(find.text('Check your details and try again.'), findsNothing);
      expect(calls, 1);
    },
  );

  testWidgets('Returning from owner sign-in never submits a code', (t) async {
    const d = Display.phone;
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = Size(d.w, d.h);
    t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
    addTearDown(t.view.reset);
    t.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    final library = StudioLibrary('standard', signedOut: true);
    final writes = <String>[];
    final api = fixture(
      strict: false,
      intercept: (request) async {
        if (request.method != 'GET') writes.add(request.url.path);
        return library.handle(request);
      },
    );
    addTearDown(api.close);
    await t.pumpWidget(ReaderApplication(api, browser: true));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField).last, 'discard password');
    final original = t.element(find.text('example.test'));
    await t.ensureVisible(find.text('More sign-in options'));
    await t.pumpAndSettle();
    await t.tap(find.text('More sign-in options'));
    await t.pumpAndSettle();
    final owner = find.widgetWithText(TextButton, 'Owner sign-in');
    await t.ensureVisible(owner);
    await t.pumpAndSettle();
    await t.tap(owner);
    await t.pumpAndSettle();
    expect(find.text('Sign in as owner'), findsOneWidget);
    expect(t.getSize(button('Back')).shortestSide, greaterThanOrEqualTo(44));
    final code = find.byType(TextField).last;
    expect(t.widget<TextField>(code).obscureText, isTrue);
    await t.ensureVisible(code);
    await t.enterText(code, 'discard');
    await t.pumpAndSettle();
    await t.tap(button('Back'));
    await t.pumpAndSettle();
    expect(owner, findsOneWidget);
    expect(t.element(find.text('example.test')), same(original));
    for (final field in t.widgetList<TextField>(find.byType(TextField))) {
      expect(field.controller!.text, isEmpty);
    }
    expect(writes, isEmpty);
    expect(t.takeException(), isNull);
  });

  testWidgets(
    'Invitation is optional and removable without losing the sign-in method',
    (t) async {
      const d = Display.phone;
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
      addTearDown(t.view.reset);
      final api = StudioLibrary('standard', signedOut: true).open(tv: false);
      addTearDown(api.close);
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      Future<void> tap(String label) async {
        final item = find.widgetWithText(TextButton, label);
        await t.ensureVisible(item);
        await t.pumpAndSettle();
        expect(t.getSize(item).height, greaterThanOrEqualTo(44));
        await t.tap(item);
        await t.pumpAndSettle();
      }

      await tap('More sign-in options');
      await tap('Use a Kavita API key');
      final fields = find.byType(TextField);
      await t.enterText(fields.first, 'sample');
      await tap('I have an invitation');
      expect(fields, findsNWidgets(2));
      await t.enterText(fields.last, 'temporary code');
      t.view.viewInsets = const FakeViewPadding(bottom: 318);
      await t.pumpAndSettle();
      await tap('Remove invitation');
      expect(fields, findsOneWidget);
      expect(t.widget<TextField>(fields).controller!.text, 'sample');
      await tap('I have an invitation');
      expect(t.widget<TextField>(fields.last).controller!.text, isEmpty);
      await tap('Remove invitation');
      await tap('Use a password');
      expect(fields, findsNWidgets(2));
      expect(t.widget<TextField>(fields.last).controller!.text, isEmpty);
      expect(t.takeException(), isNull);
    },
  );
}
