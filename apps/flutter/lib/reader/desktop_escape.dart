import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class DesktopEscape extends StatelessWidget {
  const DesktopEscape({required this.dismiss, required this.child, super.key});

  final VoidCallback? dismiss;
  final Widget child;

  @override
  Widget build(BuildContext context) => CallbackShortcuts(
    bindings: {const SingleActivator(LogicalKeyboardKey.escape): ?dismiss},
    child: FocusScope(autofocus: true, child: child),
  );
}
