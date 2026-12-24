import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/location.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/studio/chat_preview/live.dart';

import 'support/phone_tour.dart';

class _Browser implements BrowserHistory {
  final entries = <(int, ReaderLocation)>[];
  int at = -1;
  HistoryEvent? _changed;

  ReaderLocation get place => entries[at].$2;

  @override
  void listen(HistoryEvent? change) => _changed = change;

  @override
  void replace(int depth, ReaderLocation location) {
    if (at < 0) {
      entries.add((depth, location));
      at = 0;
    }
    entries[at] = (depth, location);
  }

  @override
  void push(int depth, ReaderLocation location) {
    entries
      ..removeRange(at + 1, entries.length)
      ..add((depth, location));
    at++;
  }

  @override
  void go(int steps) {
    at += steps;
    final (depth, location) = entries[at];
    scheduleMicrotask(() => _changed?.call(depth, location));
  }
}

enum _Under { home, chats, book }

class _Call {
  _Call(this.tour, this.browser, this.under);
  final PhoneTour tour;
  final _Browser browser;
  final _Under under;

  static Future<void> over(
    WidgetTester tester,
    _Under under,
    Future<void> Function(_Call call) body,
  ) async {
    final browser = _Browser();
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      history: browser,
      settings: const {'reader.layout': 'scroll'},
      around: (app, library) {
        final talks = PreviewTalks(() => library.books)
          ..hold = PreviewHold.listening;
        return VoiceScope(
          talks.create,
          audio: () => PreviewSound(mouth: talks.mouth),
          child: app,
        );
      },
      (tour) async {
        tester.binding.handleAppLifecycleStateChanged(
          AppLifecycleState.resumed,
        );
        final session = tour.session;
        await tour.steps(['Chats']);
        await tour.settle(10);
        await tour.tap('Talk');
        await tour.settle(20);
        final call = _Call(tour, browser, under);
        call.live.minimise();
        await tour.settle(20);
        switch (under) {
          case _Under.home:
            await tour.steps(['Show tabs', 'Home']);
          case _Under.chats:
            break;
          case _Under.book:
            final book = await session.catalog.book('test');
            await tour.show(ReadingPage(session, book, null));
        }
        await tour.settle(30);
        call.settled = call.page;
        await call.fill();
        await body(call);
      },
    );
  }

  late final (int, String, bool) settled;

  LiveTalk get live =>
      tour.tester.widget<LiveStage>(find.byType(LiveStage)).talk;

  (int, String, bool) get page => (
    browser.at,
    browser.place.hash,
    find.byType(ReadingPage).evaluate().isNotEmpty,
  );

  Future<void> fill() async {
    live.expand();
    await tour.settle(20);
    expect(live.expanded, isTrue);
  }

  Future<bool> back() async {
    final handled = await tour.tester.binding.handlePopRoute();
    await tour.settle(30);
    return handled;
  }

  Future<bool> escape() async {
    final handled = await tour.tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tour.settle(30);
    return handled;
  }

  Future<void> browserBack() async {
    browser.go(-1);
    await tour.settle(30);
  }

  void isSmall() {
    expect(live.active, isTrue, reason: 'the call goes on');
    expect(live.expanded, isFalse);
    expect(page, settled, reason: 'the page underneath stays where it was');
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final under in _Under.values) {
    for (final (way, press) in [
      ('Back', (_Call call) => call.back()),
      ('Escape', (_Call call) => call.escape()),
      ('The browser’s Back', (_Call call) => call.browserBack()),
    ]) {
      testWidgets('$way only minimises a call over ${under.name}', (
        tester,
      ) async {
        await _Call.over(tester, under, (call) async {
          await press(call);
          call.isSmall();
          await call.fill();
          await press(call);
          call.isSmall();
        });
      });
    }
  }

  testWidgets('Back returns to the page once the call is small', (
    tester,
  ) async {
    await _Call.over(tester, _Under.book, (call) async {
      await call.back();
      call.isSmall();
      for (var i = 0; i < 3 && call.page.$3; i++) {
        await call.back();
      }
      expect(find.byType(ReadingPage), findsNothing);
      expect(call.live.active, isTrue);
    });
    await _Call.over(tester, _Under.home, (call) async {
      expect(await call.back(), isTrue);
      expect(await call.back(), isFalse);
    });
  });

  testWidgets('minimising by hand leaves no extra step in the browser', (
    tester,
  ) async {
    await _Call.over(tester, _Under.book, (call) async {
      call.live.minimise();
      await call.tour.settle(20);
      call.isSmall();
    });
  });

  testWidgets('ending the call gives Back to the page again', (tester) async {
    await _Call.over(tester, _Under.home, (call) async {
      unawaited(call.live.end());
      await call.tour.settle(30);
      expect(find.byType(LiveStage), findsNothing);
      expect(call.page, call.settled);
      expect(await call.back(), isFalse);
    });
  });

  testWidgets('Android asks the app about Back while a call covers Home', (
    tester,
  ) async {
    final asked = <Object?>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'SystemNavigator.setFrameworkHandlesBack') {
          asked.add(call.arguments);
        }
        return null;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        null,
      ),
    );
    await _Call.over(tester, _Under.home, (call) async {
      expect(asked.last, isTrue);
      await call.back();
      expect(asked.last, isFalse);
    });
  });
}
