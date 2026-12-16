import 'api.dart';
import 'discovery.dart';

typedef Model = ({
  String account,
  String? model,
  String label,
  String cost,
  String privacy,
});
Json choice(Model value) => {'account': value.account, 'model': ?value.model};

class Conversations {
  const Conversations(this.api, this.reader);
  final Api api;
  final String reader;
  Future<List<Json>> history() async =>
      items(
        await api.get(Operation.listReaderAiThreads, reader: reader),
        'threads',
      ).toList()..sort((a, b) {
        if ((a['pinned'] == true) != (b['pinned'] == true)) {
          return a['pinned'] == true ? -1 : 1;
        }
        return (b['updatedAt'] as int).compareTo(a['updatedAt'] as int);
      });
  Future<Json> load(String id) =>
      api.get(Operation.readReaderAiThread, path: {'id': id}, reader: reader);
  Future<Json> create(String? book, Model selected) => api.get(
    Operation.createReaderAiThread,
    reader: reader,
    body: {'mode': 'ask', 'book': ?book, 'choice': choice(selected)},
  );
  Future<Json> send(
    String id,
    String prompt,
    String operation,
    Model selected,
  ) => api.get(
    Operation.sendReaderAiMessage,
    path: {'id': id},
    reader: reader,
    body: {
      'text': prompt,
      'operationId': operation,
      'choice': choice(selected),
    },
  );
  Future<Json> stop(String id) =>
      api.get(Operation.stopReaderAiThread, path: {'id': id}, reader: reader);
  Future<List<Model>> models() async {
    final data = await api.get(Operation.readerAiModels, reader: reader);
    final entries = <Model>[];
    for (final account in items(data, 'accounts')) {
      final models = items(account, 'models');
      for (final model in models.isEmpty ? <Json>[{}] : models) {
        entries.add((
          account: account['id'] as String,
          model: model['id'] as String?,
          label: (model['label'] ?? account['label']) as String,
          cost: account['costLine'] as String,
          privacy: account['privacyLine'] as String,
        ));
      }
    }
    return entries;
  }
}
