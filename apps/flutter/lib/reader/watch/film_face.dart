import 'package:flutter/scheduler.dart';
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
  bool _shown = false, _seated = false;
  Animation<double>? _cover;
  Object get _who => widget.place ?? this;

  @override
  void initState() {
    super.initState();
    _shown = widget.hands.shows(_who);
    widget.hands.addListener(_handed);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (widget.place != null || !widget.hands.single) return;
    final route = ModalRoute.of(context);
    final drawn = TickerMode.valuesOf(context).enabled;
    _seated = drawn && (route?.isCurrent ?? true);
    if (_cover != route?.secondaryAnimation) {
      _cover?.removeStatusListener(_covered);
      _cover = route?.secondaryAnimation?..addStatusListener(_covered);
    }
    if (_seated) {
      widget.hands.take(this);
    } else if (!drawn) {
      widget.hands.drop(this);
    }
  }

  void _covered(AnimationStatus status) {
    if (!_seated && status.isForwardOrCompleted) widget.hands.drop(this);
  }

  void _return() {
    if (mounted && _seated && widget.hands.pocketed) widget.hands.take(this);
  }

  @override
  void dispose() {
    _cover?.removeStatusListener(_covered);
    widget.hands
      ..removeListener(_handed)
      ..drop(_who);
    super.dispose();
  }

  void _handed() {
    if (!mounted) return;
    if (_seated && widget.hands.pocketed) {
      SchedulerBinding.instance.addPostFrameCallback((_) => _return());
    }
    final shown = widget.hands.shows(_who);
    if (shown == _shown) return;
    setState(() => _shown = shown);
  }

  @override
  Widget build(BuildContext context) => !_shown
      ? const SizedBox.expand()
      : widget.hands.single
      ? KeyedSubtree(key: widget.hands.key, child: _film())
      : _film();

  Widget _film() => switch (widget.player) {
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
