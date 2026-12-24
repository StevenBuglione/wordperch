import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../reading_session.dart';

class GivesWay extends StatelessWidget {
  const GivesWay(this.r, {required this.child, super.key});
  final ReadingSession r;
  final Widget child;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r.openOver,
    builder: (context, child) {
      final covered = r.openOver.crowds;
      return IgnorePointer(
        ignoring: covered,
        child: AnimatedOpacity(
          opacity: covered ? .25 : 1,
          duration: motion(context, 200),
          curve: Curves.easeOut,
          child: child,
        ),
      );
    },
    child: child,
  );
}
