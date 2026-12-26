import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/adaptive.dart';

class LineReach extends StatefulWidget {
  const LineReach({required this.write, required this.child, super.key});
  final VoidCallback? write;
  final Widget child;

  @override
  State<LineReach> createState() => _LineReachState();
}

class _LineReachState extends State<LineReach> {
  bool _lit = false;

  Object? _write(Intent _) {
    widget.write?.call();
    return null;
  }

  @override
  Widget build(BuildContext context) => FocusableActionDetector(
    enabled: widget.write != null && !displayOf(context).couch,
    onShowFocusHighlight: (lit) => setState(() => _lit = lit),
    actions: {
      ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: _write),
      ButtonActivateIntent: CallbackAction<ButtonActivateIntent>(
        onInvoke: _write,
      ),
    },
    child: DecoratedBox(
      position: DecorationPosition.foreground,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(UiCorner.card),
        border: _lit && widget.write != null
            ? Border.all(
                color: Tones.of(context).accent,
                width: AccessScope.of(context)?.boldRing == true ? 4 : 2,
              )
            : null,
      ),
      child: widget.child,
    ),
  );
}
