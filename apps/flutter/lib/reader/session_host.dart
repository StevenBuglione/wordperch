import 'package:flutter/widgets.dart';

import '../data/catalog.dart';
import '../data/tv_people.dart';

typedef ServerChange = void Function({bool unreached});

class SessionHost extends InheritedWidget {
  const SessionHost(
    this.reset, {
    this.changeServer,
    this.people,
    required super.child,
    super.key,
  });
  final ValueChanged<ReaderIdentity?> reset;
  final ServerChange? changeServer;
  final TvPeople? people;
  static TvPeople? peopleOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<SessionHost>()?.people;
  static ServerChange? serverChange(BuildContext context) =>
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
      reset != oldWidget.reset ||
      changeServer != oldWidget.changeServer ||
      people != oldWidget.people;
}
