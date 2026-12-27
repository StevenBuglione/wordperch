import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'spoken_nodes.dart';

mixin SteadySemantics on RendererBinding {
  int get semanticsFinishedAgain => _owner.finishedAgain;
  late final _owner = _SteadyOwner();
  final _buttons = <int>{};

  @override
  PipelineOwner createRootPipelineOwner() => _owner;

  @override
  SemanticsUpdateBuilder createSemanticsUpdateBuilder() {
    final told = super.createSemanticsUpdateBuilder();
    return SpokenNodes(told, browserButtons: kIsWeb ? _buttons : null);
  }
}

class SteadyBinding extends WidgetsFlutterBinding with SteadySemantics {
  static SteadyBinding? _kept;

  static void ensureInitialized() => _kept ??= SteadyBinding();
}

base class _SteadyOwner extends PipelineOwner {
  _SteadyOwner() : super(onSemanticsUpdate: (_) {});
  int finishedAgain = 0;

  void _start(RenderObject? part) {
    part?.markNeedsSemanticsUpdate();
    part?.visitChildren(_start);
  }

  @override
  void flushSemantics() {
    try {
      super.flushSemantics();
    } on TypeError {
      finishedAgain++;
      visitChildren((view) => _start(view.rootNode));
      super.flushSemantics();
    }
  }
}
