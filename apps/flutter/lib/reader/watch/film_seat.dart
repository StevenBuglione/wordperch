import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../../data/films.dart';
import 'film_face.dart';
import 'film_run.dart';
import 'picture.dart';

abstract final class FilmFrame {
  static const shape = 16 / 9;
  static const corner = .11;
  static const drawn = 100.0;
  static Size tall(double height) => Size(height * shape, height);
}

class FilmSeats {
  bool single = kIsWeb;
  final _taken = <_FilmSeatState>[];
  final aloft = ValueNotifier(false);
  bool _closed = false;

  Rect? get place {
    for (final seat in _taken.reversed) {
      if (seat.place case final place?) return place;
    }
    return null;
  }

  void fly({required bool aloft}) {
    if (!_closed) this.aloft.value = aloft;
  }

  void dispose() {
    _closed = true;
    aloft.dispose();
  }
}

class FilmSeat extends StatefulWidget {
  const FilmSeat(this.seats, this.size, {required this.child, super.key});
  final FilmSeats seats;
  final Size size;
  final Widget child;

  @override
  State<FilmSeat> createState() => _FilmSeatState();
}

class _FilmSeatState extends State<FilmSeat> {
  @override
  void initState() {
    super.initState();
    widget.seats._taken.add(this);
  }

  @override
  void dispose() {
    widget.seats._taken.remove(this);
    super.dispose();
  }

  Rect? get place {
    if (!TickerMode.getValuesNotifier(context).value.enabled) return null;
    return switch (context.findRenderObject()) {
      final RenderBox box when box.attached && box.hasSize =>
        MatrixUtils.transformRect(
          box.getTransformTo(null),
          Offset.zero & box.size,
        ),
      _ => null,
    };
  }

  @override
  Widget build(BuildContext context) => SizedBox.fromSize(
    size: widget.size,
    child: ValueListenableBuilder(
      valueListenable: widget.seats.aloft,
      builder: (_, aloft, child) =>
          Visibility.maintain(visible: !aloft, child: child!),
      child: widget.child,
    ),
  );
}

class FilmStill extends StatelessWidget {
  const FilmStill(this.films, this.card, this.size, {super.key});
  final Films films;
  final VideoCard card;
  final Size size;

  @override
  Widget build(BuildContext context) => SizedBox.fromSize(
    size: size,
    child: ClipRRect(
      borderRadius: BorderRadius.circular(size.height * FilmFrame.corner),
      child: ColoredBox(
        color: const Color(0xff1c1c1e),
        child: FilmPicture.wide(films, card, width: FilmFrame.drawn),
      ),
    ),
  );
}

class FilmLive extends StatelessWidget {
  const FilmLive(
    this.run,
    this.card,
    this.size, {
    this.held = false,
    super.key,
  });
  final FilmRun run;
  final VideoCard card;
  final Size size;
  final bool held;

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      FilmStill(run.session.films, card, size),
      if (!held || !run.hands.single)
        SizedBox.fromSize(
          size: size,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(size.height * FilmFrame.corner),
            child: IgnorePointer(
              child: FilmFace.seat(run.watching.player, run.hands),
            ),
          ),
        ),
    ],
  );
}
