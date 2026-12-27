import 'package:flutter/widgets.dart';
import 'package:video_player/video_player.dart';

import '../../data/watching.dart';
import '../../ui/couch/film_window.dart';
import 'film_hands.dart';
import 'inline_player.dart';

class FilmFace extends StatefulWidget {
  const FilmFace.stage(this.player, this.hands, {super.key})
    : place = FilmHands.stage;
  const FilmFace.pocket(this.player, this.hands, {super.key})
    : place = FilmHands.pocket;
  const FilmFace.seat(this.player, this.hands, {super.key}) : place = null;
  final FilmPlayer player;
  final FilmHands hands;
  final Object? place;

  static double shapeOf(FilmPlayer player) => switch (player) {
    InlineFilmPlayer(:final film?) when film.value.isInitialized =>
      film.value.aspectRatio,
    _ => 16 / 9,
  };

  @override
  State<FilmFace> createState() => _FilmFaceState();
}

class _FilmFaceState extends State<FilmFace> {
  late bool _shown = widget.hands.shows(_who);
  Object get _who => widget.place ?? this;

  @override
  void initState() {
    super.initState();
    widget.hands.addListener(_handed);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (widget.place != null || !widget.hands.single) return;
    if (ModalRoute.of(context)?.isCurrent ?? true) widget.hands.take(this);
  }

  @override
  void dispose() {
    widget.hands
      ..removeListener(_handed)
      ..drop(_who);
    super.dispose();
  }

  void _handed() {
    final shown = widget.hands.shows(_who);
    if (!mounted || shown == _shown) return;
    setState(() => _shown = shown);
    if (!shown) return;
    if (widget.player case final InlineFilmPlayer inline) {
      inline.carried();
    }
  }

  @override
  Widget build(BuildContext context) => switch (widget.player) {
    _ when !_shown => const SizedBox.expand(),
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
            child: widget.hands.single
                ? KeyedSubtree(key: widget.hands.key, child: VideoPlayer(film))
                : VideoPlayer(film),
          ),
        );
      },
    ),
    _ => const CustomPaint(size: Size.infinite, painter: FilmOpening(1)),
  };
}
