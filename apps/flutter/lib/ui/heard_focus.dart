import 'package:flutter/widgets.dart';

class HeardFocus extends StatefulWidget {
  const HeardFocus({required this.child, super.key});
  final Widget child;

  @override
  State<HeardFocus> createState() => _HeardFocusState();
}

class _HeardFocusState extends State<HeardFocus> {
  final _around = FocusNode(
    debugLabel: 'HeardFocus',
    canRequestFocus: false,
    skipTraversal: true,
  );
  bool _within = false;

  @override
  void dispose() {
    _around.dispose();
    super.dispose();
  }

  void _enter() {
    if (_within) return;
    _around.traversalDescendants.firstOrNull?.requestFocus();
  }

  @override
  Widget build(BuildContext context) => Semantics(
    focusable: true,
    focused: _within,
    onFocus: _enter,
    child: ExcludeSemantics(
      child: Focus(
        focusNode: _around,
        includeSemantics: false,
        onFocusChange: (on) => setState(() => _within = on),
        child: widget.child,
      ),
    ),
  );
}
