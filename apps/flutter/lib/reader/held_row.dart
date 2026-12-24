import 'package:material_ui/material_ui.dart';

import 'held_shape.dart';

class HeldRow extends StatelessWidget {
  const HeldRow(
    this.row, {
    required this.motion,
    required this.open,
    required this.place,
    super.key,
  });
  final Widget row;
  final Listenable motion;
  final Animation<double> open;
  final Rect Function(Size card) place;

  @override
  Widget build(BuildContext context) => Positioned.fill(
    child: IgnorePointer(
      child: ExcludeSemantics(
        child: ExcludeFocus(
          child: HeroMode(
            enabled: false,
            child: CustomSingleChildLayout(
              delegate: HeldPlaced(motion, place),
              child: AnimatedBuilder(
                animation: open,
                child: row,
                builder: (_, row) => Opacity(
                  opacity: 1 - (open.value / .3).clamp(0.0, 1.0),
                  child: row,
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
