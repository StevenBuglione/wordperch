import 'dart:async';
import 'dart:math' as math;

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
    builder: (_) => _Flight(session, book, from, overlay.context, () {
      SeriesPlace.awaited.value = null;
      entry.remove();
    }),
  );
  overlay.insert(entry);
}

class _Flight extends StatefulWidget {
  const _Flight(this.session, this.book, this.from, this.within, this.landed);
  final LibrarySession session;
  final CoverRef book;
  final Rect from;
  final BuildContext within;
  final VoidCallback landed;

  @override
  State<_Flight> createState() => _FlightState();
}

class _FlightState extends State<_Flight> with TickerProviderStateMixin {
  static const _patience = Duration(milliseconds: 2500);
  late final rise = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 260),
  );
  late final trip = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 900),
  );
  late final Ticker watch = createTicker(_look);
  BuildContext? spot;
  Rect? target;
  bool over = false;

  @override
  void initState() {
    super.initState();
    unawaited(watch.start());
    trip.addStatusListener((status) {
      if (status == AnimationStatus.completed) _land();
    });
  }

  void _look(Duration waited) {
    final found = SeriesPlace.find(widget.within, book: widget.book.id);
    if (found == null) {
      if (waited > _patience) _land();
      return;
    }
    watch.stop();
    setState(() => spot = found);
    unawaited(rise.forward());
    unawaited(
      Scrollable.ensureVisible(
        found,
        alignment: .5,
        duration: const Duration(milliseconds: 520),
        curve: Curves.easeInOutCubic,
      ),
    );
    unawaited(trip.forward());
  }

  void _land() {
    if (over) return;
    over = true;
    watch.stop();
    WidgetsBinding.instance.addPostFrameCallback((_) => widget.landed());
    WidgetsBinding.instance.scheduleFrame();
  }

  @override
  void dispose() {
    watch.dispose();
    rise.dispose();
    trip.dispose();
    super.dispose();
  }

  Rect get _goal {
    final now = switch (spot) {
      final place? => SeriesPlace.rectOf(place),
      null => null,
    };
    return target = now ?? target ?? widget.from;
  }

  @override
  Widget build(BuildContext context) => spot == null
      ? const SizedBox.shrink()
      : IgnorePointer(
          child: Material(type: MaterialType.transparency, child: _moving()),
        );

  Widget _moving() => AnimatedBuilder(
    animation: Listenable.merge([rise, trip]),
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
              child: Center(
                child: SeatedCover(
                  widget.session,
                  widget.book,
                  height,
                  widest: height * 2 / 3,
                ),
              ),
            ),
          ),
        ],
      );
    },
  );
}
