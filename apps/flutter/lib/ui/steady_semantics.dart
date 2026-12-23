import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

mixin SteadySemantics on RendererBinding {
  int get semanticsFinishedAgain => _owner.finishedAgain;
  late final _owner = _SteadyOwner();

  @override
  PipelineOwner createRootPipelineOwner() => _owner;
}

class SteadyBinding extends WidgetsFlutterBinding with SteadySemantics {
  static SteadyBinding? _kept;

  static void ensureInitialized() => _kept ??= SteadyBinding();
}

base class _SteadyOwner extends PipelineOwner {
  _SteadyOwner() : super(onSemanticsUpdate: (_) {});
  int finishedAgain = 0;

  @override
  void flushSemantics() {
    try {
      super.flushSemantics();
    } on TypeError {
      finishedAgain++;
      visitChildren((view) => view.rootNode?.markNeedsSemanticsUpdate());
      super.flushSemantics();
    }
  }
}
