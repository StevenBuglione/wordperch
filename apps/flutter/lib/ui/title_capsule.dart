import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'tokens.dart';
import 'typography.dart';

class TitleCapsule extends StatelessWidget {
  const TitleCapsule(this.title, {super.key});
  final String title;

  @override
  Widget build(BuildContext context) => GlassSurface(
    child: SizedBox(
      height: UiSize.iconButton,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: Align(
          widthFactor: 1,
          child: BarTitle(
            text(title, 17, weight: FontWeight.w600, lines: 1, optical: true),
          ),
        ),
      ),
    ),
  );
}

class WholeOrHidden extends SingleChildRenderObjectWidget {
  const WholeOrHidden({required super.child, super.key});

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderWhole();
}

class _RenderWhole extends RenderProxyBox {
  bool _fits = true;

  @override
  void performLayout() {
    final piece = child!;
    final wide = piece.getMaxIntrinsicWidth(constraints.maxHeight);
    _fits = wide <= constraints.maxWidth;
    piece.layout(
      _fits ? constraints.loosen() : BoxConstraints.tight(Size.zero),
      parentUsesSize: true,
    );
    size = constraints.constrain(piece.size);
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    if (_fits) super.paint(context, offset);
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      _fits && super.hitTestChildren(result, position: position);

  @override
  void visitChildrenForSemantics(RenderObjectVisitor visitor) {
    if (_fits) super.visitChildrenForSemantics(visitor);
  }
}
