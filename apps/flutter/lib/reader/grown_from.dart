import 'package:material_ui/material_ui.dart';

import '../ui/faded_picture.dart';

class Growth {
  const Growth({required this.from, required this.into});
  final Rect from, into;
}

class GrownFrom extends StatefulWidget {
  const GrownFrom(this.growth, this.shown, {required this.child, super.key});
  final Growth growth;
  final Animation<double> shown;
  final Widget child;

  @override
  State<GrownFrom> createState() => _GrownFromState();
}

class _GrownFromState extends State<GrownFrom> {
  static const _corner = 38.0, _solid = .22;
  bool _arrived = false;

  @override
  void initState() {
    super.initState();
    widget.shown.addStatusListener(_moved);
  }

  @override
  void didUpdateWidget(GrownFrom old) {
    super.didUpdateWidget(old);
    if (old.shown == widget.shown) return;
    old.shown.removeStatusListener(_moved);
    widget.shown.addStatusListener(_moved);
  }

  @override
  void dispose() {
    widget.shown.removeStatusListener(_moved);
    super.dispose();
  }

  void _moved(AnimationStatus status) {
    if (status.isCompleted) _arrived = true;
  }

  Rect _frame(Rect small, Rect full, double t) {
    final wide = Curves.easeOutQuad.transform(t);
    return Rect.fromLTRB(
      small.left + (full.left - small.left) * wide,
      small.top + (full.top - small.top) * t,
      small.right + (full.right - small.right) * wide,
      small.bottom + (full.bottom - small.bottom) * t,
    );
  }

  double _round(Rect small, double t) {
    if (t > .9) return _corner * (1 - t) * 10;
    final start = small.shortestSide / 2;
    return start + (_corner - start) * (t * 3).clamp(0, 1);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final full = Offset.zero & box.biggest;
      return AnimatedBuilder(
        animation: widget.shown,
        child: widget.child,
        builder: (context, page) {
          final t = widget.shown.value.clamp(0.0, 1.0);
          final small = _arrived ? widget.growth.into : widget.growth.from;
          final frame = _frame(small, full, t);
          final scale = frame.width / full.width;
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
                      _round(small, t) / scale,
                    ),
                    child: FadedPicture((t / _solid).clamp(0, 1), child: page!),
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
