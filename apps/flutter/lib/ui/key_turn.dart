import 'package:flutter/widgets.dart';

class KeyTurns extends StatelessWidget {
  const KeyTurns({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      FocusTraversalGroup(policy: OrderedTraversalPolicy(), child: child);
}

class KeyTurn extends StatelessWidget {
  const KeyTurn(this.turn, {required this.child, super.key});
  final double turn;
  final Widget child;

  @override
  Widget build(BuildContext context) => FocusTraversalOrder(
    order: NumericFocusOrder(turn),
    child: FocusTraversalGroup(child: child),
  );
}
