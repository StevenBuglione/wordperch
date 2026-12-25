import 'owner_place.dart';
import 'server_care.dart';

sealed class ServerMatter {
  const ServerMatter();
  String get id;
}

class AlertMatter extends ServerMatter {
  const AlertMatter(this.alert);
  final ServerAlert alert;
  @override
  String get id => alert.id;
}

class NeedMatter extends ServerMatter {
  const NeedMatter(this.need);
  final ServerNeed need;
  @override
  String get id => need.name;
}

List<ServerMatter> serverMatters(
  List<ServerAlert> alerts,
  List<ServerNeed> needs,
) => [
  for (final alert in alerts)
    if (!alert.calm) AlertMatter(alert),
  for (final need in needs) NeedMatter(need),
  for (final alert in alerts)
    if (alert.calm) AlertMatter(alert),
];
