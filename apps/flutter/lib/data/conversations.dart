import 'api.dart';
import 'discovery.dart';

import '../domain/chat_models.dart';
export '../domain/chat_models.dart';

class Conversations {
  const Conversations(this.api, this.reader);
  final Api api;
  final String reader;
  Future<List<Json>> history() async => items(
    await api.get(Operation.listReaderAiThreads, reader: reader),
    'threads',
  );
  Future<Map<String, Json>> tasks() async {
    final result = await api.get(Operation.listReaderAiTasks, reader: reader);
    return {
      for (final t in [...items(result, 'recent'), ...items(result, 'running')])
        t['id'] as String: t,
    };
  }

  Future<Json> load(String id) =>
      api.get(Operation.readReaderAiThread, path: {'id': id}, reader: reader);
  Future<Json> create(
    String? book,
    Model selected, {
    String mode = 'ask',
    String? title,
  }) => api.get(
    Operation.createReaderAiThread,
    reader: reader,
    body: {
      'mode': mode,
      'book': ?book,
      'title': ?title,
      'choice': choice(selected.id),
    },
  );
  Future<Json> send(
    String id,
    String prompt,
    String operation,
    Model selected,
    List<Json> context,
  ) => api.get(
    Operation.sendReaderAiMessage,
    path: {'id': id},
    reader: reader,
    body: {
      'text': prompt,
      'operationId': operation,
      'context': context,
      'choice': choice(selected.id),
    },
  );
  Future<Json> stop(String id) =>
      api.get(Operation.stopReaderAiThread, path: {'id': id}, reader: reader);
  Future<ChatModels> models() async =>
      ChatModels(await api.get(Operation.readerAiModels, reader: reader));
  Future<List<ModelId>> favorite(List<ModelId> favorites) async {
    final result = await api.get(
      Operation.readerAiModelFavorites,
      reader: reader,
      body: {'favorites': favorites.map(choice).toList()},
    );
    return items(result, 'favorites').map(modelId).toList();
  }

  Future<Json> change(String id, {ModelId? model, bool? pinned}) => api.get(
    Operation.changeReaderAiThread,
    path: {'id': id},
    reader: reader,
    body: {if (model != null) 'choice': choice(model), 'pinned': ?pinned},
  );
  Future<void> remove(String id) async {
    await api.call(
      Operation.deleteReaderAiThread,
      path: {'id': id},
      reader: reader,
    );
  }
}
