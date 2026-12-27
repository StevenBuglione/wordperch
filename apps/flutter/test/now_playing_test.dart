import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/listening_dock.dart';
import 'package:wordperch_playground/reader/now_playing.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/speech/speaker.dart';
import 'package:wordperch_playground/studio/fixture.dart';

class _Voice implements Speaker {
  final phrases = <String>[];
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary word, {
    bool deviceOnly = false,
  }) {
    phrases.add(text);
    return Future<bool>.delayed(const Duration(minutes: 5), () => true);
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}

final _book = CatalogBook.fromJson({
  'id': 'test',
  'title': 'The River Gate',
  'library': 'Home',
});

void main() {
  testWidgets('Listening continues outside the app and follows its controls', (
    t,
  ) async {
    final sent = <MethodCall>[];
    final messenger = t.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(NowPlaying.channel, (call) async {
      sent.add(call);
      return null;
    });
    Future<void> press(String name, [Object? value]) async {
      await messenger.handlePlatformMessage(
        NowPlaying.channel.name,
        NowPlaying.channel.codec.encodeMethodCall(MethodCall(name, value)),
        (_) {},
      );
      await t.pump();
    }

    final source = await ReadingSession.open(fixture(), 'u', 'test', null);
    final voice = _Voice();
    final player = ListenController(source, engine: voice);
    player.showOutside(
      () => NowPlaying(
        player,
        () => 'Chapter ${source.section + 1}',
        () async => Uint8List.fromList([1, 2, 3]),
      ),
    );
    await t.pump();
    expect(sent, isEmpty);

    player.toggle();
    await t.pump();
    Map<Object?, Object?> shown() => sent.last.arguments as Map;
    expect(shown()['playing'], isTrue);
    expect(shown()['title'], 'Chapter ${source.section + 1}');
    expect((shown()['back'], shown()['ahead']), (15, 15));
    expect(
      sent.where((c) => (c.arguments as Map).containsKey('artwork')).length,
      1,
    );

    final dock = ListeningDock()..park((book: _book, player: player));
    dock.didChangeAppLifecycleState(AppLifecycleState.paused);
    expect(player.playing, isTrue);

    await press('pause');
    expect(player.playing, isFalse);
    expect(shown()['playing'], isFalse);
    await press('resume');
    expect(player.playing, isFalse);

    await press('play');
    expect(player.playing, isTrue);
    await press('interrupted');
    expect(player.playing, isFalse);
    await press('resume');
    expect(player.playing, isTrue);

    final before = player.position;
    await press('skip', 15.0);
    expect(player.position, greaterThan(before));
    expect(player.playing, isTrue);
    await press('seek', 0.0);
    expect(player.position, 0);

    final handedOver = <String>[];
    void free() => handedOver.add(sent.last.method);
    NowPlaying.shown.addListener(free);
    addTearDown(() => NowPlaying.shown.removeListener(free));
    dock.dispose();
    await t.pump();
    expect(handedOver, ['clear']);
    expect(sent.last.method, 'clear');
    messenger.setMockMethodCallHandler(NowPlaying.channel, null);
    await t.pump(const Duration(minutes: 6));
  }, variant: TargetPlatformVariant.only(TargetPlatform.iOS));

  testWidgets('A film holds the lock screen until it is closed', (t) async {
    final sent = <MethodCall>[];
    final messenger = t.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(NowPlaying.channel, (call) async {
      sent.add(call);
      return null;
    });
    Future<void> press(String name, [Object? value]) async {
      await messenger.handlePlatformMessage(
        NowPlaying.channel.name,
        NowPlaying.channel.codec.encodeMethodCall(MethodCall(name, value)),
        (_) {},
      );
      await t.pump();
    }

    Map<Object?, Object?> shown() => sent.last.arguments as Map;

    final source = await ReadingSession.open(fixture(), 'u', 'test', null);
    final player = ListenController(source, engine: _Voice());
    player.showOutside(
      () => NowPlaying(player, () => 'Chapter', () async => null),
    );
    player.toggle();
    await t.pump();
    player.pause();
    await t.pump();
    expect(shown()['title'], 'Chapter');

    final heard = <Object>[];
    final film = FilmNowPlaying()
      ..onSignal = heard.add
      ..onSeek = heard.add
      ..show((
        title: 'The Lamp Room',
        artist: null,
        cover: null,
        playing: true,
        more: false,
        seconds: 60,
        length: 6720,
        next: '',
        play: '',
        pause: '',
        heading: '',
        back: '',
        ahead: '',
      ));
    expect(shown()['title'], 'The Lamp Room');
    expect((shown()['back'], shown()['ahead']), (10, 10));
    expect(shown()['artwork'], isEmpty);
    for (final name in ['play', 'pause', 'toggle', 'resume']) {
      await press(name);
    }
    await press('skip', -10.0);
    await press('skip', 10.0);
    await press('seek', .5);
    expect(heard, [
      MusicSignal.play,
      MusicSignal.pause,
      MusicSignal.toggle,
      MusicSignal.back,
      MusicSignal.ahead,
      3360.0,
    ]);
    expect(player.canPause, isFalse);
    expect(shown()['title'], 'The Lamp Room');

    film.dispose();
    expect(shown()['title'], 'Chapter');
    expect(shown()['playing'], isFalse);
    expect(shown()['artwork'], isEmpty);
    expect(NowPlaying.shown.value, isTrue);
    await press('play');
    expect(player.playing, isTrue);
    expect(heard.length, 6);

    final dock = ListeningDock()..park((book: _book, player: player));
    final next = FilmNowPlaying();
    dock.dispose();
    expect(sent.last.method, 'show');
    next.dispose();
    expect(sent.last.method, 'clear');
    expect(NowPlaying.shown.value, isFalse);
    messenger.setMockMethodCallHandler(NowPlaying.channel, null);
    await t.pump(const Duration(minutes: 6));
  }, variant: TargetPlatformVariant.only(TargetPlatform.iOS));

  testWidgets('Other devices still pause when the app leaves the screen', (
    t,
  ) async {
    final source = await ReadingSession.open(fixture(), 'u', 'test', null);
    final player = ListenController(source, engine: _Voice());
    player.showOutside(() => throw StateError('unsupported'));
    player.toggle();
    final dock = ListeningDock()..park((book: _book, player: player));
    dock.didChangeAppLifecycleState(AppLifecycleState.paused);
    expect(player.playing, isFalse);
    dock.dispose();
    await t.pump(const Duration(minutes: 6));
  }, variant: TargetPlatformVariant.only(TargetPlatform.android));
}
