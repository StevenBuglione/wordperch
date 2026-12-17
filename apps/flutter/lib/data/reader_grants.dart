import 'api.dart';
import 'api/models.g.dart' show AgentTokenChange, ReaderPluginChange;
import 'discovery.dart' show items;

enum ReaderGrant {
  app(
    'password',
    'opds/',
    Operation.readingAppsList,
    Operation.readingAppCreate,
    Operation.readingAppRevoke,
  ),
  agent(
    'token',
    'mcp',
    Operation.agentTokensList,
    Operation.agentTokenCreate,
    Operation.agentTokenRevoke,
  ),
  script(
    'key',
    'api/v2',
    Operation.apiKeysList,
    Operation.apiKeyCreate,
    Operation.apiKeyRevoke,
  );

  const ReaderGrant(
    this.field,
    this.endpoint,
    this.list,
    this.create,
    this.revoke,
  );
  final String field, endpoint;
  final Operation list, create, revoke;
}

class GrantSummary {
  GrantSummary(this.kind, Json json)
    : entries = items(json, '${kind.field}s'),
      libraries = {
        for (final l in items(json, 'libraries'))
          l['id'] as String: l['name'] as String,
      };
  final ReaderGrant kind;
  final List<Json> entries;
  final Map<String, String> libraries;
  static bool live(Json item) =>
      item['revokedAt'] == null && item['expired'] != true;
}

/// Never retained in a list snapshot, account preferences or route.
class NewGrant {
  NewGrant(ReaderGrant kind, Json reply)
    : secret = reply['secret'] as String,
      login = (reply[kind.field] as Json)['login'] as String?;
  final String secret;
  final String? login;
}

class ReaderGrants {
  const ReaderGrants(this.api, this.kind);
  final Api api;
  final ReaderGrant kind;
  String get address => api.server
      .replace(
        pathSegments: [
          ...api.server.pathSegments.where((s) => s.isNotEmpty),
          ...kind.endpoint.split('/'),
        ],
      )
      .toString();
  Future<GrantSummary> load() async =>
      GrantSummary(kind, await api.get(kind.list));
  Future<NewGrant> issue(Json body) async =>
      NewGrant(kind, await api.get(kind.create, body: body));
  Future<GrantSummary> revoke(String id) async {
    await api.call(kind.revoke, path: {'id': id});
    return load();
  }

  Future<GrantSummary> change(String id, bool allow) async {
    if (kind != ReaderGrant.agent) {
      throw StateError('Only agents have a changes switch');
    }
    await api.call(
      Operation.agentTokenChange,
      path: {'id': id},
      body: AgentTokenChange(allowChanges: allow).toJson(),
    );
    return load();
  }
}

class ReaderPlugins {
  const ReaderPlugins(this.api);
  final Api api;
  Future<List<Json>> load() async =>
      items(await api.get(Operation.readerPluginsList), 'plugins');
  Future<List<Json>> choose(List<Json> plugins, String id, bool on) async {
    final changed = await api.get(
      Operation.readerPluginChoose,
      path: {'id': id},
      body: ReaderPluginChange(on: on).toJson(),
    );
    return [
      for (final plugin in plugins)
        plugin['id'] == changed['id'] ? changed : plugin,
    ];
  }
}
