import 'dart:ui' show SemanticsUpdate, SemanticsUpdateBuilder;

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/steady_semantics.dart';

class SteadyTestBinding extends _ToldBinding with SteadySemantics {
  static final _kept = SteadyTestBinding();

  static SteadyTestBinding ensureInitialized() => _kept;
}

class _ToldBinding extends AutomatedTestWidgetsFlutterBinding {
  final headings = <String, int>{};

  @override
  SemanticsUpdateBuilder createSemanticsUpdateBuilder() =>
      _Told(super.createSemanticsUpdateBuilder(), headings);
}

class _Told implements SemanticsUpdateBuilder {
  _Told(this._sent, this._headings);
  final SemanticsUpdateBuilder _sent;
  final Map<String, int> _headings;

  @override
  SemanticsUpdate build() => _sent.build();

  @override
  dynamic noSuchMethod(Invocation call) {
    final said = call.namedArguments;
    if (call.memberName == #updateNode) {
      _headings[said[#label] as String] = said[#headingLevel] as int;
      return Function.apply(_sent.updateNode, const [], said);
    }
    return Function.apply(_sent.updateCustomAction, const [], said);
  }
}
