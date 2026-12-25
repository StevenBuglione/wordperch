import 'dart:io';

import 'package:flutter_test/flutter_test.dart' show Timeout, test;
import 'package:http/http.dart' as http;
import 'package:uuid/uuid.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/activity.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/calls.g.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show AiTaskEventType, ExportOptions, ExportOptionsFormat;
import 'package:wordperch_playground/data/bookmarks.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/catch_ups.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/native_session.dart';
import 'package:wordperch_playground/data/notebook.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/pairing.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/data/reader_account.dart';
import 'package:wordperch_playground/data/study.dart';
import 'package:wordperch_playground/data/word_lookup.dart';
import 'package:wordperch_playground/data/wordperch_accounts.dart';
import 'package:wordperch_playground/domain/returning.dart';

import 'wire_record.dart';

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

void main() => test(
  'the reader works against a real server',
  () => _probe(
    Uri.parse(Platform.environment['WORDPERCH_PROBE_SERVER'] ?? ''),
    Platform.environment['WORDPERCH_PROBE_BOOK'] ?? '',
  ),
  timeout: const Timeout(Duration(seconds: 90)),
);

Future<void> _probe(Uri server, String id) async {
  if (server.host != '127.0.0.1' ||
      server.scheme != 'http' ||
      !server.hasPort ||
      id.isEmpty) {
    throw ArgumentError('Use the disposable test launcher');
  }
  final vault = _Memory();
  Api connect() => Api(
    server,
    client: WireRecorder(http.Client()),
    cookies: NativeSession(server.origin, vault),
  );
  var api = connect();
  var stage = 'sign-in';
  try {
    final user = await WordPerchAccounts(
      api,
    ).signIn('reader', Platform.environment['WORDPERCH_PROBE_PASSWORD'] ?? '');
    api.close();
    api = connect();
    final accounts = Accounts(api);
    check((await accounts.me()).id == user.id, 'restart');
    stage = 'catalog';
    final catalog = Catalog(api);
    final shelf = await catalog.page();
    check(shelf.books.any((b) => b.id == id), 'shelf');
    check((await catalog.book(id)).id == id, 'book');
    stage = 'discovery';
    final browse = Browse(api);
    for (final kind in GroupType.values) {
      final index = await browse.index(kind);
      if (index.isNotEmpty) {
        final group = await browse.group(kind, index.first.id);
        check(group.books.isNotEmpty, 'group');
      }
    }
    await browse.search('Lantern');
    check(
      (await browse.change(id, 'rating', 'liked'))['rating'] == 'liked',
      'rating',
    );
    check((await browse.change(id, 'next', true))['next'] == true, 'read next');
    await browse.change(id, 'next', false);
    stage = 'home';
    final home = await Discovery.load(api);
    check(home.canRead && home.titles.any((b) => b.id == id), 'home');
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
    stage = 'word lookup';
    final at = chapter.indexOf('lantern');
    final word = PickedWord.from(chapter, (start: at, end: at + 7))!;
    final lookup = WordLookup(api, user.id, id, copy.id, href, word);
    final entry = await lookup.fetch();
    check(
      entry['definedBy'] == 'dictionary' &&
          word.savedBody(entry) == '(noun) A lamp in a protective case. #word',
      'dictionary and word marker',
    );
    check(
      (await lookup.fetch('es'))['needsAccount'] == true,
      'no unconfigured translation',
    );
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
    stage = 'chapter completion';
    check((await progress.complete(href, 'page')).contains(href), 'completed');
    stage = 'export';
    final exports = ApiCalls(api);
    await exports.readerExportLink(body: const ExportOptions());
    await exports.readerExportLink(
      body: ExportOptions(
        format: ExportOptionsFormat.json,
        notes: false,
        book: id,
      ),
    );
    stage = 'task events';
    final first = await ApiCalls(api)
        .followReaderAiTasks(reader: user.id)
        .first
        .timeout(const Duration(seconds: 20));
    check(first.type == AiTaskEventType.snapshot, 'task snapshot');
    stage = 'reader preferences';
    final account = ReaderAccount(api);
    final pref = await account.preferences();
    check(
      (await account.change('notify.quiet', '21-7'))['ask.keepDays'] ==
          pref['ask.keepDays'],
      'change one preference only',
    );
    await account.inbox();
    await account.seen();
    await account.data();
    await account.log();
    await account.libraries();
    await account.send('idea', 'Synthetic test on a disposable server');
    stage = 'activity';
    final activity = Activity(api);
    final before = await activity.read();
    await activity.goals(before.revision, minutes: 12, books: 6);
    final fresh = await activity.read();
    check(
      fresh.goals['minutesPerDay'] == 12 && fresh.revision > before.revision,
      'goals',
    );
    try {
      await activity.goals(before.revision, minutes: 14);
      throw StateError('stale goals accepted');
    } on ApiFailure catch (e) {
      check(e.status == 409, 'goal conflict');
    }
    await activity.goals(fresh.revision);
    await activity.finish(id, date: DateTime.utc(2021, 4));
    final history = (await activity.read()).books.firstWhere(
      (row) => row['bookId'] == id,
    );
    await activity.finish(id, at: (history['finishes'] as List).single as int);
    stage = 'bookmarks';
    final marks = Bookmarks(api, id);
    final mark = await marks.add(href, 7, chapter);
    check(
      (await marks.add(href, 7, chapter)).id == mark.id &&
          (await marks.list()).single.offset == 7,
      'same place once',
    );
    await marks.remove(mark);
    check((await marks.list()).isEmpty, 'removed');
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
    stage = 'notebook';
    final bookNotes = Notebook(notes);
    check(
      (await bookNotes.page()).entries.any((item) => item['id'] == edit.id),
      'paged note',
    );
    final restored = await bookNotes.restore(edit, n.revision);
    check(
      restored.revision > edit.revision && restored.body == n.body,
      'note restored',
    );
    try {
      await bookNotes.restore(edit, n.revision);
      throw StateError('Stale restore succeeded');
    } on ApiFailure catch (e) {
      check(e.status == 409, 'stale restore');
    }
    await bookNotes.suggestions();
    await bookNotes.placements(id);
    await bookNotes.remove(restored);
    check(!(await notes.all(id)).any((i) => i.id == edit.id), 'deleted');
    stage = 'source-only study';
    final study = Study(api, user.id, id);
    check((await study.scopes())['upTo'] == 1, 'recap fence');
    final savedNote = (await notes.all(id)).first;
    for (final request in [
      {'mode': 'explain', 'noteId': savedNote.id, 'choice': 'source'},
      {'mode': 'recap', 'depth': 'quick', 'choice': 'source'},
    ]) {
      final run = study.start();
      final result = await run.read(request);
      check(
        run.plan?.destination == 'source' &&
            result.mode == request['mode'] &&
            !result.generated &&
            result.sources.isNotEmpty &&
            checkedStudy(result),
        'source-only ${request['mode']}',
      );
      final restored = await study.restore(run.plan!);
      check(
        restored.sources.first['quote'] == result.sources.first['quote'] &&
            checkedStudy(restored),
        'restore study',
      );
    }
    stage = 'catch up';
    final returning = ServerCatchUps(api, user.id);
    await returning.look(id);
    final told = await returning.ask(id).toList();
    check(told.single.answer == CatchUpAnswer.none, 'catch up without AI');
    stage = 'display pairing';
    await verifyPairing(api, server, id);
    stage = 'logout';
    await accounts.signOut();
    check(vault.data == null, 'local logout');
    try {
      await accounts.me();
      throw StateError('Still authenticated');
    } on ApiFailure catch (e) {
      check(e.signedOut, 'logout');
    }
    stdout.writeln(
      'Flutter transport passed sign-in, restore, catalog, chapter, progress conflicts, reading evidence, notes and logout.',
    );
  } on ApiFailure catch (e) {
    stdout.writeln('Fixture failure in $stage (${e.status}, ${e.code}).');
    rethrow;
  } finally {
    api.close();
  }
}

