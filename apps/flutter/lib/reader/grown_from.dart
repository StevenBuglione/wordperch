import 'package:material_ui/material_ui.dart';

import '../kit.dart';

class GrownFrom extends StatelessWidget {
  const GrownFrom(this.from, this.shown, {required this.child, super.key});
  final Rect from;
  final Animation<double> shown;
  final Widget child;

  static const _corner = 38.0;
  static const _veil = Interval(.08, .55, curve: Curves.easeOut);

  Rect _frame(Rect full, double t) {
    final wide = Curves.easeOutQuad.transform(t);
    return Rect.fromLTRB(
      from.left + (full.left - from.left) * wide,
      from.top + (full.top - from.top) * t,
      from.right + (full.right - from.right) * wide,
      from.bottom + (full.bottom - from.bottom) * t,
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final full = Offset.zero & box.biggest;
      final start = from.shortestSide / 2;
      return AnimatedBuilder(
        animation: shown,
        child: child,
        builder: (context, page) {
          final t = shown.value.clamp(0.0, 1.0);
          final frame = _frame(full, t), scale = frame.width / full.width;
          final round = start + (_corner - start) * (t * 3).clamp(0, 1);
          final veil = 1 - _veil.transform(t);
          return Stack(
            fit: StackFit.expand,
            children: [
              ColoredBox(color: Colors.black.withValues(alpha: .5 * t)),
              Transform.translate(
                offset: frame.topLeft,
                child: Transform.scale(
                  alignment: Alignment.topLeft,
                  scale: scale,
                  child: ClipRRect(
                    clipBehavior: t == 1 ? Clip.none : Clip.antiAlias,
                    clipper: _Frame(
                      frame.size / scale,
                      t > .9 ? _corner * (1 - t) * 10 : round / scale,
                    ),
                    child: page,
                  ),
                ),
              ),
              Positioned.fromRect(
                rect: frame,
                child: IgnorePointer(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: Tones.of(context).raised.withValues(alpha: veil),
                      borderRadius: BorderRadius.circular(
                        t > .9 ? _corner * (1 - t) * 10 : round,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          );
        },
      );
    },
  );
}

class _Frame extends CustomClipper<RRect> {
  const _Frame(this.size, this.corner);
  final Size size;
  final double corner;

  @override
  RRect getClip(Size _) =>
      RRect.fromRectAndRadius(Offset.zero & size, Radius.circular(corner));

  @override
  bool shouldReclip(_Frame old) => old.size != size || old.corner != corner;
}
