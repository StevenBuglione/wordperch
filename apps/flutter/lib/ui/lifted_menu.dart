import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'glass_menu.dart';
import 'motion.dart';
import 'tones.dart';

Future<T?> showLiftedMenu<T>(
  BuildContext context, {
  required String dismiss,
  required List<GlassMenuItem<T>?> items,
  required Widget lifted,
  double width = 250,
  EdgeInsets room = const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
}) {
  final anchor = context.findRenderObject()! as RenderBox;
  final navigator = Navigator.of(context);
  final overlay = navigator.overlay!.context.findRenderObject()! as RenderBox;
  final tones = Tones.of(context);
  final place = room.inflateRect(
    MatrixUtils.transformRect(
      anchor.getTransformTo(overlay),
      Offset.zero & anchor.size,
    ),
  );
  return showGeneralDialog<T>(
    context: context,
    useRootNavigator: false,
    barrierLabel: dismiss,
    barrierDismissible: true,
    barrierColor: Colors.transparent,
    transitionDuration: motion(context, 340),
    pageBuilder: (context, animation, _) => ToneScope(
      tones,
      child: _Lifted<T>(
        place,
        room,
        animation,
        width: width,
        items: items,
        child: lifted,
      ),
    ),
    transitionBuilder: (_, _, _, child) => child,
  );
}

class _Lifted<T> extends StatelessWidget {
  const _Lifted(
    this.place,
    this.room,
    this.animation, {
    required this.width,
    required this.items,
    required this.child,
  });
  final Rect place;
  final EdgeInsets room;
  final Animation<double> animation;
  final double width;
  final List<GlassMenuItem<T>?> items;
  final Widget child;

  Rect _rest(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final safe = MediaQuery.viewPaddingOf(context);
    final left = math.max(
      10.0,
      math.min(place.left, size.width - 10 - place.width),
    );
    final top = math.max(
      safe.top + 10,
      math.min(place.top, size.height - safe.bottom - 12 - place.height),
    );
    return Rect.fromLTWH(left, top, place.width, place.height);
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final rest = _rest(context);
    final solid = AccessScope.opaque(context);
    return Stack(
      fit: StackFit.expand,
      children: [
        GestureDetector(
          behavior: HitTestBehavior.opaque,
          excludeFromSemantics: true,
          onTap: () {
            if (ModalRoute.isCurrentOf(context) == true) Navigator.pop(context);
          },
          child: AnimatedBuilder(
            animation: animation,
            builder: (_, _) {
              final t = Curves.easeOut.transform(animation.value);
              final dim = ColoredBox(
                color: Colors.black.withValues(
                  alpha: t * (tone == Tones.paper ? .15 : .5),
                ),
              );
              if (solid || t == 0) return dim;
              return BackdropFilter(
                filter: ui.ImageFilter.blur(sigmaX: 9 * t, sigmaY: 9 * t),
                child: dim,
              );
            },
          ),
        ),
        AnimatedBuilder(
          animation: animation,
          child: IgnorePointer(
            child: Material(
              type: MaterialType.transparency,
              child: Padding(padding: room, child: child),
            ),
          ),
          builder: (_, row) {
            final t = curve.transform(animation.value);
            return Positioned.fromRect(
              rect: Rect.lerp(place, rest, t)!,
              child: Transform.scale(
                scale: 1 + .02 * t,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: tone.raised,
                    borderRadius: BorderRadius.circular(20),
                    boxShadow: [
                      BoxShadow(
                        color: Colors.black.withValues(alpha: .28 * t),
                        blurRadius: 34,
                        offset: const Offset(0, 12),
                      ),
                    ],
                  ),
                  child: row,
                ),
              ),
            );
          },
        ),
        GlassMenuPanel(
          rest,
          AlignmentDirectional.topStart,
          width,
          animation,
          (_) => GlassMenuChoices(items, origin: AlignmentDirectional.topStart),
        ),
      ],
    );
  }
}
