import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:video_player/video_player.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/watch/inline_player.dart';

class _Film extends VideoPlayerController {
  _Film(super.address, this.size) : super.networkUrl();
  final Size size;

  void now({bool? playing, bool? buffering}) => value = value.copyWith(
    isPlaying: playing,
    isBuffering: buffering,
    isInitialized: true,
    size: size,
    duration: const Duration(minutes: 8),
  );

  @override
  Future<void> initialize() async => now();
  @override
  Future<void> play() async => now(playing: true);
  @override
  Future<void> pause() async => now(playing: false);
  @override
  bool isAudioTrackSupportAvailable() => false;
}

void main() {
  Future<(InlineFilmPlayer, _Film, List<FilmState>)> open([
    Size size = const Size(1920, 1080),
  ]) async {
    late final _Film film;
    final player = InlineFilmPlayer(
      (_) async => const [],
      make: (address) => film = _Film(address, size),
    );
    final seen = <FilmState>[];
    player.addListener(() {
      if (seen.lastOrNull != player.state) seen.add(player.state);
    });
    await player.open(
      Uri.parse('https://server.example/film'),
      start: Duration.zero,
    );
    seen.clear();
    return (player, film, seen);
  }

  testWidgets('A film opened to rest makes no sound until Play', (t) async {
    final films = <_Film>[];
    final player = InlineFilmPlayer(
      (_) async => const [],
      make: (address) {
        films.add(_Film(address, const Size(1920, 1080)));
        return films.last;
      },
    );
    final address = Uri.parse('https://server.example/film');
    await player.open(address, start: Duration.zero, plays: false);
    await t.pump(const Duration(seconds: 5));
    expect(films.single.value.isPlaying, isFalse);
    expect(player.state, FilmState.paused);
    await player.play();
    expect(player.state, FilmState.playing);
    final opening = player.open(address, start: Duration.zero, plays: false);
    await t.idle();
    await player.play();
    await opening;
    expect(player.state, FilmState.playing);
    player.dispose();
  });

  testWidgets('A film that loads is not a paused film', (t) async {
    final (player, film, seen) = await open();
    film
      ..now(buffering: true)
      ..now(playing: false);
    await t.pump(const Duration(seconds: 5));
    expect(player.state, FilmState.waiting);
    film
      ..now(buffering: false)
      ..now(playing: true);
    expect(seen, [FilmState.waiting, FilmState.playing]);
    await t.pump(const Duration(seconds: 5));
    expect(player.state, FilmState.playing);
    player.dispose();
  });

  testWidgets('A film with sound but no picture it can show has failed', (
    t,
  ) async {
    final (player, film, _) = await open(Size.zero);
    expect(player.state, FilmState.failed);
    expect(film.value.isPlaying, isFalse);
    player.dispose();
  });

  testWidgets('A film that a call stops is a paused film', (t) async {
    final (player, film, _) = await open();
    film.now(playing: false);
    await t.pump(const Duration(milliseconds: 500));
    expect(player.state, FilmState.paused);
    film.now(playing: true);
    expect(player.state, FilmState.playing);
    player.dispose();
  });

  testWidgets('A film paused by hand is paused at once, and stays so while '
      'it loads', (t) async {
    final (player, film, _) = await open();
    await player.pause();
    expect(player.state, FilmState.paused);
    film.now(buffering: true);
    expect(player.state, FilmState.paused);
    player.dispose();
  });

  testWidgets('A film the page stops while it is moved goes on, once', (
    t,
  ) async {
    final (player, film, _) = await open();
    player.carried();
    film.now(playing: false);
    await t.pump();
    expect(player.state, FilmState.playing);
    film.now(playing: false);
    await t.pump(const Duration(milliseconds: 500));
    expect(player.state, FilmState.paused);
    player.dispose();
  });
}
