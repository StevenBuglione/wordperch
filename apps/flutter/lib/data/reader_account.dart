import 'package:flutter/foundation.dart';

import '../domain/news.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;

export '../domain/news.dart';

class LinkedLibrary {
  LinkedLibrary(wire.LibraryAccount library)
    : id = library.id,
      name = library.name_,
      state = library.state.wire,
      account = library.account;
  final String id, name, state;
  final String? account;
}

class ReaderAccount {
  ReaderAccount(this.api);
  final Api api;
  final unread = ValueNotifier(0);
  ApiCalls get _calls => ApiCalls(api);
  Future<Values> preferences() async =>
      (await _calls.readerPreferences()).values_;
  Future<Values> change(String key, String value) async =>
      (await _calls.readerChangePreferences(
        body: wire.ReaderPreferencesChange(values_: {key: value}),
      )).values_;

  Future<List<News>> inbox() async {
    final inbox = await _calls.readerInbox(helpers: 'true');
    unread.value = inbox.unread;
    return inbox.items.map(News.new).toList();
  }

  Future<void> seen() => _calls.readerInboxSeen();

  Future<Json> data() => api.get(Operation.readerData);
  Future<List<Json>> log() async =>
      ((await api.get(Operation.readerAiLog))['entries'] as List).cast<Json>();
  Future<void> send(String kind, String body, {String? book}) async {
    await _calls.readerSendFeedback(
      body: wire.FeedbackInput(
        kind: wire.FeedbackInputKind.fromJson(kind),
        body: body.trim(),
        bookId: book,
      ),
    );
  }

  Future<void> clearHistory() => _calls.readerClearAskHistory();

  List<LinkedLibrary> _libraries(wire.LibraryAccounts accounts) =>
      accounts.libraries.map(LinkedLibrary.new).toList();
  Future<List<LinkedLibrary>> libraries() async =>
      _libraries(await _calls.libraryAccounts());
  Future<List<LinkedLibrary>> link(String id, String secret) async =>
      _libraries(
        await _calls.linkLibraryAccount(
          id: id,
          body: wire.CredentialInput(secret: secret.trim()),
        ),
      );
  Future<List<LinkedLibrary>> unlink(String id) async =>
      _libraries(await _calls.unlinkLibraryAccount(id: id));
}
