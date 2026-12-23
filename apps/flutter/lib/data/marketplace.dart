import '../domain/marketplace.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart'
    show MarketplaceGet, PluginUpdateLater, PluginUpdatesChange;

export '../domain/marketplace.dart';

class PluginRefusal implements Exception {
  const PluginRefusal(this.code, this.detail);
  final String code, detail;
  @override
  String toString() => detail;
}

class PluginShop {
  const PluginShop(this.api, {this.powers = const PluginPowers()});
  final Api api;
  final PluginPowers powers;

  Uri get webPage => api.server.replace(
    pathSegments: [
      ...api.server.pathSegments.where((part) => part.isNotEmpty),
      'reader',
      '',
    ],
    fragment: '/admin/plugins',
  );

  Future<Marketplace> browse() => ApiCalls(api).getMarketplace();

  Future<Marketplace?> browseAsAdmin() async {
    if (api.isDisplay || !powers.browse) return null;
    final reply = await api.call(
      Operation.getMarketplace,
      allow: const {401, 403, 404, 503},
    );
    return reply.status == 200 ? Marketplace.fromJson(reply.object) : null;
  }

  Future<MarketplaceItem?> get(MarketplaceItem item) async {
    if (item.ownFile && item.next == MarketplaceAction.approve) {
      await _change(
        Operation.adminPluginApprove,
        path: {'id': item.id},
        body: {'permissions': item.permissions},
      );
      return null;
    }
    return MarketplaceItem.fromJson(
      await _change(
        Operation.getMarketplaceItem,
        path: {'id': item.id},
        body: MarketplaceGet(
          version: item.version,
          permissions: item.permissions,
          registry: item.registry,
          terms: item.program?.terms,
          allow: item.asks.isNotEmpty,
        ).toJson(),
      ),
    );
  }

  Future<MarketplaceItem> cancel(MarketplaceItem item) =>
      ApiCalls(api).cancelMarketplaceItem(id: item.id);

  Future<void> remove(MarketplaceItem item, {required bool keepSignIns}) =>
      ApiCalls(api).removeMarketplaceItem(
        id: item.id,
        signIns: keepSignIns ? 'keep' : 'delete',
      );

  Future<PluginUpdates> updates() => ApiCalls(api).getPluginUpdates();

  Future<PluginUpdates> setAutomatic(bool on) =>
      ApiCalls(api).setPluginUpdates(body: PluginUpdatesChange(automatic: on));

  Future<List<PluginUpdateFailure>> updateAll() async {
    _mayInstall();
    return (await ApiCalls(api).updateAllPlugins()).failed;
  }

  Future<PluginUpdates> update(PluginUpdate update) async =>
      PluginUpdates.fromJson(
        await _change(
          Operation.updatePlugin,
          path: _path(update.kind, update.id),
          body: MarketplaceGet(
            version: update.to,
            permissions: update.permissions,
            registry: update.registry,
            terms: update.terms,
            allow: update.asks.isNotEmpty,
          ).toJson(),
        ),
      );

  Future<PluginUpdates> notNow(PluginUpdate update) =>
      ApiCalls(api).postponePluginUpdate(
        kind: _kind(update.kind),
        id: update.id,
        body: PluginUpdateLater(version: update.to),
      );

  Future<PluginUpdates> goBack(PluginChange change) async =>
      PluginUpdates.fromJson(
        await _change(
          Operation.goBackPluginUpdate,
          path: _path(change.kind, change.id),
        ),
      );

  static String _kind(PluginUpdateKind kind) => switch (kind) {
    PluginUpdateKind.plugin => 'plugin',
    PluginUpdateKind.program => 'program',
  };

  static Map<String, String> _path(PluginUpdateKind kind, String id) => {
    'kind': _kind(kind),
    'id': id,
  };

  void _mayInstall() {
    if (!powers.install) throw const ApiFailure(403, 'not_in_this_app');
  }

  Future<Json> _change(
    Operation operation, {
    required Map<String, String> path,
    Json? body,
  }) async {
    _mayInstall();
    final reply = await api.call(
      operation,
      path: path,
      body: body,
      allow: const {400, 409, 422, 503},
    );
    final answer = reply.object;
    if (reply.status < 300) return answer;
    final code = answer['code'], detail = answer['detail'];
    if (detail is String && detail.isNotEmpty) {
      throw PluginRefusal(code is String ? code : 'refused', detail);
    }
    throw ApiFailure(reply.status, code is String ? code : 'refused');
  }
}
