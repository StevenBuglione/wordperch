import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class StandsAbove extends SingleChildRenderObjectWidget {
  const StandsAbove({required Widget super.child, super.key});

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderStandsAbove();
}

class _RenderStandsAbove extends RenderProxyBox {}

abstract final class FreeSpot {
  static const _air = 12.0, _backdrop = .5;

  static Offset? find(
    BuildContext context,
    Size hint, {
    required Rect lit,
    required EdgeInsets safe,
  }) {
    final page = ModalRoute.of(context)?.subtreeContext?.findRenderObject();
    final screen = Overlay.of(context).context.findRenderObject();
    if (page == null || screen is! RenderBox) return null;
    final room = safe.deflateRect(Offset.zero & screen.size);
    final taken = [lit, ..._taken(page, screen), ..._above(screen)];
    final right = room.right - hint.width;
    for (final at in [
      Offset((screen.size.width - hint.width) / 2, lit.bottom + _air * 2),
      Offset(right, lit.top - _air - hint.height),
      Offset(right, room.top),
      Offset(right, room.bottom - hint.height),
      Offset((screen.size.width - hint.width) / 2, room.top),
    ]) {
      final spot = at & hint;
      final inside =
          spot.left >= room.left - .5 &&
          spot.top >= room.top - .5 &&
          spot.right <= room.right + .5 &&
          spot.bottom <= room.bottom + .5;
      if (inside && !taken.any(spot.inflate(_air).overlaps)) return at;
    }
    return null;
  }

  static Iterable<Rect> _above(RenderBox screen) {
    final found = <Rect>[];
    void visit(RenderObject part) {
      if (part is RenderOffstage && part.offstage) return;
      if (part is _RenderStandsAbove && part.hasSize) {
        found.add(
          MatrixUtils.transformRect(
            part.getTransformTo(screen),
            Offset.zero & part.size,
          ),
        );
        return;
      }
      part.visitChildren(visit);
    }

    visit(screen);
    return found;
  }

  static Iterable<Rect> _taken(RenderObject page, RenderBox screen) {
    final all = Offset.zero & screen.size, found = <Rect>[];
    void add(RenderObject part, Rect inner) {
      final at = MatrixUtils.transformRect(part.getTransformTo(screen), inner);
      final seen = at.intersect(all);
      if (seen.width <= 0 || seen.height <= 0) return;
      if (seen.width * seen.height > all.width * all.height * _backdrop) return;
      found.add(seen);
    }

    void visit(RenderObject part) {
      if (part is RenderOffstage && part.offstage) return;
      switch (part) {
        case RenderParagraph(:final text):
          final length = text.toPlainText().length;
          final lines = part.getBoxesForSelection(
            TextSelection(baseOffset: 0, extentOffset: length),
          );
          for (final line in lines) {
            add(part, line.toRect());
          }
        case RenderImage(:final size) ||
            RenderDecoratedBox(:final size) ||
            RenderCustomPaint(:final size):
          add(part, Offset.zero & size);
        case _:
      }
      part.visitChildren(visit);
    }

    visit(page);
    return found;
  }
}
