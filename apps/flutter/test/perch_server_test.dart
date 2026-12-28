import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/reader/account_enrollment.dart';
import 'package:wordperch_playground/reader/perch/server_step.dart';

import 'support/first_start.dart';
import 'support/phone_tour.dart';

const _server = 'https://books.example.com';

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('an address is understood the way people type it', () {
    final installations = Installations(SampleVault());
    for (final (typed, server) in [
      ('books.example.com', _server),
      ('  Books.Example.COM ', _server),
      ('HTTPS://BOOKS.example.com', _server),
      ('books. example .com', _server),
      ('books.example.com/', _server),
      ('books.example.com/reader', _server),
      ('$_server/reader/', _server),
      ('$_server/reader/#/home', _server),
      ('$_server/reader/#/book/12', _server),
      ('$_server/reader/#/setup', _server),
      ('books.example.com:8443', '$_server:8443'),
      ('books.example.com:8443/reader/', '$_server:8443'),
      ('books.example.com/team/reader/', '$_server/team'),
      ('books.example.com/team', '$_server/team'),
    ]) {
      expect(
        enteredDestination(
          typed,
          tv: false,
          installations: installations,
        ).server.toString(),
        server,
        reason: typed,
      );
    }
    for (final typed in [
      '',
      ' ',
      'http://books.example.com',
      'http://books.example.com/reader/#/home',
      'http://192.168.1.4:8080',
      'ftp://books.example.com',
      'me:secret@books.example.com',
      'https://me@books.example.com/reader/#/home',
      'my server',
      '/reader/',
      r'books.example.com\reader',
      r'https://books.example.com\reader/#/home',
    ]) {
      expect(
        () =>
            enteredDestination(typed, tv: false, installations: installations),
        throwsFormatException,
        reason: typed,
      );
    }
  });

  testWidgets('the first start asks for the server, then the account', (
    tester,
  ) async {
    final spoken = <String>[];
    tester.binding.defaultBinaryMessenger.setMockDecodedMessageHandler(
      SystemChannels.accessibility,
      (message) async {
        if (message case {
          'type': 'announce',
          'data': {'message': final String m},
        }) {
          spoken.add(m);
        }
        return null;
      },
    );
    await FirstStart.run(tester, (start) async {
      expect(start.onServerStep, isTrue);
      expect(start.director.opening.id, 'words');
      expect(start.director.finished, isFalse);
      final field = tester.widget<TextField>(find.byType(TextField));
      expect(field.keyboardType, TextInputType.url);
      expect(field.textInputAction, TextInputAction.go);
      expect(field.autocorrect, isFalse);
      expect(field.enableSuggestions, isFalse);

      final director = start.director;
      await start.connect(' Books.Example.com/reader/ ');
      expect(start.onAccountStep, isTrue);
      expect(start.director, same(director));
      expect(start.director.opening.id, 'words');
      expect(start.director.clock, greaterThan(3.4));
      expect(find.text('Rosewood Library'), findsOneWidget);
      expect(find.text('books.example.com'), findsNothing);
      expect(start.remembered, _server);
      expect(start.storage.preferences['serverName'], 'Rosewood Library');
      expect(start.storage.preferences['signIn.openings'], startsWith('words'));
      expect(spoken, contains('Sign in to WordPerch'));

      await tester.tap(find.text('Rosewood Library'));
      await start.frames(12);
      expect(find.text('books.example.com'), findsOneWidget);
      await tester.tap(find.text('Use a different server'));
      await start.frames(30);
      expect(start.onServerStep, isTrue);
      expect(start.director, same(director));
      expect(start.remembered, isEmpty);
      expect(start.storage.preferences, isNot(contains('serverName')));
      expect(
        tester.widget<TextField>(find.byType(TextField)).controller!.text,
        isEmpty,
      );

      await start.connect('books.example.com');
      expect(start.onAccountStep, isTrue);
      expect(start.remembered, _server);
    });
  });

  testWidgets('the bird stays put while the steps change', (tester) async {
    await FirstStart.run(tester, (start) async {
      start.wait = const Duration(milliseconds: 90);
      start.director.finish();
      await start.frames(4);
      Rect bird() => tester.getRect(find.bySemanticsLabel(_picture));
      final before = bird();
      await tester.enterText(find.byType(TextField), 'books.example.com');
      await tester.testTextInput.receiveAction(TextInputAction.go);
      final hint = tester.getTopLeft(find.textContaining('An invitation link'));
      for (var i = 0; i < 60; i++) {
        await start.frames();
        if (find.textContaining('An invitation link').evaluate().isNotEmpty) {
          expect(
            tester.getTopLeft(find.textContaining('An invitation link')).dy,
            closeTo(hint.dy, 1),
          );
        }
        expect(bird(), before, reason: 'frame $i');
        expect(find.byType(CircularProgressIndicator), findsNothing);
      }
      expect(start.onAccountStep, isTrue);
    });
  });

  testWidgets('each problem is named and what was typed stays', (tester) async {
    await FirstStart.run(tester, (start) async {
      for (final (typed, message) in [
        ('nobody.example.com', "Can't reach https://nobody.example.com."),
        ('stranger.example.com', "doesn't trust the certificate of"),
        ('other.example.com', 'but not as a WordPerch server'),
        ('http://books.example.com', "Enter your server's address"),
        ('my server', "Enter your server's address"),
      ]) {
        final handle = tester.ensureSemantics();
        await start.connect(typed);
        expect(start.onServerStep, isTrue, reason: typed);
        final said = find.textContaining(message);
        expect(said, findsOneWidget, reason: typed);
        expect(tester.getSemantics(said).flagsCollection.isLiveRegion, isTrue);
        handle.dispose();
        expect(
          tester.widget<TextField>(find.byType(TextField)).controller!.text,
          typed,
        );
        expect(start.director.wrongAt, greaterThan(0), reason: typed);
        expect(start.remembered, isNull);
      }
      await tester.enterText(find.byType(TextField), 'books.example.com');
      await start.frames(2);
      expect(find.textContaining('An invitation link works too'), findsOne);
    });
  });

  testWidgets('help says where the address is, at every text size', (
    tester,
  ) async {
    for (final scale in [1.0, 2.0]) {
      tester.platformDispatcher.textScaleFactorTestValue = scale;
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
      await FirstStart.run(tester, screen: const Size(375, 667), (start) async {
        await tester.ensureVisible(find.text('Where do I find this?'));
        await tester.tap(find.text('Where do I find this?'));
        await start.frames(20);
        expect(find.byType(PerchAddressHelp), findsOneWidget);
        await tester.ensureVisible(find.textContaining('books.example.com'));
        await tester.tap(find.bySemanticsLabel('Close').last);
        await start.frames(20);
        expect(find.byType(PerchAddressHelp), findsNothing);
        expect(tester.takeException(), isNull);
      });
    }
  });

  testWidgets('locked storage can be tried again', (tester) async {
    await FirstStart.run(tester, locked: true, (start) async {
      expect(find.text('Try again'), findsOneWidget);
      expect(tester.widget<TextField>(find.byType(TextField)).enabled, isFalse);
      expect(find.textContaining('Unlock your device'), findsOneWidget);
      start.vault.locked = false;
      await tester.tap(find.text('Try again'));
      await start.frames(6);
      expect(start.onServerStep, isTrue);
      expect(tester.widget<TextField>(find.byType(TextField)).enabled, isTrue);
    });
  });

  testWidgets('storage that never answers can be tried again', (tester) async {
    await FirstStart.run(tester, silent: true, (start) async {
      expect(find.text('Try again'), findsNothing);
      await tester.pump(Installations.patience);
      await start.frames(6);
      expect(find.text('Try again'), findsOneWidget);
      start.vault.silent = false;
      await tester.tap(find.text('Try again'));
      await start.frames(6);
      expect(start.onServerStep, isTrue);
    });
  });

  testWidgets('connecting ends when nothing answers', (tester) async {
    await FirstStart.run(tester, (start) async {
      start.wait = const Duration(hours: 1);
      await start.connect('books.example.com');
      expect(find.text('Connecting…'), findsOneWidget);
      await tester.pump(const Duration(seconds: 30));
      await start.frames(6);
      expect(find.textContaining("Can't reach"), findsOneWidget);
      expect(start.onServerStep, isTrue);

      start
        ..wait = Duration.zero
        ..vault.silent = true;
      await start.connect('books.example.com');
      expect(find.text('Connecting…'), findsOneWidget);
      await tester.pump(Installations.patience);
      await start.frames(6);
      expect(find.textContaining('local storage'), findsOneWidget);
      expect(start.onServerStep, isTrue);

      start.vault.silent = false;
      await start.connect('books.example.com');
      expect(start.onAccountStep, isTrue);
      await tester.pump(const Duration(hours: 1));
    });
  });

  testWidgets('a remembered server goes straight to the account', (
    tester,
  ) async {
    await FirstStart.run(
      tester,
      remembered: Uri.parse(_server),
      settings: {'signIn.openings': 'words,peek,land'},
      (start) async {
        await start.frames(20);
        expect(start.onServerStep, isFalse);
        expect(start.onAccountStep, isTrue);
        expect(start.director.opening.id, 'peek');
        expect(start.storage.preferences['signIn.openings'], 'peek,land');
      },
    );
  });

  testWidgets('an invitation link opens its own page', (tester) async {
    await FirstStart.run(tester, (start) async {
      final code = 'a' * 43;
      await start.connect('books.example.com/reader/#/join?invite=wp-$code');
      await start.frames(20);
      final page = tester.widget<AccountEnrollment>(
        find.byType(AccountEnrollment),
      );
      expect(page.invitation, code);
      expect(start.remembered, _server);
      expect(start.asked.every((uri) => !'$uri'.contains(code)), isTrue);
    });
  });

  testWidgets('Reduce Motion changes the step without the slide', (
    tester,
  ) async {
    await FirstStart.run(tester, still: true, (start) async {
      expect(start.director.still, isTrue);
      expect(start.director.clock, 3.4);
      await start.connect('books.example.com');
      expect(start.onAccountStep, isTrue);
      expect(start.director.clock, 3.4);
      expect(start.storage.preferences, isNot(contains('signIn.openings')));
    });
  });
}

const _picture = 'A white bird standing on an open golden book';
