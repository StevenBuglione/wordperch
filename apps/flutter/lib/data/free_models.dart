import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';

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

  Future<IntelligenceState> _read() =>
      ApiCalls(api).readerIntelligence(reader: reader);

  Future<bool> approved() async {
    try {
      final settings = (await _read()).settings!;
      return !settings.openRouterFreeOnly ||
          settings.openRouterFreeAcceptedAt != null;
    } catch (_) {
      return false;
    }
  }

  Future<void> accept() => _update(true);
  Future<void> withdraw() => _update(false);
  Future<void> _update(bool accepted) async {
    if (api.isDisplay) throw const ApiFailure(403, 'reader_only');
    final current = await _read();
    final settings = current.settings!;
    if (!settings.openRouterFreeOnly ||
        (settings.openRouterFreeAcceptedAt != null) == accepted) {
      return;
    }
    await ApiCalls(api).changeReaderIntelligence(
      reader: reader,
      body: IntelligenceChange(
        revision: current.revision!,
        settings: IntelligencePreferences.fromJson({
          ...settings.toJson(),
          'openRouterFreeAcceptedAt': accepted
              ? DateTime.now().millisecondsSinceEpoch ~/ 1000
              : null,
        }),
      ),
    );
  }
}
