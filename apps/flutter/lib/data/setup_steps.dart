import '../domain/account_rules.dart';
import 'api.dart';
import 'reader_link.dart';
import 'setup.dart';
import 'setup_books.dart';
import 'wordperch_accounts.dart';
import 'workings.dart';

enum SetupRefusal implements Exception { name, password }

class BooksWork extends Workings {
  BooksWork(this.session) : _books = SetupBooks(session.api);
  final SetupSession session;
  final SetupBooks _books;
  List<String> folders = const [];
  BooksFound? found;
  (int, int)? sending;

  Future<bool> addFiles() async {
    var any = false;
    await run(() async {
      try {
        final result = await _books.addFiles(
          progress: (done, total) {
            sending = (done + 1, total);
            changed();
          },
        );
        if (result == null) return;
        found = result;
        any = true;
      } finally {
        sending = null;
      }
    });
    if (any) _tellRefused();
    return any;
  }

  void _tellRefused() {
    failure = found?.refused;
    changed();
  }

  Future<bool> listFolders() =>
      run(() async => folders = await _books.folders());

  Future<bool> useFolder(String folder) =>
      run(() async => found = await _books.useFolder(folder));

  Future<bool> connect(String address, String key) => run(() async {
    await session.connect(address, key);
    if (closed) return;
    session.requireSuccess();
    final result = session.found;
    found = BooksFound(result?['books'] as int? ?? 0, [
      for (final title in result?['titles'] as List? ?? const [])
        title.toString(),
    ]);
  });
}

class InvitePeople extends Workings {
  InvitePeople(this._api) : _accounts = WordPerchAccounts(_api);
  final Api _api;
  final WordPerchAccounts _accounts;
  String? link, invited;

  SetupRefusal? refuses(String name) =>
      validUsername(name) ? null : SetupRefusal.name;

  Future<bool> invite(String name) => run(() async {
    if (refuses(name) case final refusal?) throw refusal;
    link = accountInvitationUrl(_api, await _accounts.invite(name));
    invited = name;
  });

  void another() {
    link = null;
    changed();
  }
}

class FirstAccount extends Workings {
  FirstAccount(Api api) : _accounts = WordPerchAccounts(api);
  final WordPerchAccounts _accounts;
  String? recovery;
  bool get proven => recovery != null;

  SetupRefusal? refuses(String name, String password) => !validUsername(name)
      ? SetupRefusal.name
      : !longEnoughPassword(password)
      ? SetupRefusal.password
      : null;

  Future<bool> create(String name, String password) => run(() async {
    if (refuses(name, password) case final refusal?) throw refusal;
    final invitation = await _accounts.invite(name);
    recovery = await _accounts.enroll(name, password, invitation);
  });
}
