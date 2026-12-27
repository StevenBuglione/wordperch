import 'package:material_ui/material_ui.dart';
import 'package:video_player/video_player.dart';

import '../../data/watching.dart';
import '../../kit.dart';
import '../../ui/couch/film_window.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'inline_player.dart';

class FilmScreen extends StatelessWidget {
  const FilmScreen(this.player, {super.key});
  final FilmPlayer player;

  @override
  Widget build(BuildContext context) => switch (player) {
    final InlineFilmPlayer inline => ListenableBuilder(
      listenable: inline,
      builder: (context, _) {
        final film = inline.film;
        return ColoredBox(
          color: Colors.black,
          child: film == null || !film.value.isInitialized
              ? const SizedBox.expand()
              : Center(
                  child: AspectRatio(
                    aspectRatio: film.value.aspectRatio,
                    child: VideoPlayer(film),
                  ),
                ),
        );
      },
    ),
    _ => const CustomPaint(size: Size.infinite, painter: FilmOpening(1)),
  };
}

class FilmFace extends StatelessWidget {
  const FilmFace(this.player, {super.key});
  final FilmPlayer player;

  static double shapeOf(FilmPlayer player) => switch (player) {
    InlineFilmPlayer(:final film?) when film.value.isInitialized =>
      film.value.aspectRatio,
    _ => 16 / 9,
  };

  @override
  Widget build(BuildContext context) => switch (player) {
    final InlineFilmPlayer inline => ListenableBuilder(
      listenable: inline,
      builder: (context, _) {
        final film = inline.film;
        if (film == null || !film.value.isInitialized) {
          return const SizedBox.expand();
        }
        return FittedBox(
          fit: BoxFit.cover,
          clipBehavior: Clip.hardEdge,
          child: SizedBox(
            width: 1000 * film.value.aspectRatio,
            height: 1000,
            child: VideoPlayer(film),
          ),
        );
      },
    ),
    _ => const CustomPaint(size: Size.infinite, painter: FilmOpening(1)),
  };
}

class FilmLine extends StatelessWidget {
  const FilmLine(this.line, this.size, {super.key});
  final String line;
  final double size;

  static const _edge = [
    Shadow(blurRadius: 6),
    Shadow(blurRadius: 14, color: Color(0xb3000000)),
  ];

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.5,
    child: Text(
      line,
      textAlign: TextAlign.center,
      style: type(
        size,
        weight: FontWeight.w600,
        height: 1.28,
      ).copyWith(color: Colors.white, shadows: _edge),
    ),
  );
}

class FilmWaits extends StatelessWidget {
  const FilmWaits(this.size, {super.key});
  final double size;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: const Duration(milliseconds: 700),
    curve: const Interval(.6, 1),
    builder: (_, shown, child) => Opacity(opacity: shown, child: child),
    child: Center(
      child: SizedBox.square(
        dimension: size,
        child: CircularProgressIndicator(
          strokeWidth: size / 14,
          color: Colors.white,
        ),
      ),
    ),
  );
}

class FilmStops extends StatelessWidget {
  const FilmStops(this.trouble, this.size, {this.again, super.key});
  final FilmTrouble? trouble;
  final double size;
  final Widget? again;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Center(
      child: Semantics(
        liveRegion: true,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            WpGlyph(
              Icons.movie_outlined,
              size: size * 2.4,
              color: Colors.white70,
            ),
            SizedBox(height: size * .8),
            ConstrainedBox(
              constraints: BoxConstraints(maxWidth: size * 26),
              child: text(
                trouble == FilmTrouble.away
                    ? words.watchAway
                    : words.watchCannot,
                size,
                weight: FontWeight.w600,
                align: TextAlign.center,
                color: Colors.white,
              ),
            ),
            if (again case final button? when trouble == FilmTrouble.away) ...[
              SizedBox(height: size * 1.2),
              button,
            ],
          ],
        ),
      ),
    );
  }
}
