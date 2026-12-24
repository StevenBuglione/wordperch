import 'package:material_ui/material_ui.dart';

import 'tokens.dart';
import 'typography.dart';

class SmallTitle extends StatelessWidget {
  const SmallTitle(this.title, {this.shrinks = false, super.key});
  final String title;
  final bool shrinks;

  Widget get _words => BarTitle(
    text(
      title,
      17,
      weight: FontWeight.w600,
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
      child: shrinks ? FittedBox(fit: BoxFit.scaleDown, child: _words) : _words,
    ),
  );
}
