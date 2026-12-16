import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/native_session.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/progress.dart';

class _Memory implements CookieVault {
  String? data;
  @override
  Future<String?> read(String origin) async => data;
  @override
  Future<void> write(String origin, String? value) async {
    data = value;
  }
}

void check(bool matches, String stage) {
  if (!matches) throw StateError('Fixture mismatch in $stage');
}

Future<void> main(List<String> args) async {
  final server = Uri.parse(args.first);
  if (server.host != '127.0.0.1' ||
      server.scheme != 'http' ||
      !server.hasPort ||
      args.length != 2) {
    throw ArgumentError('Use the disposable test launcher');
  }
  final vault = _Memory();
  Api connect() => Api(
    server,
    client: http.Client(),
    cookies: NativeSession(server.origin, vault),
  );
  var api = connect();
  var stage = 'sign-in';
  try {
    final user = await Accounts(api).signIn(key: 'synthetic-reader');
    api.close();
    api = connect();
    final accounts = Accounts(api);
    check((await accounts.me()).id == user.id, 'restart');
    stage = 'catalog';
    final catalog = Catalog(api);
    final shelf = await catalog.page();
    final id = args.last;
    check(shelf.books.any((b) => b.id == id), 'shelf');
    check((await catalog.book(id)).id == id, 'book');
    stage = 'manifest';
    final editions = Editions(api);
    final copy = await editions.prepare(id);
    final href = copy.chapters.single;
    final chapter = await editions.chapter(copy, href);
    check(
      copy.blocks(href).length >= 2 && chapter.contains('lantern'),
      'multi-block chapter',
    );
    await editions.markup(copy.id, href);
    stage = 'position';
    final progress = Progress(api, copy.id, user.id);
    final prior = await progress.current();
    final initial = prior?.revision ?? 0;
    final key = operationId();
    Future<SaveResult> save() =>
        progress.save(href: href, offset: 7, revision: initial, key: key);
    final a = await save();
    check(!a.moved && a.current?.offset == 7, 'new checkpoint');
    check((await save()).current == a.current, 'idempotency');
    final stale = await progress.save(href: href, offset: 8, revision: initial);
    check(
      stale.moved &&
          stale.current == await progress.current() &&
          stale.current?.href == href &&
          stale.current?.offset == 7 &&
          stale.current?.revision == a.current?.revision,
      'stale revision',
    );
    stage = 'evidence';
    final w = await progress.start(href, 7, a.current!.revision);
    await Future<void>.delayed(const Duration(seconds: 2));
    await w.confirm(60);
    await w.stop();
    await progress.reach();
    stage = 'notes';
    final notes = Annotations(api, user.id);
    final n = await notes.create(
      id,
      href: href,
      text: chapter,
      start: 0,
      end: 7,
      body: 'A new thought',
    );
    check(n.matches(chapter), 'anchored quote');
    final edit = await notes.edit(n, 'Another thought');
    check(edit.revision > n.revision && edit.matches(chapter), 'edit');
    try {
      await notes.edit(n, 'Must fail');
      throw StateError('Stale edit succeeded');
    } on ApiFailure catch (e) {
      check(e.status == 409 || e.status == 412, 'revision error');
    }
    check(
      (await notes.all(id)).any((o) => o.id == edit.id && o.body == edit.body),
      'persisted edit',
    );
    check((await notes.revisions(edit)).length >= 2, 'history');
    stage = 'logout';
    await accounts.signOut();
    check(vault.data == null, 'local logout');
    try {
      await accounts.me();
      throw StateError('Still authenticated');
    } on ApiFailure catch (e) {
      check(e.signedOut, 'logout');
    }
    print(
      'Flutter transport passed sign-in, restore, catalog, chapter, progress conflicts, reading evidence, notes and logout.',
    );
  } on ApiFailure catch (e) {
    print('Fixture failure in $stage (${e.status}, ${e.code}).');
    rethrow;
  } finally {
    api.close();
  }
}
