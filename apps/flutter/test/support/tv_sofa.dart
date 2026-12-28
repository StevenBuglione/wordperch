import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/reader/tv_controls.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/music/replies.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'phone_tour.dart';

const tvScreen = Size(1920, 1080);

class TvSofa {
  TvSofa(this.tour);
  final PhoneTour tour;
  WidgetTester get tester => tour.tester;

  static Future<void> run(
    WidgetTester tester,
    Future<void> Function(TvSofa sofa) body, {
    SampleNovel? novel,
    double textScale = 1,
    Map<String, String> settings = const {},
    Map<String, Object> replies = const {},
    SampleMusic? music,
    String? layout,
    ChatPreviewState? chats,
  }) => PhoneTour.run(
    tester,
    (tour) => body(TvSofa(tour)),
    screen: tvScreen,
    edges: FakeViewPadding.zero,
    tv: true,
    novel: novel ?? (music == null && layout == null ? SampleNovel() : null),
    layout: layout,
    textScale: textScale,
    settings: settings,
    replies: replies,
    music: music,
    chats: chats,
  );

  LibrarySession get session => tester
      .widget<DiscoveryView>(find.byType(DiscoveryView, skipOffstage: false))
      .session;

  TvControls get controls => session.onTv.value!;

  Future<void> open() async {
    await tour.visit(['reader', 'test']);
    await tour.settle();
  }

  Future<void> press(LogicalKeyboardKey key, [int times = 1]) async {
    for (var i = 0; i < times; i++) {
      await tester.sendKeyEvent(key);
      await tour.settle(4);
    }
  }

  Future<void> hold(LogicalKeyboardKey key, int repeats) async {
    await tester.sendKeyDownEvent(key);
    for (var i = 0; i < repeats; i++) {
      await tester.pump(const Duration(milliseconds: 50));
      await tester.sendKeyRepeatEvent(key);
    }
    await tester.sendKeyUpEvent(key);
    await tour.settle();
  }
}
