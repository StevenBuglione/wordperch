import 'api.dart';
import '../domain/reading_models.dart';
export '../domain/reading_models.dart';

class ReadingModels {
  const ReadingModels(this.api, this.reader);
  final Api api;
  final String reader;
  Future<ModelSettings> read() async => ModelSettings(
    await api.get(Operation.readerIntelligence, reader: reader),
  );
  Future<ModelSettings> save(
    ModelSettings current,
    Json changes, {
    bool reset = false,
  }) async {
    if (api.isDisplay) throw const ApiFailure(403, 'reader_only');
    final name = changes['openRouterFreeModel'];
    if (name != null && (name is! String || !freeModelId.hasMatch(name))) {
      throw const ApiFailure(400, 'invalid_free_model');
    }
    final next = reset
        ? {'defaultModel': 'source'}
        : {...current.settings, ...changes};
    final response = await api.call(
      Operation.changeReaderIntelligence,
      reader: reader,
      body: {'revision': current.revision, 'settings': next},
    );
    return ModelSettings(response.object);
  }
}
