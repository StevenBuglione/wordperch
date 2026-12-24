import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/perch/art.dart';
import 'package:wordperch_playground/reader/perch/farewell.dart';
import 'package:wordperch_playground/reader/perch/openings.dart';
import 'package:wordperch_playground/reader/perch/palette.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/ui/ground_sheet.dart';

import 'support/first_start.dart';
import 'support/phone_tour.dart';

const _picture = 'A white bird standing on an open golden book';
final _server = Uri.parse('https://books.example.com');

void main() {
  setUpAll(PhoneTour.loadFonts);

  Finder field(String label) => find.descendant(
    of: find.bySemanticsLabel(label),
    matching: find.byType(TextField),
  );

  Future<void> signIn(
    WidgetTester tester,
    Future<void> Function(FirstStart start) body, {
    bool still = false,
    String opening = 'words',
    Size screen = const Size(393, 852),
  }) => FirstStart.run(
    tester,
    remembered: _server,
    still: still,
    screen: screen,
    settings: {if (opening != 'words') 'signIn.openings': 'words,$opening'},
    (start) async {
      while (find.byType(PerchArt).evaluate().isEmpty) {
        await start.frames(1, 10);
      }
      await body(start);
    },
  );

  testWidgets('the page tells the edges of the screen its own colour', (
    tester,
  ) async {
    await signIn(tester, (start) async {
      final art = tester.element(find.byType(PerchArt));
      final ground = PerchPalette.of(
        dark: tester.widget<PerchArt>(find.byType(PerchArt)).dark,
      ).ground;
      final view = GroundSheet.of(art)!;
      expect(view.colorAt(const Offset(196, 1)), ground);
      expect(view.colorAt(const Offset(196, 851)), ground);
    });
  });

  for (final opening in openings) {
    testWidgets('${opening.id}: the fields work from the first moment', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      await signIn(tester, opening: opening.id, (start) async {
        expect(start.director.opening.id, opening.id);
        expect(start.director.clock, lessThan(.3));
        expect(field('Username'), findsOneWidget);
        await tester.tap(field('Username'));
        await start.frames();
        expect(start.director.finished, isTrue);
        await tester.enterText(field('Username'), 'ada');
        await start.frames(20);
        expect(start.director.lean, 1);
        expect(start.director.sparks, isNotEmpty);
        await tester.tap(field('Password'));
        await start.frames(30);
        expect(start.director.turn, 1);
        expect(start.director.lean, 0);
        tester.binding.focusManager.primaryFocus!.unfocus();
        await start.frames(40);
        expect(start.director.turn, 0);
        expect(start.director.sparks, isEmpty);
      });
      semantics.dispose();
    });
  }

  testWidgets('the bird stays in sight above the keyboard', (tester) async {
    await signIn(tester, (start) async {
      addTearDown(tester.view.resetViewInsets);
      for (final (name, keyboard) in [
        ('Username', 333.0),
        ('Password', 333.0),
      ]) {
        await tester.tap(field(name));
        tester.view.viewInsets = FakeViewPadding(
          bottom: keyboard * tester.view.devicePixelRatio,
        );
        await start.frames(40);
        final page = tester.state<ScrollableState>(
          find
              .ancestor(
                of: field('Password'),
                matching: find.byType(Scrollable),
              )
              .first,
        );
        expect(page.position.pixels, 0, reason: name);
        expect(
          tester.getBottomLeft(find.text('Sign in')).dy,
          lessThan(852 - keyboard),
        );
      }
    });
  });

  testWidgets('the password never appears in the letters', (tester) async {
    await signIn(tester, (start) async {
      await tester.tap(field('Password'));
      final letters = <String>{};
      for (var i = 1; i < 40; i++) {
        await tester.enterText(field('Password'), 'z' * i);
        letters.addAll(start.director.sparks.map((spark) => spark.letter));
        await start.frames();
      }
      expect(letters.length, greaterThan(6));
    });
  });

  testWidgets('Reduce Motion shows the finished page and keeps it still', (
    tester,
  ) async {
    await signIn(tester, still: true, (start) async {
      expect(start.director.finished, isTrue);
      await tester.tap(field('Password'));
      await start.frames(10);
      expect(start.director.clock, 3.4);
      expect(start.director.turn, 0);
      expect(tester.binding.transientCallbackCount, lessThan(2));
    });
  });

  testWidgets('a wrong password shakes the bird and plays nothing again', (
    tester,
  ) async {
    await signIn(tester, (start) async {
      start.refuse = {'auth/wordperch': 401};
      await tester.enterText(field('Username'), 'ada');
      await tester.enterText(field('Password'), 'not this one');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await start.frames(3);
      final director = start.director, clock = director.clock;
      expect(director.shaking, isTrue);
      expect(find.textContaining('Check your username'), findsOneWidget);
      TextField password() => tester.widget(field('Password'));
      expect(password().controller!.text, 'not this one');
      expect(password().obscureText, isTrue);
      await tester.tap(find.byTooltip('Show password'));
      await start.frames(2);
      expect(password().controller!.text, 'not this one');
      expect(password().obscureText, isFalse);
      await start.frames(40);
      expect(director.clock, greaterThan(clock));
      expect(director.opening.id, 'words');
      expect(start.storage.preferences['signIn.openings'], startsWith('words'));
    });
  });

  testWidgets('coming back from another page plays nothing again', (
    tester,
  ) async {
    await signIn(tester, (start) async {
      await start.frames(100);
      final director = start.director, clock = director.clock;
      await tester.tap(find.text('I have an invitation'));
      await start.frames(20);
      final away = director.clock;
      await start.frames(50);
      expect(director.clock, away, reason: 'hidden pages do not draw');
      tester.state<NavigatorState>(find.byType(Navigator).first).pop();
      await start.frames(30);
      expect(start.director, same(director));
      expect(director.finished, isTrue);
      expect(director.clock, greaterThanOrEqualTo(clock));
      expect(start.storage.preferences['signIn.openings'], startsWith('words'));
    });
  });

  testWidgets('drawing stops in the background and slows once at rest', (
    tester,
  ) async {
    await signIn(tester, (start) async {
      final director = start.director;
      var drawn = 0;
      director.addListener(() => drawn++);
      await start.frames(60, 16);
      expect(drawn, greaterThan(55));
      director.finish();
      await start.frames(20, 16);
      drawn = 0;
      await start.frames(120, 8);
      expect(drawn, inInclusiveRange(24, 34));

      tester.binding
        ..handleAppLifecycleStateChanged(AppLifecycleState.inactive)
        ..handleAppLifecycleStateChanged(AppLifecycleState.hidden);
      await start.frames(2);
      drawn = 0;
      await tester.pump(const Duration(seconds: 4));
      await start.frames(20);
      expect(drawn, 0);
      final clock = director.clock;
      tester.binding
        ..handleAppLifecycleStateChanged(AppLifecycleState.inactive)
        ..handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await start.frames(20);
      expect(drawn, greaterThan(5));
      expect(director.clock - clock, lessThan(1));
    });
  });

  testWidgets('Home is there at once and the letters fly over it', (
    tester,
  ) async {
    await signIn(tester, (start) async {
      await tester.enterText(field('Username'), 'reader');
      await tester.enterText(field('Password'), 'a long password');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      final farewell = find.descendant(
        of: find.byType(PerchFarewell),
        matching: find.byType(CustomPaint),
      );
      var frames = 0;
      while (find.byType(Workspace).evaluate().isEmpty) {
        await start.frames(1, 16);
        expect(++frames, lessThan(6));
      }
      expect(farewell, findsOneWidget);
      expect(find.byType(PerchArt), findsNothing);
      expect(
        tester
            .hitTestOnBinding(const Offset(200, 400))
            .path
            .any((entry) => entry.target == tester.renderObject(farewell)),
        isFalse,
      );
      await start.frames(1, 2000);
      expect(farewell, findsOneWidget, reason: 'a slow Home keeps the letters');
      await start.frames(45);
      expect(farewell, findsNothing);
    });
  });

  testWidgets('VoiceOver finds one picture and hears nothing as it plays', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    final spoken = <Object?>[];
    tester.binding.defaultBinaryMessenger.setMockDecodedMessageHandler(
      SystemChannels.accessibility,
      (message) async => spoken.add(message),
    );
    await signIn(tester, (start) async {
      await start.frames(100);
      expect(find.bySemanticsLabel(_picture), findsOneWidget);
      expect(
        tester
            .getSemantics(find.bySemanticsLabel(_picture))
            .flagsCollection
            .isImage,
        isTrue,
      );
      expect(find.bySemanticsLabel('Home Library, your server'), findsNothing);
      expect(
        find.bySemanticsLabel('Rosewood Library, your server'),
        findsOneWidget,
      );
      expect(spoken, isEmpty);
    });
    semantics.dispose();
  });
}
