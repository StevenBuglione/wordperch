import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../front/group_parts.dart';
import '../front/groups.dart';
import '../front/jackets.dart';
import '../front/library_page.dart';
import '../front/reading_order.dart';
import '../front/series_page.dart';
import 'arrival.dart';
import 'arrival_card.dart';

class SlotJourney extends StatefulWidget {
  const SlotJourney(
    this.arrival,
    this.series,
    this.number, {
    this.stop = 470,
    super.key,
  });
  final Arrival? arrival;
  final FrontSeries series;
  final num number;
  final double stop;

  @override
  State<SlotJourney> createState() => SlotJourneyState();
}

class SlotJourneyState extends State<SlotJourney>
    with TickerProviderStateMixin {
  late final trip = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1700),
  )..addStatusListener(_arrived);
  late final scroll = ScrollController(initialScrollOffset: widget.stop);
  late final room = CurvedAnimation(
    parent: trip,
    curve: const Interval(.54, .88, curve: Curves.easeInOutCubic),
  );
  final _sheet = GlobalKey(), _card = GlobalKey(), _spot = GlobalKey();
  Rect? _from;
  bool landed = false;

  void _arrived(AnimationStatus status) {
    if (status == AnimationStatus.completed) setState(() => landed = true);
  }

  Rect _place(GlobalKey key) {
    final box = key.currentContext!.findRenderObject()! as RenderBox;
    final sheet = _sheet.currentContext!.findRenderObject()! as RenderBox;
    return box.localToGlobal(Offset.zero, ancestor: sheet) & box.size;
  }

  void go() {
    if (_from != null) return;
    setState(() => _from = _place(_card));
    if (MediaQuery.disableAnimationsOf(context)) {
      trip.value = 1;
    } else {
      unawaited(trip.forward());
    }
  }

  @override
  void dispose() {
    room.dispose();
    trip.dispose();
    scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Stack(
    key: _sheet,
    fit: StackFit.expand,
    clipBehavior: Clip.none,
    children: [
      AnimatedBuilder(
        animation: trip,
        child: _library(),
        builder: (context, library) =>
            Visibility.maintain(visible: trip.value < .28, child: library!),
      ),
      if (_from != null) ...[
        AnimatedBuilder(
          animation: trip,
          child: LandingSlot(
            number: widget.number,
            spot: _spot,
            opening: room,
            landed: landed,
            child: FrontSeriesPage(widget.series, scroll: scroll),
          ),
          builder: (context, page) =>
              Visibility.maintain(visible: trip.value >= .28, child: page!),
        ),
        if (!landed) ...[
          _veil(),
          AnimatedBuilder(animation: trip, builder: (_, _) => _flight()),
        ],
      ],
    ],
  );

  Widget _library() => FrontLibrary(
    add: () {},
    above: AnimatedSize(
      duration: motion(context, 420),
      curve: Curves.easeOutCubic,
      alignment: Alignment.topCenter,
      child: switch (widget.arrival) {
        final now? => Padding(
          padding: const EdgeInsets.only(top: 10, bottom: 12),
          child: ArrivalCard(
            now,
            open: go,
            coverKey: _card,
            coverShown: _from == null,
          ),
        ),
        null => const SizedBox(width: double.infinity),
      },
    ),
  );

  Widget _veil() => IgnorePointer(
    child: AnimatedBuilder(
      animation: trip,
      child: ReachTop(
        (context, _) =>
            GroupWash(widget.series.next?.book, child: const SizedBox.expand()),
        fades: false,
      ),
      builder: (context, wash) {
        final t = trip.value;
        final seen = t < .28 ? t / .28 : 1 - (t - .5) / .2;
        return Opacity(opacity: seen.clamp(0, 1), child: wash);
      },
    ),
  );

  Widget _flight() {
    final from = _from!;
    final spot = _spot.currentContext == null ? from : _place(_spot);
    final t = trip.value;
    final way = Curves.easeInOutCubicEmphasized.transform(
      const Interval(.06, .98).transform(t),
    );
    final lift = math.sin(math.pi * const Interval(0, .8).transform(t));
    final center =
        Offset.lerp(from.center, spot.center, way)! +
        Offset(34 * math.sin(math.pi * way), 0);
    final height = from.height + (84 - from.height) * way + 26 * lift;
    final book = widget.arrival!.book!;
    final size = SeatedCover.measure(
      JacketScope.face(context, book),
      height,
      height * 2 / 3,
    );
    return Positioned(
      left: center.dx - size.width / 2,
      top: center.dy - size.height / 2,
      child: Transform.rotate(
        angle: .07 * lift,
        child: SeatedCover(book, height, widest: height * 2 / 3),
      ),
    );
  }
}
