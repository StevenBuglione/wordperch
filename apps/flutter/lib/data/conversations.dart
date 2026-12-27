import '../domain/chat_models.dart';
import '../domain/chat_projects.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'discovery.dart';

export '../domain/chat_models.dart';

AiModelChoice _choice(ModelId id) =>
    AiModelChoice(account: id.account, model: id.model);

class Conversations {
  const Conversations(this.api, this.reader);
  final Api api;
  final String reader;
  Future<List<Json>> history({String? book, String? project}) async => items(
    await api.get(
      Operation.listReaderAiThreads,
      query: {'book': ?book, 'project': ?project},
      reader: reader,
    ),
    'threads',
  );
  Future<List<Json>> find(String words, {String? book}) async => items(
    await api.get(
      Operation.listReaderAiThreads,
      query: {'q': words, 'book': ?book},
      reader: reader,
    ),
    'threads',
  );
  Future<AiBookSpace> space(String book) =>
      ApiCalls(api).readerAiBookSpace(book: book, reader: reader);
  Future<AiKnown> correct(String id, String text) =>
      ApiCalls(api).correctReaderAiKnown(
        id: id,
        body: AiKnownChange(text: text),
        reader: reader,
      );
  Future<void> forget(String id) =>
      ApiCalls(api).forgetReaderAiKnown(id: id, reader: reader);
  Future<void> forgetBook(String book) =>
      ApiCalls(api).forgetReaderAiBook(book: book, reader: reader);
  Future<List<ChatProject>> projects() async => [
    for (final project in (await ApiCalls(
      api,
    ).listReaderAiProjects(reader: reader)).projects)
      ChatProject(project.toJson()),
  ];
  Future<AiProjectSpace> projectSpace(String id) =>
      ApiCalls(api).readerAiProjectSpace(id: id, reader: reader);
  Future<ChatProject> makeProject(
    String name, {
    String goal = '',
    List<String> books = const [],
  }) async => ChatProject(
    (await ApiCalls(api).createReaderAiProject(
      body: NewAiProject(name_: name, goal: goal, books: books),
      reader: reader,
    )).toJson(),
  );
  Future<ChatProject> changeProject(
    String id, {
    String? name,
    String? goal,
    List<String>? books,
  }) async => ChatProject(
    (await ApiCalls(api).changeReaderAiProject(
      id: id,
      body: AiProjectChange(name_: name, goal: goal, books: books),
      reader: reader,
    )).toJson(),
  );
  Future<void> deleteProject(String id, {required bool chats}) =>
      ApiCalls(api).deleteReaderAiProject(
        id: id,
        chats: chats ? 'delete' : 'keep',
        reader: reader,
      );
  Future<void> forgetProject(String id) =>
      ApiCalls(api).forgetReaderAiProject(id: id, reader: reader);
  Future<Map<String, Json>> tasks() async {
    final result = await api.get(Operation.listReaderAiTasks, reader: reader);
    return {
      for (final t in [...items(result, 'recent'), ...items(result, 'running')])
        t['id'] as String: t,
    };
  }

  Future<Json> load(String id) =>
      api.get(Operation.readReaderAiThread, path: {'id': id}, reader: reader);
  Future<bool> behind(String book) async =>
      !api.isDisplay &&
      (await api.get(
            Operation.readerXray,
            path: {'id': book},
            query: {'scope': 'book'},
            reader: reader,
          ))['behind'] ==
          true;
  Future<void> catchUp(String book) async {
    await api.call(
      Operation.postBooksIdReadToPlace,
      path: {'id': book},
      reader: reader,
    );
  }

  Future<Json> create(
    String? book,
    Model selected, {
    String mode = 'ask',
    String? title,
    String? project,
  }) => api.get(
    Operation.createReaderAiThread,
    reader: reader,
    body: NewAiThread(
      mode: mode,
      book: book,
      project: project,
      title: title,
      choice: _choice(selected.id),
    ).toJson(),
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
    body: AiSend(
      text: prompt,
      operationId: operation,
      context: context.map(AiContext.fromJson).toList(),
      choice: _choice(selected.id),
    ).toJson(),
  );
  Future<Json> stop(String id) =>
      api.get(Operation.stopReaderAiThread, path: {'id': id}, reader: reader);
  Future<ChatModels> models() async =>
      ChatModels(await ApiCalls(api).readerAiModels(reader: reader));
  Future<void> ready(ModelId chosen) async {
    if (api.isDisplay) return;
    try {
      await ApiCalls(api).readyMeAi(body: _choice(chosen), reader: reader);
    } on Object catch (_) {
      return;
    }
  }

  Future<List<ModelId>> favorite(List<ModelId> favorites) async {
    final result = await api.get(
      Operation.readerAiModelFavorites,
      reader: reader,
      body: AiModelFavorites(
        favorites: favorites.map(_choice).toList(),
      ).toJson(),
    );
    return items(result, 'favorites').map(modelId).toList();
  }

  Future<Json> change(
    String id, {
    ModelId? model,
    bool? pinned,
    String? title,
    String? project,
  }) => api.get(
    Operation.changeReaderAiThread,
    path: {'id': id},
    reader: reader,
    body: AiThreadChange(
      choice: model == null ? null : _choice(model),
      pinned: pinned,
      title: title,
      project: project,
    ).toJson(),
  );
  Future<void> remove(String id) async {
    await api.call(
      Operation.deleteReaderAiThread,
      path: {'id': id},
      reader: reader,
    );
  }
}
