import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';

class EscapeCloses extends StatelessWidget {
  const EscapeCloses({required this.pages, required this.child, super.key});
  final NavigatorState? Function() pages;
  final Widget child;

  void _close() {
    if (pages() case final pages? when pages.canPop()) {
      unawaited(pages.maybePop());
    }
  }

  @override
  Widget build(BuildContext context) => CallbackShortcuts(
    bindings: {
      if (displayOf(context) case final d when d.roomy || d.couch)
        const SingleActivator(LogicalKeyboardKey.escape): _close,
    },
    child: child,
  );
}
