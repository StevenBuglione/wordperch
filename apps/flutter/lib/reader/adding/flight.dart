import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../front/seated_cover.dart';
import '../front/series_place.dart';
import '../library_session.dart';

void flyToSeries(
  BuildContext context,
  LibrarySession session,
  CoverRef book,
  Rect from,
) {
  if (MediaQuery.disableAnimationsOf(context)) return;
  if (SeriesPlace.awaited.value != null) return;
  final overlay = Navigator.of(context).overlay;
  if (overlay == null) return;
  SeriesPlace.awaited.value = book.id;
  late final OverlayEntry entry;
  entry = OverlayEntry(
    builder: (_) => _Flight(
      session,
      book,
      from,
      overlay.context,
      landed: () => SeriesPlace.awaited.value = null,
      gone: () => entry.remove(),
    ),
  );
  overlay.insert(entry);
}

class _Flight extends StatefulWidget {
  const _Flight(
    this.session,
    this.book,
    this.from,
    this.within, {
    required this.landed,
    required this.gone,
  });
  final LibrarySession session;
  final CoverRef book;
  final Rect from;
  final BuildContext within;
  final VoidCallback landed, gone;

  @override
  State<_Flight> createState() => _FlightState();
}

class _FlightState extends State<_Flight> with TickerProviderStateMixin {
  static const _patience = Duration(milliseconds: 2500);
  static const _grace = Duration(milliseconds: 120);
  static const _scroll = Duration(milliseconds: 520);
  static const _settled = Interval(.58, 1);
  late final rise = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 260),
  );
  late final trip = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 900),
  );
  late final presence = AnimationController(
    vsync: this,
    value: 1,
    duration: const Duration(milliseconds: 180),
  );
  late final Ticker watch = createTicker(_look);
  BuildContext? spot;
  Rect? target;
  double? rest;
  Duration? listed;
  bool over = false;

  @override
  void initState() {
    super.initState();
    unawaited(watch.start());
    unawaited(rise.forward());
    presence.addStatusListener((status) {
      if (status == AnimationStatus.dismissed) widget.gone();
    });
    trip.addStatusListener((status) {
      if (status == AnimationStatus.completed) _land(home: true);
    });
  }

  void _look(Duration waited) {
    final found = SeriesPlace.find(widget.within, book: widget.book.id);
    if (found == null) {
      if (listed == null && SeriesPlace.shownIn(widget.within)) listed = waited;
      if (waited > _patience || waited - (listed ?? waited) > _grace) _land();
      return;
    }
    watch.stop();
    spot = found;
    rest = _restOf(found);
    unawaited(
      Scrollable.ensureVisible(
        found,
        alignment: .5,
        duration: _scroll,
        curve: Curves.easeInOutCubic,
      ),
    );
    unawaited(trip.forward());
  }

  double? _restOf(BuildContext place) {
    final box = place.findRenderObject();
    final page = Scrollable.maybeOf(place, axis: Axis.vertical)?.position;
    if (box == null || page == null) return null;
    final reveal = RenderAbstractViewport.maybeOf(
      box,
    )?.getOffsetToReveal(box, .5, axis: Axis.vertical);
    return reveal?.offset.clamp(page.minScrollExtent, page.maxScrollExtent);
  }

  double get _toScroll {
    final place = spot, rest = this.rest;
    if (place == null || !place.mounted || rest == null) return 0;
    final page = Scrollable.maybeOf(place, axis: Axis.vertical)?.position;
    if (page == null) return 0;
    return (rest - page.pixels) * (1 - _settled.transform(trip.value));
  }

  void _land({bool home = false}) {
    if (over) return;
    over = true;
    watch.stop();
    widget.landed();
    if (home) return widget.gone();
    unawaited(presence.reverse());
  }

  @override
  void dispose() {
    watch.dispose();
    rise.dispose();
    trip.dispose();
    presence.dispose();
    super.dispose();
  }

  Rect get _goal {
    final now = switch (spot) {
      final place? => SeriesPlace.rectOf(place),
      null => null,
    };
    return target = now?.translate(0, -_toScroll) ?? target ?? widget.from;
  }

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: Material(type: MaterialType.transparency, child: _moving()),
  );

  Widget _moving() => AnimatedBuilder(
    animation: Listenable.merge([rise, trip, presence]),
    builder: (context, _) {
      final from = widget.from, goal = _goal, t = trip.value;
      final way = Curves.easeInOutCubicEmphasized.transform(t);
      final lift =
          Curves.easeOut.transform(rise.value) *
          (1 - Curves.easeInOut.transform(t));
      final center =
          Offset.lerp(from.center, goal.center, way)! +
          Offset(34 * math.sin(math.pi * way), 0);
      final height =
          from.height + (goal.height - from.height) * way + 14 * lift;
      final drawn = widget.book.drawn && way > .5 ? goal.height : height;
      return Stack(
        children: [
          Positioned.fromRect(
            rect: Rect.fromCenter(
              center: center,
              width: height,
              height: height,
            ),
            child: Transform.rotate(
              angle: .05 * lift,
              child: Transform.scale(
                scale:
                    height / drawn * Curves.easeOut.transform(presence.value),
                child: Center(
                  child: SeatedCover(
                    widget.session,
                    widget.book,
                    drawn,
                    widest: drawn * 2 / 3,
                  ),
                ),
              ),
            ),
          ),
        ],
      );
    },
  );
}
