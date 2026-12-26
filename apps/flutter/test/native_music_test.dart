import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/speech/native_music.dart';

import 'support/music.dart';

class Song implements MusicSound {
  final bytes = tone();
  bool closed = false;
  @override
  Uri get address => Uri.parse('https://server.example/song');
  @override
  Future<({int length, String type})> open() async =>
      (length: bytes.length, type: 'audio/wav');
  @override
  Future<Uint8List> read(int from, int count) async {
    if (closed) throw StateError('closed');
    return Uint8List.sublistView(bytes, from, from + count);
  }

  @override
  void close() => closed = true;
}

void main() {
  final sent = <MethodCall>[];
  Object? loads = true;

  setUp(() {
    TestWidgetsFlutterBinding.ensureInitialized();
    sent.clear();
    loads = true;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(NativeMusic.channel, (call) async {
          sent.add(call);
          return call.method == 'load' ? loads : null;
        });
  });

  Future<Object?> native(String name, Map<String, Object?> values) async {
    Object? answer;
    await TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .handlePlatformMessage(
          NativeMusic.channel.name,
          NativeMusic.channel.codec.encodeMethodCall(MethodCall(name, values)),
          (reply) => answer = NativeMusic.channel.codec.decodeEnvelope(reply!),
        );
    return answer;
  }

  Map<Object?, Object?> last(String name) =>
      sent.lastWhere((call) => call.method == name).arguments as Map;

  MusicShown shown({
    double seconds = 0,
    bool playing = true,
    Uint8List? cover,
  }) => (
    title: 'A tone',
    artist: null,
    cover: cover,
    playing: playing,
    more: true,
    seconds: seconds,
    length: 60,
    next: 'Next',
    play: 'Play',
    pause: 'Pause',
    heading: 'Music',
    back: null,
    ahead: null,
  );

  test('A speed is passed on to the phone’s player', () async {
    final output = NativeMusic();
    expect(await output.load(Song()), isTrue);
    output.rate(2.5);
    expect(last('rate')['times'], 2.5);
    output.dispose();
  });

  test('The phone reads the song through the reader’s own session', () async {
    final output = NativeMusic();
    final song = Song();
    expect(await output.load(song), isTrue);
    final load = last('load');
    expect((load['length'], load['type']), (song.bytes.length, 'audio/wav'));
    expect(load.values.whereType<String>(), ['audio/wav']);
    final (player, turn) = (load['player'], load['turn']);
    expect(
      await native('read', {
        'player': player,
        'turn': turn,
        'from': 44,
        'count': 100,
      }),
      Uint8List.sublistView(song.bytes, 44, 144),
    );
    final next = Song();
    await output.load(next);
    expect(song.closed, isTrue);
    expect(
      await native('read', {
        'player': player,
        'turn': turn,
        'from': 0,
        'count': 10,
      }),
      isNull,
    );
    output.dispose();
    expect(next.closed, isTrue);
  });

  test('News about an old song is ignored', () async {
    final output = NativeMusic();
    final heard = <Object>[];
    output
      ..onSignal = heard.add
      ..onPlace = (seconds, length) => heard.add((seconds, length));
    await output.load(Song());
    final load = last('load');
    final now = {'player': load['player'], 'turn': load['turn']};
    await native('place', {...now, 'seconds': 3, 'length': 60.5});
    await native('ended', now);
    await native('ended', {...now, 'turn': -1});
    await native('ended', {...now, 'player': -1});
    expect(heard, [(3.0, 60.5), MusicSignal.ended]);
    output.dispose();
  });

  test('The lock screen and headphones reach every player', () async {
    final output = NativeMusic();
    final heard = <MusicSignal>[];
    output.onSignal = heard.add;
    for (final name in [
      'interrupted',
      'resumed',
      'unplugged',
      'play',
      'pause',
      'toggle',
      'next',
      'back',
      'ahead',
      'unheard-of',
    ]) {
      await native(name, {});
    }
    expect(heard, [
      MusicSignal.interrupted,
      MusicSignal.resumed,
      MusicSignal.unplugged,
      MusicSignal.play,
      MusicSignal.pause,
      MusicSignal.toggle,
      MusicSignal.next,
      MusicSignal.back,
      MusicSignal.ahead,
    ]);
    final asked = <double>[];
    output.onSeek = asked.add;
    await native('seek', {'seek': 12.5});
    expect(asked, [12.5]);
    output.dispose();
  });

  test('A film takes the lock screen and gives it back', () async {
    final book = NativeMusic(), pressed = <MusicSignal>[], went = <double>[];
    final cover = Uint8List.fromList([1, 2, 3]);
    book
      ..onSignal = pressed.add
      ..onSeek = went.add
      ..show(shown(cover: cover, playing: false));
    final film = NativeMusic.film(), heard = <MusicSignal>[], at = <double>[];
    film
      ..onSignal = heard.add
      ..onSeek = at.add;
    for (final name in ['play', 'pause', 'toggle', 'back', 'ahead']) {
      await native(name, {});
    }
    await native('seek', {'seek': 12.5});
    expect(heard, [
      MusicSignal.play,
      MusicSignal.pause,
      MusicSignal.toggle,
      MusicSignal.back,
      MusicSignal.ahead,
    ]);
    expect(at, [12.5]);
    expect([...pressed, ...went], isEmpty);

    film.show(shown());
    final shows = sent.where((call) => call.method == 'show');
    expect(last('show')['film'], isTrue);
    final (before, id) = (shows.length, last('show')['player']);
    book.show(shown(cover: cover, playing: false, seconds: 30));
    expect(shows.length, before);

    film.dispose();
    expect(shows.length, before + 1);
    final again = last('show');
    expect(again['player'], isNot(id));
    expect(again['cover'], cover);
    expect(
      (again['film'], again['seconds'], again['playing']),
      (false, 30, false),
    );
    expect(sent.last.method, 'dispose');
    await native('play', {});
    expect(pressed, [MusicSignal.play]);
    expect(heard.length, 5);

    final next = NativeMusic.film()..show(shown());
    final untouched = shows.length;
    next.dispose();
    expect(shows.length, untouched + 1);
    expect(
      (last('show')['player'], last('show')['seconds']),
      (again['player'], 30),
    );
    book.dispose();
  });

  test('A film isn’t paused by taking the sound from a book', () async {
    final book = NativeMusic(), film = NativeMusic.film();
    final pressed = <MusicSignal>[], heard = <MusicSignal>[];
    book.onSignal = pressed.add;
    film.onSignal = heard.add;
    await native('lost', {});
    await native('unplugged', {});
    expect(pressed, [MusicSignal.lost, MusicSignal.unplugged]);
    expect(heard, [MusicSignal.unplugged]);
    film.dispose();
    book.dispose();
  });

  test('A book’s music is out of reach while a film is open', () async {
    final music = NativeMusic(), pressed = <Object>[];
    music
      ..onSignal = pressed.add
      ..onSeek = pressed.add
      ..show(shown());
    NativeMusic.yieldToFilm();
    expect(sent.last.method, 'hide');
    final before = sent.length;
    for (final name in ['play', 'toggle', 'next']) {
      await native(name, {});
    }
    await native('seek', {'seek': 3.0});
    music.show(shown(playing: false, seconds: 40));
    expect(pressed, isEmpty);
    expect(sent.length, before);

    NativeMusic.filmClosed();
    expect((last('show')['seconds'], last('show')['playing']), (40, false));
    await native('play', {});
    expect(pressed, [MusicSignal.play]);
    music.dispose();
  });

  test('The lock screen is told only what changed', () async {
    final output = NativeMusic();
    final cover = Uint8List.fromList([1, 2, 3]);
    Iterable<MethodCall> shows() => sent.where((c) => c.method == 'show');
    output
      ..show(shown(cover: cover))
      ..show(shown(cover: cover, seconds: .4))
      ..show(shown(cover: cover, seconds: 1));
    expect(shows().length, 1);
    expect(last('show')['cover'], cover);
    output.show(shown(cover: cover, seconds: 30));
    expect(shows().length, 2);
    expect(last('show').containsKey('cover'), isFalse);
    output.show(shown(cover: cover, seconds: 30, playing: false));
    expect(last('show')['playing'], isFalse);
    output
      ..show(null)
      ..show(null);
    expect(sent.where((c) => c.method == 'hide').length, 1);
    output.dispose();
  });

  test('A phone that can’t play the format says no', () async {
    loads = false;
    final output = NativeMusic();
    expect(await output.load(Song()), isFalse);
    output.dispose();
  });
}
