import 'api.dart';
import 'discovery.dart' show items;

enum PluginSlot {
  home('home'),
  details('book_detail'),
  settings('settings'),
  reader('reader');

  const PluginSlot(this.name);
  final String name;
}

class PluginView {
  const PluginView(this.plugin, this.id, this.name, this.node);
  factory PluginView.read(Json view) => PluginView(
    view['plugin'] as String,
    view['view'] as String,
    view['pluginName'] as String,
    view['node'] as Json,
  );
  final String plugin, id, name;
  final Json node;
  String get title =>
      node['type'] == 'section' ? node['title'] as String : name;
}

class PluginViews {
  const PluginViews(this.api, this.slot, {this.book, this.href});
  final Api api;
  final PluginSlot slot;
  final String? book, href;
  Map<String, String> get context => {
    'slot': slot.name,
    'book': ?book,
    'href': ?href,
  };

  Future<List<PluginView>> load() async {
    final result = await api.get(Operation.pluginViews, query: context);
    return items(result, 'views').map(PluginView.read).toList();
  }

  Future<PluginView?> change(
    PluginView v,
    Json action, {
    bool? on,
    String? value,
  }) async {
    if (action['type'] == 'button') {
      await api.call(
        Operation.pluginEndpointPost,
        path: {'id': v.plugin, 'path': action['endpoint'] as String},
        body: action['body'] ?? <String, dynamic>{},
      );
      return v;
    }
    final reply = await api.call(
      Operation.pluginViewAction,
      path: {'id': v.plugin, 'view': v.id},
      body: {
        ...context,
        'action': action['action'] as String,
        'on': ?on,
        'value': ?value,
      },
    );
    if (reply.status == 204) return null;
    final updated = PluginView.read(reply.object);
    if (updated.plugin != v.plugin || updated.id != v.id) {
      throw const ApiFailure(502, 'invalid_response');
    }
    return updated;
  }
}
