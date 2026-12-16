import 'package:flutter/widgets.dart';
import '../data/catalog.dart';

/// Reset the complete route stack when setup or sign-in changes identity.
class SessionHost extends InheritedWidget {
  const SessionHost(
    this.reset, {
    this.changeServer,
    required super.child,
    super.key,
  });
  final ValueChanged<ReaderIdentity?> reset;
  final VoidCallback? changeServer;
  static VoidCallback? serverChange(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<SessionHost>()?.changeServer;

  static void finish(BuildContext context, [ReaderIdentity? reader]) {
    final host = context.getInheritedWidgetOfExactType<SessionHost>();
    if (host != null) {
      host.reset(reader);
    } else {
      Navigator.maybePop(context);
    }
  }

  @override
  bool updateShouldNotify(SessionHost oldWidget) =>
      reset != oldWidget.reset || changeServer != oldWidget.changeServer;
}
