import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class SaidAfresh extends SingleChildRenderObjectWidget {
  const SaidAfresh({super.child, super.key});

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderSaidAfresh();
}

class _RenderSaidAfresh extends RenderProxyBox {
  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    clearSemantics();
    markNeedsSemanticsUpdate();
  }
}