Future<void> verifyPairing(Api reader, Uri server, String book) async {
  final phone = Pairing(reader);
  final vault = _Memory();
  Api connect() => Api(
    server,
    client: WireRecorder(http.Client()),
    isDisplay: true,
    cookies: NativeSession(server.origin, vault),
  );
  var display = connect();
  try {
    final tv = Pairing(display);
    final offer = await tv.request('Sample display');
    check(await tv.exchange(offer) == null, 'before approval');
    final code = offer['code'] as String;
    final candidate = await phone.review(code);
    check(candidate['name'] == 'Sample display', 'name');
    await phone.approve(candidate['id'] as String, code);
    final device = await tv.exchange(offer);
    check(device != null, 'exchange');
    display.close();
    display = connect();
    final access = Access(display, browser: false);
    final id = (await access.restore())!.id;
    check(id == device!['id'], 'restore display');
    check((await phone.devices()).any((d) => d['id'] == id), 'devices');
    check(
      (await Catalog(display).page()).books.any((b) => b.id == book),
      'TV library',
    );
    final editions = Editions(display);
    final e = await editions.prepare(book);
    final study = Study(display, id, book);
    final quiz = await study.start().read({
      'mode': 'quiz',
      'choice': 'source',
      'count': 3,
    });
    check(quiz.questions.isNotEmpty && checkedStudy(quiz), 'shared quiz');
    final first = await study.grade(
      quiz.session!,
      0,
      (quiz.questions.first['correct'] as List).cast<int>(),
    );
    check(first.results.single, 'shared grade');
    if (quiz.questions.length > 1) {
      final resumed = await study.start().read(studyIntent('Resume my quiz.')!);
      check(
        resumed.session == quiz.session &&
            resumed.results.single &&
            resumed.resumable,
        'shared resume',
      );
    }
    final href = e.chapters.single;
    final story = await editions.chapter(e, href);
    check(story.contains('lantern'), 'TV chapter');
    check((await Discovery.load(display)).canRead, 'TV home');
    check(
      (await Progress(display, e.id, id).complete(href, 'tv')).contains(href),
      'TV chapter completion',
    );
    final browse = Browse(display);
    await browse.search('Lantern');
    for (final kind in GroupType.values) {
      await browse.index(kind);
    }
    check((await browse.marks(book))['rating'] == 'liked', 'shared rating');
    await browse.change(book, 'rating', '');
    final shared = ReaderAccount(display);
    check(
      (await shared.preferences())['notify.quiet'] == '21-7',
      'TV receives setting',
    );
    await shared.change('notify.newBooks', 'inbox');
    await shared.inbox();
    await shared.seen();
    await shared.data();
    await shared.log();
    await Activity(display).read();
    final marks = Bookmarks(display, book);
    final mark = await marks.add(href, 15, story);
    check(
      (await Bookmarks(reader, book).list()).single.id == mark.id,
      'TV bookmark visible on phone',
    );
    await marks.remove(mark);
    check((await marks.list()).isEmpty, 'TV bookmark removed');
    final journal = Progress(display, e.id, id);
    final current = await journal.current();
    final result = await journal.save(
      href: href,
      offset: 25,
      revision: current?.revision ?? 0,
    );
    check(!result.moved && result.current?.offset == 25, 'TV save');
    final conflict = await journal.save(
      href: href,
      offset: 40,
      revision: current?.revision ?? 0,
    );
    check(conflict.moved && conflict.current?.offset == 25, 'TV stale');
    final drafts = Notebook(
      Annotations(reader, (await Accounts(reader).me()).id),
    );
    final television = Notebook(Annotations(display, id));
    final draftId = const Uuid().v4();
    await television.handOff(
      book,
      href,
      1,
      0,
      7,
      story.substring(0, 7),
      'A draft',
      draftId,
    );
    final draft = Annotation.fromJson(
      (await drafts.drafts()).singleWhere((item) => item['id'] == draftId),
    );
    check(draft.matches(story), 'anchored TV draft');
    final saved = await drafts.finish(draft, 'Finished on phone');
    check(
      saved.body == 'Finished on phone' && saved.id == draftId,
      'finished draft',
    );
    check(
      !(await drafts.drafts()).any((v) => v['id'] == draftId),
      'draft consumed',
    );
    check(
      (await television.page()).entries.any((v) => v['id'] == draftId),
      'TV notebook',
    );
    final review =
        (await television.page()).entries.firstWhere(
              (v) => v['review'] != null,
            )['review']
            as Json;
    final operation = const Uuid().v4();
    final state = await television.grade(review, true, operation: operation);
    check(state['due'] == false, 'TV grade');
    check(
      (await television.grade(
            review,
            true,
            operation: operation,
          ))['revision'] ==
          state['revision'],
      'grade retry',
    );
    try {
      await drafts.grade(review, false);
      throw StateError('Stale grade succeeded');
    } on ApiFailure catch (e) {
      check(e.status == 409, 'stale grade');
    }
    await phone.revoke(id);
    check(await access.restore() == null, 'TV revoked');
    try {
      await Catalog(display).page();
      throw StateError('Revoked screen could read');
    } on ApiFailure catch (e) {
      check(e.status == 401 || e.status == 403, 'revoke status');
    }
    stdout.writeln(
      'Display pairing, approval, restore, catalog, reading, stale save and revocation passed.',
    );
  } finally {
    display.close();
  }
}
