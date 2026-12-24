import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/native/code_scanner.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/reader/account_enrollment.dart';
import 'package:wordperch_playground/reader/perch/scan_page.dart';
import 'package:wordperch_playground/reader/setup/owner_step.dart';

import 'support/first_start.dart';
import 'support/phone_tour.dart';

const _server = 'https://books.example.com';
const _reader = '$_server/reader/';
final _code = 'Ab3_-${'k' * 38}';
final _setup = '$_reader#/setup?code=$_code';
final _invitation = '$_reader#/join?invite=wp-$_code';
const _aim = 'Point your camera at the code your WordPerch server shows.';
const _wrong =
    'This code can’t add a server. Look for the one WordPerch shows.';

void main() {
  setUpAll(PhoneTour.loadFonts);
  final installations = Installations(SampleVault());

  test('WordPerch’s own links are read from a code', () {
    for (final (text, server, setup, invitation) in [
      (_reader, _server, null, null),
      ('$_server/reader', _server, null, null),
      ('$_reader#/', _server, null, null),
      ('$_reader#/setup', _server, null, null),
      ('$_reader#/home', _server, null, null),
      ('https://books.example.com:8443/reader/', '$_server:8443', null, null),
      ('$_server/team/reader/', '$_server/team', null, null),
      ('\n$_reader ', _server, null, null),
      (_setup, _server, _code, null),
      (_invitation, _server, null, 'wp-$_code'),
    ]) {
      final found = scannedCode(text, installations: installations);
      expect(found.insecure, isFalse, reason: text);
      expect('${found.destination?.server}', server, reason: text);
      expect(found.destination?.setupCode, setup, reason: text);
      expect(found.destination?.invitation, invitation, reason: text);
    }
  });

  test('the links a server prints are read the same way', () {
    final links = jsonDecode(
      File('../../tests/fixtures/server-links.json').readAsStringSync(),
    );
    for (final link in (links as List).cast<Map<String, Object?>>()) {
      final text = link['link']! as String;
      final scanned = scannedCode(text, installations: installations);
      final typed = enteredDestination(
        text,
        tv: false,
        installations: installations,
      );
      expect(scanned.destination, typed, reason: text);
      expect('${typed.server}', link['server'], reason: text);
      expect(typed.setupCode, link['setupCode'], reason: text);
      expect(typed.invitation, link['invitation'], reason: text);
    }
  });

  test('any other code is refused', () {
    for (final text in [
      '',
      'hello',
      'books.example.com',
      'books.example.com/reader/',
      _server,
      '$_server/',
      '$_server/menu',
      '$_server/readers/',
      '$_server/reader/extra',
      '$_server/reader//evil.example',
      '$_server/reader/?pair=ABCD-1234',
      '$_server/reader/?next=https://evil.example/reader/',
      'https://me@books.example.com/reader/',
      'https://books.example.com:secret@evil.example/reader/',
      r'https://books.example.com\@evil.example/reader/',
      'https://books.example.com%2f@evil.example/reader/',
      'https://b\u043eoks.example.com/reader/',
      'https://books.example.com\u200b/reader/',
      'https:///reader/',
      'https://books.example.com/a b/reader/',
      'javascript:alert(1)//reader/',
      'file:///reader/',
      'wordperch://books.example.com/reader/',
      'ftp://books.example.com/reader/',
      'WIFI:S:home;T:WPA;P:secret;;',
      '$_setup&next=evil',
      '$_setup&code=$_code',
      '${_setup}x',
      '$_reader#/setup?invite=wp-$_code',
      '$_reader#/setup?code=short',
      '$_reader#/join?code=$_code',
      '$_reader#/join?invite=$_code',
      '$_invitation&admin=1',
      '$_invitation#more',
      '$_reader#//evil.example/setup?code=$_code',
      '$_reader#https://evil.example/setup?code=$_code',
      '$_reader#/admin?code=$_code',
      '$_reader#${'/a' * 2000}',
    ]) {
      final found = scannedCode(text, installations: installations);
      expect(found.destination, isNull, reason: text);
      expect(found.insecure, isFalse, reason: text);
    }
    for (final text in [
      'http://books.example.com/reader/',
      'http://192.168.1.4:8080/reader/#/setup?code=$_code',
    ]) {
      final found = scannedCode(text, installations: installations);
      expect(found.destination, isNull, reason: text);
      expect(found.insecure, isTrue, reason: text);
    }
  });

  Future<void> aim(FirstStart start) async {
    await start.tester.tap(find.text('Scan QR code'));
    await start.frames(20);
    expect(find.byType(PerchScanPage), findsOneWidget);
  }

  Future<void> show(FirstStart start, String text) async {
    start.scanner.show(text);
    await start.frames(60);
  }

  testWidgets('nothing asks for the camera before the button is tapped', (
    tester,
  ) async {
    await FirstStart.run(tester, (start) async {
      await start.frames(50);
      expect(start.scanner.started, 0);
      await aim(start);
      expect(start.scanner.started, 1);
      expect(find.text(_aim), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('Close'));
      await start.frames(20);
      expect(start.scanner.running, isFalse);
      expect(start.onServerStep, isTrue);
      expect(start.asked, isEmpty);
    });
  });

  testWidgets('a device without a camera has no scan button', (tester) async {
    await FirstStart.run(tester, scanner: SampleScanner()..present = false, (
      start,
    ) async {
      await start.frames(20);
      expect(start.onServerStep, isTrue);
      expect(find.text('Scan QR code'), findsNothing);
    });
  });

  testWidgets('a new server goes to its set-up with the code filled in', (
    tester,
  ) async {
    await FirstStart.run(tester, (start) async {
      start.replies['setup/status'] = {'state': 'claim_required'};
      await aim(start);
      start.scanner.show(_setup);
      await start.frames(3);
      expect(start.scanner.running, isFalse);
      expect(find.text('Found a new server'), findsOneWidget);
      await start.frames(60);

      expect(find.byType(PerchScanPage), findsNothing);
      for (final words in [
        'This server is new. Let’s set it up.',
        'Create your account',
        'Add your books',
        'Connect an AI',
        'Invite people',
        'books.example.com',
      ]) {
        expect(find.text(words), findsOneWidget, reason: words);
      }
      expect(find.text('Can wait'), findsNWidgets(2));
      expect(start.remembered, isNull);

      await tester.tap(find.text('Set up this server'));
      await start.frames(30);
      expect(start.remembered, _server);
      expect(tester.widget<OwnerStep>(find.byType(OwnerStep)).code, _code);
      expect(start.asked.map((uri) => uri.host).toSet(), {'books.example.com'});
      expect(start.asked.where((uri) => '$uri'.contains(_code)), isEmpty);
    });
  });

  testWidgets('a typed address can be a new server too', (tester) async {
    await FirstStart.run(tester, (start) async {
      start.replies['setup/status'] = {'state': 'claim_required'};
      await start.connect('books.example.com');
      expect(find.text('Set up this server'), findsOneWidget);
      await tester.tap(find.text('Use a different server'));
      await start.frames(30);
      expect(start.onServerStep, isTrue);
      expect(start.remembered, isNull);
      await start.connect('books.example.com');
      await tester.tap(find.text('Set up this server'));
      await start.frames(30);
      expect(tester.widget<OwnerStep>(find.byType(OwnerStep)).code, isNull);
    });
  });

  testWidgets('a half set up server asks for the account first', (
    tester,
  ) async {
    await FirstStart.run(tester, (start) async {
      start.replies['capabilities'] = {
        'apiMajor': 2,
        'displayMajor': 2,
        'libraryConfigured': false,
      };
      await aim(start);
      await show(start, _reader);
      expect(start.onAccountStep, isTrue);
      expect(find.text('Set up this server'), findsNothing);
      expect(start.remembered, _server);
    });
  });

  testWidgets('a ready server goes to the account', (tester) async {
    await FirstStart.run(tester, (start) async {
      await aim(start);
      start.scanner.show(_reader);
      await start.frames(4);
      expect(find.text('Found Rosewood Library'), findsOneWidget);
      await start.frames(60);
      expect(start.onAccountStep, isTrue);
      expect(find.text('Rosewood Library'), findsOneWidget);
      expect(start.remembered, _server);
    });
  });

  testWidgets('a set-up code for a finished server goes to the account', (
    tester,
  ) async {
    await FirstStart.run(tester, (start) async {
      await start.frames(50);
      await aim(start);
      await show(start, _setup);
      expect(find.byType(PerchScanPage), findsNothing);
      expect(start.onAccountStep, isTrue);
      expect(find.byType(OwnerStep), findsNothing);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('an invitation shows which server it is for', (tester) async {
    await FirstStart.run(tester, (start) async {
      await aim(start);
      start.scanner.show(_invitation);
      await start.frames(4);
      expect(find.text('Found your invitation'), findsOneWidget);
      await start.frames(60);
      final page = tester.widget<AccountEnrollment>(
        find.byType(AccountEnrollment),
      );
      expect(page.invitation, _code);
      expect(find.text('books.example.com'), findsOneWidget);
    });
  });

  testWidgets('a wrong code is named and scanning goes on', (tester) async {
    final semantics = tester.ensureSemantics();
    await FirstStart.run(tester, (start) async {
      await aim(start);
      await show(start, 'https://evil.example/menu');
      expect(find.text(_wrong), findsOneWidget);
      expect(
        tester.getSemantics(find.text(_wrong)).flagsCollection.isLiveRegion,
        isTrue,
      );
      expect(start.scanner.running, isTrue);
      expect(start.asked, isEmpty);
      await show(start, 'http://books.example.com/reader/');
      expect(find.textContaining('isn’t secure'), findsOneWidget);
      expect(start.asked, isEmpty);
      await show(start, _reader);
      expect(start.onAccountStep, isTrue);
    });
    semantics.dispose();
  });

  testWidgets('no answer closes the camera and keeps the address', (
    tester,
  ) async {
    await FirstStart.run(tester, (start) async {
      await aim(start);
      await show(start, 'https://nobody.example.com/reader/');
      expect(find.byType(PerchScanPage), findsNothing);
      expect(start.onServerStep, isTrue);
      expect(find.textContaining("Can't reach https://nobody"), findsOneWidget);
      expect(
        tester.widget<TextField>(find.byType(TextField)).controller!.text,
        'https://nobody.example.com',
      );
      expect(start.remembered, isNull);
    });
  });

  testWidgets('a refused camera leaves the address and Settings', (
    tester,
  ) async {
    await FirstStart.run(
      tester,
      scanner: SampleScanner()..access = CameraAccess.refused,
      (start) async {
        await aim(start);
        expect(find.textContaining('can’t use the camera'), findsOneWidget);
        await tester.tap(find.text('Open Settings'));
        expect(start.scanner.settings, 1);
        start.scanner.access = CameraAccess.ready;
        _hide(tester);
        await start.frames(2);
        _return(tester);
        await start.frames(4);
        expect(find.text(_aim), findsOneWidget);
        await tester.tap(find.text('Enter the address instead'));
        await start.frames(20);
        expect(start.onServerStep, isTrue);
        expect(
          tester.widget<TextField>(find.byType(TextField)).focusNode!.hasFocus,
          isTrue,
        );
      },
    );
  });

  testWidgets('the camera stops in the background and starts again', (
    tester,
  ) async {
    await FirstStart.run(tester, (start) async {
      await aim(start);
      _hide(tester);
      await start.frames(2);
      expect(start.scanner.running, isFalse);
      _return(tester);
      await start.frames(4);
      expect(start.scanner.running, isTrue);
      expect(start.scanner.started, 2);
    });
  });

  testWidgets('scanning fits large text and landscape', (tester) async {
    tester.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    for (final screen in const [Size(375, 667), Size(852, 393)]) {
      await FirstStart.run(tester, screen: screen, (start) async {
        start.replies['setup/status'] = {'state': 'claim_required'};
        await tester.ensureVisible(find.text('Scan QR code'));
        await aim(start);
        expect(
          find.text('Enter the address instead').hitTestable(),
          findsOneWidget,
        );
        await show(start, _setup);
        expect(find.text('Create your account'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }
  });
}

void _hide(WidgetTester tester) => tester.binding
  ..handleAppLifecycleStateChanged(AppLifecycleState.inactive)
  ..handleAppLifecycleStateChanged(AppLifecycleState.hidden);

void _return(WidgetTester tester) => tester.binding
  ..handleAppLifecycleStateChanged(AppLifecycleState.inactive)
  ..handleAppLifecycleStateChanged(AppLifecycleState.resumed);
