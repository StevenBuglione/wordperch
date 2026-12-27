import '../domain/reading_models.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show IntelligenceChange, IntelligencePreferences;

export '../domain/reading_models.dart';

typedef TaskAccount = ({ReadingModel? model, bool private, bool connected});

class ReadingModels {
  const ReadingModels(this.api, this.reader);
  final Api api;
  final String reader;
  Future<ModelSettings> read() async => ModelSettings.from(
    await ApiCalls(api).readerIntelligence(reader: reader),
  );
  Future<TaskAccount> answering(String task, String book) async {
    final state = await ApiCalls(
      api,
    ).readerIntelligence(book: book, reader: reader);
    final private = state.bookPrivate ?? false;
    final settings = ModelSettings.from(state);
    return (
      private: private,
      model: private ? null : settings.answering(task),
      connected: settings.connected,
    );
  }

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
        ? IntelligencePreferences(
            defaultModel: 'auto',
            keepNotes: current.settings.keepNotes,
            askAboutChapters: current.settings.askAboutChapters,
            lookForBooks: current.settings.lookForBooks,
          )
        : IntelligencePreferences.fromJson({
            ...current.settings.toJson(),
            ...changes,
          });
    return ModelSettings.from(
      await ApiCalls(api).changeReaderIntelligence(
        reader: reader,
        body: IntelligenceChange(revision: current.revision, settings: next),
      ),
    );
  }
}
