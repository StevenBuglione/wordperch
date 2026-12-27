import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/spoken_barrier.dart';
import '../i18n/language.dart';

Future<T?> showCouchSide<T>(
  BuildContext context,
  Widget panel, {
  double width = 760,
}) => showSpokenPanel<T>(
  context: context,
  barrierColor: Colors.transparent,
  barrierLabel: context.words.commonClose,
  transitionDuration: motion(context, 260),
  transitionBuilder: (context, shown, _, child) {
    final eased = shown.drive(CurveTween(curve: curve));
    return FadeTransition(
      opacity: eased,
      child: SlideTransition(
        position: eased.drive(
          Tween(begin: const Offset(.06, 0), end: Offset.zero),
        ),
        child: child,
      ),
    );
  },
  pageBuilder: (context, _, _) {
    final canvas = Tones.of(context).canvas;
    final edge = MediaQuery.viewPaddingOf(context).right;
    return Align(
      alignment: AlignmentDirectional.centerEnd,
      child: SizedBox(
        width: width + edge + _shade,
        height: double.infinity,
        child: DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: AlignmentDirectional.centerStart,
              end: AlignmentDirectional.centerEnd,
              colors: [canvas.withValues(alpha: 0), canvas],
              stops: [0, _shade / (width + edge + _shade)],
            ),
          ),
          child: Material(
            type: MaterialType.transparency,
            child: Padding(
              padding: EdgeInsetsDirectional.only(start: _shade, end: edge),
              child: panel,
            ),
          ),
        ),
      ),
    );
  },
);

const _shade = 260.0;
