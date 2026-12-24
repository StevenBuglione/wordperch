import 'reader_link.dart';

final _agentCode = RegExp(r'^[23456789BCDFGHJKMNPQRSTVWXYZ]{8}$');

String? agentCodeFrom(String entry) {
  final typed = entry.toUpperCase().replaceAll(RegExp(r'[\s-]'), '');
  if (_agentCode.hasMatch(typed)) return typed;
  final uri = Uri.tryParse(entry.trim());
  if (uri == null || !uri.hasFragment) return null;
  final route = Uri.tryParse(uri.fragment);
  if (route == null || route.path != '/agent' || route.hasAuthority) {
    return null;
  }
  final code = route.queryParameters['code'];
  return code != null && _agentCode.hasMatch(code) ? code : null;
}

class AgentLink {
  AgentLink(this.kept);
  final PairLink kept;

  bool receive(String page) => kept.receive(agentCodeFrom(page));

  String? take() => kept.take();
}
