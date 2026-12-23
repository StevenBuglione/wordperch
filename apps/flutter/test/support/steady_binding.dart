import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/steady_semantics.dart';

class SteadyTestBinding extends AutomatedTestWidgetsFlutterBinding
    with SteadySemantics {
  static final _kept = SteadyTestBinding();

  static SteadyTestBinding ensureInitialized() => _kept;
}
