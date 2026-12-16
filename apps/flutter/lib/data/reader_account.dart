import 'api.dart';

typedef Values = Map<String, String>;

class News {
  News.fromJson(Json json)
    : id = json['id'] as String,
      at = json['at'] as int? ?? 0,
      kind = json['kind'] as String? ?? '',
      title = json['title'] as String,
      book = json['bookId'] as String?,
      unread = json['unread'] == true,
      body = json['waitsFor'] == null
          ? json['body'] as String
          : 'Available after chapter ${json['waitsFor']}';
  final String id, title, body, kind;
  final int at;
  final String? book;
  final bool unread;
}

class LinkedLibrary {
  LinkedLibrary.fromJson(Json json)
    : id = json['id'] as String,
      name = json['name'] as String,
      state = json['state'] as String,
      account = json['account'] as String?;
  final String id, name, state;
  final String? account;
}

class ReaderAccount {
  const ReaderAccount(this.api);
  final Api api;
  Future<Values> preferences() async =>
      ((await api.get(Operation.readerPreferences))['values'] as Json)
          .cast<String, String>();
  Future<Values> change(String key, String value) async {
    final data = await api.get(
      Operation.readerChangePreferences,
      body: {
        'values': {key: value},
      },
    );
    return (data['values'] as Json).cast<String, String>();
  }

  Future<List<News>> inbox() async =>
      ((await api.get(Operation.readerInbox))['items'] as List)
          .cast<Json>()
          .map(News.fromJson)
          .toList();
  Future<void> seen() async {
    await api.call(Operation.readerInboxSeen);
  }

  Future<Json> data() => api.get(Operation.readerData);
  Future<List<Json>> log() async =>
      ((await api.get(Operation.readerAiLog))['entries'] as List).cast<Json>();
  Future<void> send(String kind, String body, {String? book}) async {
    await api.call(
      Operation.readerSendFeedback,
      body: {'kind': kind, 'body': body.trim(), 'bookId': ?book},
    );
  }

  Future<void> clearHistory() async {
    await api.call(Operation.readerClearAskHistory);
  }

  List<LinkedLibrary> _libraries(Json json) => (json['libraries'] as List)
      .cast<Json>()
      .map(LinkedLibrary.fromJson)
      .toList();
  Future<List<LinkedLibrary>> libraries() async =>
      _libraries(await api.get(Operation.libraryAccounts));
  Future<List<LinkedLibrary>> link(String id, String secret) async =>
      _libraries(
        await api.get(
          Operation.linkLibraryAccount,
          path: {'id': id},
          body: {'secret': secret.trim()},
        ),
      );
  Future<List<LinkedLibrary>> unlink(String id) async => _libraries(
    await api.get(Operation.unlinkLibraryAccount, path: {'id': id}),
  );
}
