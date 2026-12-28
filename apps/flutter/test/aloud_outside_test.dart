import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/listening_dock.dart';
import 'package:wordperch_playground/reader/now_playing.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/speech/native_music.dart';
import 'package:wordperch_playground/speech/speaker.dart';
import 'package:wordperch_playground/studio/fixture.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

class _Voice implements Speaker {
  static const sentence = Duration(seconds: 1);
  int asked = 0;
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) {
    asked++;
    return Future.delayed(sentence, () => true);
  }

  @override
  Future<List<SpeechVoice>> voices() async => [];
  @override
  void stop() {}
  @override
  void dispose() {}
}

final _book = CatalogBook.fromJson({
  'id': 'test',
  'title': 'The River Gate',
  'library': 'Home',
});

class _Rig {
  _Rig(this.t, this.r, this.voice, this.player, this.dock);
  final WidgetTester t;
  final ReadingSession r;
  final _Voice voice;
  final ListenController player;
  final ListeningDock dock;
  final sent = <MethodCall>[];

  static Future<_Rig> open(WidgetTester t) async =>
      over(t, await ReadingSession.open(fixture(), 'u', 'test', null));

  static Future<_Rig> over(WidgetTester t, ReadingSession r) async {
    final voice = _Voice();
    final player = ListenController(r, engine: voice);
    final dock = ListeningDock()..park((book: _book, player: player));
    final rig = _Rig(t, r, voice, player, dock);
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      NativeMusic.channel,
      (call) async {
        rig.sent.add(call);
        return null;
      },
    );
    player.showOutside(() => throw StateError('only on an iPhone'), (
      (
        chapter: () => 'Chapter ${r.section + 1}',
        play: 'Play',
        pause: 'Pause',
        back: 'Back 15 seconds',
        ahead: 'On 15 seconds',
        heading: 'Music',
      ),
      (size) async => Uint8List.fromList([size ~/ 100]),
    ));
    await t.pump();
    return rig;
  }

  List<Map<Object?, Object?>> get shows => [
    for (final call in sent)
      if (call.method == 'show') call.arguments as Map,
  ];
  Map<Object?, Object?> get shown => shows.last;

  void leave() => dock.didChangeAppLifecycleState(AppLifecycleState.paused);

  Future<void> tell(String name, [Map<String, Object?> values = const {}]) => t
      .binding
      .defaultBinaryMessenger
      .handlePlatformMessage(
        NativeMusic.channel.name,
        NativeMusic.channel.codec.encodeMethodCall(MethodCall(name, values)),
        (_) {},
      )
      .then((_) => t.pump());

  Future<void> close() async {
    dock.dispose();
    await t.pump(const Duration(minutes: 6));
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      NativeMusic.channel,
      null,
    );
  }
}

