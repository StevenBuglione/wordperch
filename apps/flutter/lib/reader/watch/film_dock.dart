import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../bar_lift.dart';
import '../held_bar.dart';
import '../portrait_dock.dart';
import 'film_seat.dart';
import 'held_film.dart';

class FilmDock extends StatelessWidget {
  const FilmDock(
    this.seats,
    this.held, {
    required this.spoken,
    required this.open,
    required this.picture,
    required this.ends,
    this.collapse = 0,
    super.key,
  });
  final FilmSeats seats;
  final HeldFilm held;
  final String spoken;
  final VoidCallback open;
  final Widget Function(Size size) picture;
  final List<Widget> ends;
  final double collapse;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final portrait = d.mobile && !d.short;
    final height = d.mobile ? PortraitDock.height : 62.0;
    final seat = FilmFrame.tall(
      d.mobile ? PortraitDock.seat.height : height - 14,
    );
    Widget row({VoidCallback? choices, bool shown = true}) =>
        MediaQuery.withClampedTextScaling(
          maxScaleFactor: 1.35,
          child: SizedBox(
            height: height,
            child: Row(
              children: [
                Expanded(
                  child: Press(
                    spoken,
                    open,
                    Padding(
                      padding: const EdgeInsetsDirectional.only(start: 12),
                      child: Row(
                        spacing: 10 - 2 * collapse,
                        children: [
                          if (shown)
                            FilmSeat(seats, seat, child: picture(seat))
                          else
                            SizedBox.fromSize(size: seat),
                          Expanded(
                            child: _Words(
                              held.title,
                              held.line,
                              17 - 2 * collapse,
                            ),
                          ),
                        ],
                      ),
                    ),
                    grow: false,
                    held: choices,
                  ),
                ),
                ...ends,
                gap(5 * (1 - collapse)),
              ],
            ),
          ),
        );

    if (portrait) {
      return HeldBar(
        held,
        inset: 12,
        row: row(shown: false),
        bar: (choices) => BarLift(
          expand: open,
          child: GlassSurface.dock(child: row(choices: choices)),
        ),
        lifted: null,
        open: (_) => open(),
        choose: (_) {},
      );
    }
    return Builder(
      builder: (bar) => BarLift(
        expand: open,
        child: GlassSurface(
          child: row(choices: () => unawaited(held.menu(bar))),
        ),
      ),
    );
  }
}

class _Words extends StatelessWidget {
  const _Words(this.name, this.line, this.size);
  final String name, line;
  final double size;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Flexible(
        child: text(
          name,
          size,
          weight: FontWeight.w600,
          lines: 1,
          height: 1.15,
          tracking: -.32,
        ),
      ),
      if (line.isNotEmpty && MediaQuery.textScalerOf(context).scale(1) < 1.35)
        Flexible(
          child: text(
            line,
            14,
            lines: 1,
            height: 1.16,
            color: GlassSurface.quiet(context, Tones.of(context).coverCaption),
            phone: PhoneText.note,
          ),
        ),
    ],
  );
}
