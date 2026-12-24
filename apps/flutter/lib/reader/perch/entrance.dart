import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../ui/typography.dart';
import 'director.dart';
import 'pace.dart';
import 'palette.dart';
import 'shapes.dart';

class PerchEntrance extends StatefulWidget {
  const PerchEntrance(
    this.director, {
    required this.from,
    required this.until,
    required this.child,
    this.rise = 0,
    this.shakes = false,
    super.key,
  });
  final PerchDirector director;
  final double from, until, rise;
  final bool shakes;
  final Widget child;
  @override
  State<PerchEntrance> createState() => _PerchEntranceState();
}

class _PerchEntranceState extends State<PerchEntrance> {
  late Widget settled = _at(1, 0);

  @override
  void didUpdateWidget(PerchEntrance old) {
    super.didUpdateWidget(old);
    settled = _at(1, 0);
  }

  Widget _at(double shown, double across) => Opacity(
    opacity: shown,
    alwaysIncludeSemantics: true,
    child: Transform.translate(
      offset: Offset(across, (1 - shown) * widget.rise),
      child: widget.child,
    ),
  );

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.director,
    builder: (context, _) {
      final director = widget.director, t = director.words;
      final since = director.clock - director.wrongAt;
      final shake = widget.shakes && since < .6
          ? math.sin(since * 32) * 9 * math.exp(-since * 6)
          : 0.0;
      final shown = out(seg(t, widget.from, widget.until));
      return shown >= 1 && shake == 0 ? settled : _at(shown, shake);
    },
  );
}

class PerchName extends StatefulWidget {
  const PerchName(this.director, this.palette, {super.key});
  final PerchDirector director;
  final PerchPalette palette;
  @override
  State<PerchName> createState() => _PerchNameState();
}

class _PerchNameState extends State<PerchName> {
  static const word = 'WordPerch';
  late Widget settled = _at(openingEnd);

  @override
  void didUpdateWidget(PerchName old) {
    super.didUpdateWidget(old);
    settled = _at(openingEnd);
  }

  Widget _letter(int i, double t) {
    final there = out(seg(t, 1.85 + i * .055, 2.5 + i * .055));
    final cooled = seg(t, 2.3 + i * .05, 2.95 + i * .05);
    return Opacity(
      opacity: there,
      child: Transform.translate(
        offset: Offset(0, (1 - there) * -34),
        child: Transform.rotate(
          angle: (1 - there) * (i.isOdd ? 14 : -14) * math.pi / 180,
          child: Transform.scale(
            scale: mix(.7, 1, there),
            child: Text(
              word[i],
              style: type(
                38,
                weight: FontWeight.w700,
                tracking: -1.2,
                height: 1.1,
                color: Color.lerp(
                  widget.palette.warm,
                  widget.palette.ink,
                  cooled,
                )!,
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _at(double t) => FittedBox(
    fit: BoxFit.scaleDown,
    child: Row(
      mainAxisSize: MainAxisSize.min,
      textDirection: TextDirection.ltr,
      children: [for (var i = 0; i < word.length; i++) _letter(i, t)],
    ),
  );

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: ListenableBuilder(
      listenable: widget.director,
      builder: (context, _) =>
          widget.director.finished ? settled : _at(widget.director.words),
    ),
  );
}
