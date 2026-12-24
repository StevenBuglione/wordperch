import 'package:material_ui/material_ui.dart';

import 'tokens.dart';
import 'tones.dart';
import 'typography.dart';

class SmallTitle extends StatelessWidget {
  const SmallTitle(this.title, {this.shrinks = false, super.key});
  final String title;
  final bool shrinks;

  Widget _words(BuildContext context) => BarTitle(
    text(
      title,
      17,
      weight: FontWeight.w600,
      color: Tones.of(context).barInk,
      lines: 1,
      optical: true,
      align: TextAlign.center,
    ),
  );

  @override
  Widget build(BuildContext context) => SizedBox(
    height: UiSize.iconButton,
    child: Align(
      widthFactor: 1,
      child: shrinks
          ? FittedBox(fit: BoxFit.scaleDown, child: _words(context))
          : _words(context),
    ),
  );
}
