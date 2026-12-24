import 'package:flutter/foundation.dart';

import '../ui/glass_ink.dart';

@immutable
class WarmStep {
  const WarmStep(this.name, this.run);
  final String name;
  final Future<bool> Function() run;
}

const warmUpSteps = [WarmStep('menu', _menu)];

Future<bool> _menu() async =>
    await dropInk.makeReady(within: const Duration(milliseconds: 24)) == 0;
