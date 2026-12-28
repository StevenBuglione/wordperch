import 'package:flutter/widgets.dart';

import 'adaptive.dart';

class ButtonWidth extends StatelessWidget {
  const ButtonWidth(this.child, {super.key});
  static const most = 410.0;
  final Widget child;

  @override
  Widget build(BuildContext context) => displayOf(context).roomy
      ? Center(
          heightFactor: 1,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: most),
            child: SizedBox(width: double.infinity, child: child),
          ),
        )
      : child;
}
