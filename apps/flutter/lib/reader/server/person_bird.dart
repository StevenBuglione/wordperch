import 'package:flutter/widgets.dart';

import '../perch/look.dart';
import '../perch/shapes.dart';
import 'ledge.dart';

class PersonBird extends StatelessWidget {
  const PersonBird(this.index, {this.side = 36, this.away = false, super.key});
  final int index;
  final double side;
  final bool away;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: CustomPaint(
      size: Size.square(side),
      painter: _PersonPainter(
        index,
        dark: perchPalette(context).dark,
        away: away,
      ),
    ),
  );
}

class _PersonPainter extends CustomPainter {
  const _PersonPainter(this.index, {required this.dark, required this.away});
  final int index;
  final bool dark, away;

  @override
  void paint(Canvas canvas, Size size) {
    final color = away ? const Color(0xff8e8e93) : feather(index, dark: dark);
    canvas
      ..drawCircle(
        size.center(Offset.zero),
        size.width / 2,
        Paint()..color = color.withValues(alpha: dark ? .24 : .17),
      )
      ..save()
      ..translate(size.width / 2, size.height / 2)
      ..scale(size.width * .05 / 36)
      ..translate(-530, -512)
      ..drawPath(birdShape, Paint()..color = color)
      ..restore();
  }

  @override
  bool shouldRepaint(_PersonPainter old) =>
      old.index != index || old.dark != dark || old.away != away;
}
