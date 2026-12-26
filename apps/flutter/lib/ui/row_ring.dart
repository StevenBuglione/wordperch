import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'tones.dart';

class RowRing extends StatefulWidget {
  const RowRing(this.builder, {this.radius = 18, this.beyond = 0, super.key});
  final Widget Function(ValueChanged<bool> focused) builder;
  final double radius, beyond;

  @override
  State<RowRing> createState() => _RowRingState();
}

class _RowRingState extends State<RowRing> {
  bool _lit = false;

  void _focused(bool on) {
    final lit =
        on &&
        !televisionOf(context) &&
        FocusManager.instance.highlightMode == FocusHighlightMode.traditional;
    if (lit != _lit) setState(() => _lit = lit);
  }

  @override
  Widget build(BuildContext context) => Stack(
    clipBehavior: Clip.none,
    fit: StackFit.passthrough,
    children: [
      widget.builder(_focused),
      if (_lit)
        Positioned.fill(
          left: -widget.beyond,
          right: -widget.beyond,
          child: IgnorePointer(
            child: DecoratedBox(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(widget.radius),
                border: Border.all(color: Tones.of(context).accent, width: 2),
              ),
            ),
          ),
        ),
    ],
  );
}
