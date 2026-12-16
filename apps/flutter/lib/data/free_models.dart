import 'api.dart';

/// The same revisioned reader preferences that the Kotlin client uses.
/// A display may observe agreement, but never write it.
class FreeModels {
  const FreeModels(this.api, this.reader);
  final Api api;
  final String reader;
  Uri get link => api.server.replace(
    pathSegments: [
      ...api.server.pathSegments.where((s) => s.isNotEmpty),
      'reader',
      '',
    ],
    queryParameters: {'terms': 'openrouter'},
  );

  Future<Json> _read() => api.get(Operation.readerIntelligence, reader: reader);

  Future<bool> approved() async {
    try {
      final settings = (await _read())['settings'] as Json;
      return settings['openRouterFreeOnly'] == false ||
          settings['openRouterFreeAcceptedAt'] is int;
    } catch (_) {
      return false;
    }
  }

  Future<void> accept() => _update(true);
  Future<void> withdraw() => _update(false);
  Future<void> _update(bool accepted) async {
    if (api.isDisplay) throw const ApiFailure(403, 'reader_only');
    final current = await _read();
    final settings = current['settings'] as Json;
    if (settings['openRouterFreeOnly'] == false ||
        (settings['openRouterFreeAcceptedAt'] != null) == accepted) {
      return;
    }
    await api.call(
      Operation.changeReaderIntelligence,
      reader: reader,
      body: {
        'revision': current['revision'] as int,
        'settings': {
          ...settings,
          'openRouterFreeAcceptedAt': accepted
              ? DateTime.now().millisecondsSinceEpoch ~/ 1000
              : null,
        },
      },
    );
  }
}
