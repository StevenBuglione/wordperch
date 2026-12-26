import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/couch/glass.dart';
import '../reading_session.dart';

Future<T?> showCornerCard<T>(
  BuildContext context,
  ReadingSession r,
  Widget card,
) async {
  final over = r.openOver;
  over.asking.value = true;
  try {
    return await openCornerCard<T>(
      context,
      card,
      dims: !r.focus && !r.listening,
    );
  } finally {
    if (!r.closed) over.asking.value = false;
  }
}

Future<T?> openCornerCard<T>(
  BuildContext context,
  Widget card, {
  required bool dims,
}) => showGeneralDialog<T>(
  context: context,
  barrierColor: Color(dims ? 0x66000000 : 0x00000000),
  transitionDuration: motion(context, 300),
  pageBuilder: (context, _, _) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: card,
  ),
  transitionBuilder: (context, animation, _, child) => FadeTransition(
    opacity: animation,
    child: SlideTransition(
      position: Tween(
        begin: const Offset(0, -.03),
        end: Offset.zero,
      ).chain(CurveTween(curve: Curves.easeOutCubic)).animate(animation),
      child: child,
    ),
  ),
);

class CornerCard extends StatelessWidget {
  const CornerCard({required this.child, super.key});
  final Widget child;

  static const width = 544.0;

  @override
  Widget build(BuildContext context) => Align(
    alignment: Alignment.topRight,
    child: Padding(
      padding: const EdgeInsets.only(top: 48, right: 56),
      child: SizedBox(
        width: width,
        child: CouchGlass(
          radius: 44,
          child: Material(
            type: MaterialType.transparency,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(30, 28, 30, 30),
              child: child,
            ),
          ),
        ),
      ),
    ),
  );
}