final _android = TargetPlatformVariant.only(TargetPlatform.android);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('Nothing is shown before the first Play', (t) async {
    final rig = await _Rig.open(t);
    expect(rig.shows, isEmpty);
    expect(NowPlaying.shown.value, isFalse);
    await rig.close();
  }, variant: _android);

  testWidgets('Listen reads on when the app is left and shows its book', (
    t,
  ) async {
    final rig = await _Rig.open(t);
    rig.player.toggle();
    await t.pump();
    expect(rig.shown['aloud'], isTrue);
    expect(rig.shown['title'], 'Chapter ${rig.r.section + 1}');
    expect(rig.shown['artist'], rig.r.book?.title ?? '');
    expect(rig.shown['aheadLabel'], 'On 15 seconds');
    expect(rig.shows.any((s) => (s['cover'] as Uint8List?)?.first == 6), true);
    expect(NowPlaying.shown.value, isTrue);
    expect(rig.r.showsItself, isTrue);

    rig.leave();
    final before = rig.voice.asked;
    await t.pump(_Voice.sentence);
    await t.pump(_Voice.sentence);
    expect(rig.player.playing, isTrue);
    expect(rig.voice.asked, greaterThan(before));
    await rig.close();
    expect(rig.sent.last.method, 'dispose');
    expect(NowPlaying.shown.value, isFalse);
  }, variant: _android);

  testWidgets('The end of the book ends it', (t) async {
    final rig = await _Rig.open(t);
    rig.player.toggle();
    await t.pump();
    rig.leave();
    for (var i = 0; i < 200 && rig.player.readsOn; i++) {
      await t.pump(_Voice.sentence);
    }
    expect(rig.player.ended, isTrue);
    expect(rig.shown['playing'], isFalse);
    await rig.close();
  }, variant: _android);

  for (final (name, shares) in [
    ('A new chapter', false),
    ('A chapter that goes on in the next file', true),
  ]) {
    testWidgets('$name never looks like a pause', (t) async {
      await PhoneTour.run(
        t,
        screen: const Size(402, 874),
        novel: SampleNovel(),
        (tour) async {
          final api = tour.session.api;
          final r = await ReadingSession.open(api, 'u', tour.book.id, null);
          final [first, second, ...] = r.edition.chapters;
          Future<int> middle(String href) async {
            final text = await r.editions.chapter(r.edition, href);
            return text.indexOf('\n', text.length ~/ 2) + 1;
          }

          r.contents = [
            for (final (i, (href, offset)) in [
              (first, 0),
              if (shares) (first, await middle(first)),
              (second, shares ? await middle(second) : 0),
            ].indexed)
              {
                'title': 'Chapter ${i + 1}',
                'href': href,
                'offset': offset,
                'depth': 0,
              },
          ];
          r.sections = [
            for (final href in r.edition.chapters)
              {
                'href': href,
                'length': r.edition.lengthOf(href),
                'words': RegExp(
                  r'\S+',
                ).allMatches(await r.editions.chapter(r.edition, href)).length,
              },
          ];
          final rig = await _Rig.over(t, r);
          r.seek(r.text.length - 200);
          rig.player.toggle();
          await t.pump();
          for (var i = 0; i < 300 && r.section == 0; i++) {
            rig.leave();
            await t.pump(const Duration(milliseconds: 100));
          }
          await t.pump(_Voice.sentence);
          expect((r.section, rig.player.playing), (1, true));
          rig.player.seek(shares ? .01 : .5);
          for (var i = 0; i < 20; i++) {
            rig.leave();
            await t.pump(const Duration(milliseconds: 20));
          }
          expect(rig.player.playing, isTrue);
          expect(r.section, shares ? 0 : isPositive);
          expect(rig.shows.map((s) => s['playing']).toSet(), {true});
          await rig.close();
        },
      );
    }, variant: _android);
  }

  testWidgets('Focus still pauses when the app is left', (t) async {
    await PhoneTour.run(t, (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      final r = t.widget<PageBody>(find.byType(PageBody)).reader;
      r.mode(true);
      await tour.settle(20);
      r.start();
      expect(r.playing, isTrue);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
      expect(r.playing, isFalse);
      expect(NowPlaying.shown.value, isFalse);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await tour.settle(20);
      expect(r.playing, isFalse);
    }, screen: const Size(402, 874));
  }, variant: _android);

  testWidgets('A move from the lock screen never looks like a pause', (
    t,
  ) async {
    final rig = await _Rig.open(t);
    rig.player.toggle();
    await t.pump();
    final start = rig.r.offset;
    await rig.tell('ahead');
    expect(rig.r.offset, greaterThan(start));
    await rig.tell('back');
    expect(rig.r.offset, start);
    final whole = rig.shown['length']! as double;
    await rig.tell('music', {'seek': whole / 2});
    expect(rig.player.position, closeTo(.5, .05));
    expect(rig.player.playing, isTrue);
    expect(rig.shows.map((s) => s['playing']).toSet(), {true});
    await rig.close();
  }, variant: _android);

  testWidgets('The buttons pause and go on', (t) async {
    final rig = await _Rig.open(t);
    rig.player.toggle();
    await t.pump();
    await rig.tell('pause');
    expect((rig.player.playing, rig.shown['playing']), (false, false));
    await rig.tell('play');
    expect((rig.player.playing, rig.shown['playing']), (true, true));
    await rig.tell('toggle');
    expect(rig.player.playing, isFalse);
    await rig.tell('toggle');
    expect(rig.player.playing, isTrue);
    await rig.close();
  }, variant: _android);

  testWidgets('Only a short interruption is followed by the voice', (t) async {
    final rig = await _Rig.open(t);
    rig.player.toggle();
    await t.pump();
    await rig.tell('interrupted');
    expect(rig.player.playing, isFalse);
    await rig.tell('resumed');
    expect(rig.player.playing, isTrue);

    await rig.tell('interrupted');
    await rig.tell('pause');
    await rig.tell('resumed');
    expect(rig.player.playing, isFalse);

    for (final end in ['lost', 'unplugged']) {
      await rig.tell('play');
      expect(rig.player.playing, isTrue);
      await rig.tell(end);
      await rig.tell('resumed');
      expect(rig.player.playing, isFalse, reason: end);
    }
    await rig.close();
  }, variant: _android);

  testWidgets('The sleep timer ends it', (t) async {
    final rig = await _Rig.open(t);
    rig.player
      ..setTimer(15)
      ..toggle();
    await t.pump();
    rig.leave();
    await t.pump(const Duration(minutes: 15));
    await t.pump();
    expect((rig.player.playing, rig.shown['playing']), (false, false));
    await rig.close();
  }, variant: _android);
}
