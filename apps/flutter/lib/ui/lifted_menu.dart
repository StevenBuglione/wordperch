import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'glass_menu.dart';
import 'growing_menu.dart';
import 'menu_look.dart';
import 'motion.dart';
import 'page_blur.dart';
import 'tokens.dart';
import 'tones.dart';

Future<T?> showLiftedMenu<T>(
  BuildContext context, {
  required String dismiss,
  required List<GlassMenuItem<T>?> items,
  required Widget lifted,
  double width = 250,
  Color? ground,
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
  return openMenu<T>(
    context,
    dismiss: dismiss,
    grows: true,
    barrier: Colors.transparent,
    page: (context, animation, _) => ToneScope(
      tones,
      child: _Lifted<T>(
        place,
        room,
        animation,
        width: width,
        items: items,
        ground: ground ?? tones.raised,
        child: lifted,
      ),
    ),
  );
}

class _Lifted<T> extends StatelessWidget {
  const _Lifted(
    this.place,
    this.room,
    this.animation, {
    required this.width,
    required this.items,
    required this.ground,
    required this.child,
  });
  final Rect place;
  final EdgeInsets room;
  final Animation<double> animation;
  final double width;
  final Color ground;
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
              return PageBlur(
                9 * t,
                child: ColoredBox(
                  color: Colors.black.withValues(
                    alpha: t * (tone == Tones.paper ? .15 : .5),
                  ),
                ),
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
                    color: ground,
                    borderRadius: BorderRadius.circular(UiCorner.lifted),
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
          displayOf(context).mobile ? MenuLook.widthOf(context) : width,
          animation,
          (_) => GlassMenuChoices(items, origin: AlignmentDirectional.topStart),
        ),
      ],
    );
  }
}
