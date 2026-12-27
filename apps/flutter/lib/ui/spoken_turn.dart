import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';

class SpokenTurn extends StatelessWidget {
  const SpokenTurn(this.turn, {required this.child, super.key});
  final double turn;
  final Widget child;

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    explicitChildNodes: true,
    sortKey: OrdinalSortKey(turn),
    child: child,
  );
}
