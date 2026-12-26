import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'tones.dart';

class RowRing extends StatefulWidget {
  const RowRing(this.builder, {super.key});
  final Widget Function(ValueChanged<bool> focused) builder;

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
  Widget build(BuildContext context) => DecoratedBox(
    position: DecorationPosition.foreground,
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(18),
      border: _lit
          ? Border.all(color: Tones.of(context).accent, width: 2)
          : null,
    ),
    child: widget.builder(_focused),
  );
}
