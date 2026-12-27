import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/notebook/pages_remote.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/journal.dart';
import 'package:wordperch_playground/domain/notebook/kept_way.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/domain/notebook_visuals/note_sheet.dart';

class FakePages implements PagesRemote {
  final pages = <String, NotePage>{};
  final seen = <String>[];
  bool offline = false, dropReply = false, merges = false;
  Future<void>? slowSend, slowReply;
  bool knowsKind = true;
  final closedBooks = <String>{};
  int tried = 0;
  int? refuse;
  String refusal = 'refused';
  bool expired = false;
  final past = <PastChange>[];
  final undone = <String>[];
  final removed = <String, NotePage>{};

  void _reach() {
    if (offline) throw const ApiFailure(0, 'offline');
  }

  void elsewhere(String id, List<PageBlock> blocks) {
    final page = pages[id]!;
    pages[id] = page.copy(
      card: page.card.having({'revision': page.revision + 1}),
      blocks: blocks,
    );
  }

  @override
  Future<Json> onePage(String book, String operation) async {
    _reach();
    return {'id': operation, 'status': 'done'};
  }

  @override
  Future<Edited> create(PageCard card, String operation) async {
    _reach();
    tried++;
    if (closedBooks.contains(card.book)) {
      throw const ApiFailure(404, 'book_not_found');
    }
    final page = pages[card.id] ??= NotePage(
      card: card.having(const {'revision': 1}),
    );
    return (card: page.card, change: 'made', blocks: page.blocks);
  }

  @override
  Future<Edited> edit(String id, Map<String, dynamic> body) async {
    _reach();
    await slowSend;
    final page = pages[id];
    if (page == null) throw const ApiFailure(404, 'notebook_page_not_found');
    final operation = body['operationId'] as String;
    if (seen.contains(operation)) {
      return (card: page.card, change: operation, blocks: page.blocks);
    }
    if (refuse case final status?) throw ApiFailure(status, refusal);
    if (!knowsKind &&
        (body['operations'] as List).any(
          (op) => (op as Json)['type'] == 'kind',
        )) {
      throw const ApiFailure(400, 'invalid_request');
    }
    if (!merges && body['revision'] != page.revision) {
      throw const ApiFailure(409, 'notebook_changed');
    }
    seen.add(operation);
    var blocks = [...page.blocks];
    var card = page.card.having({'revision': page.revision + 1});
    for (final op
        in (body['operations'] as List).cast<Map<String, dynamic>>()) {
      int place() {
        final beside = op['after'] ?? op['before'];
        final at = blocks.indexWhere((block) => block.id == beside);
        return beside == null
            ? blocks.length
            : op['after'] == null
            ? at
            : at + 1;
      }

      switch (op['type']) {
        case 'insert':
          blocks.insert(
            place(),
            PageBlock.fromJson(op['block'] as Map<String, dynamic>),
          );
        case 'change':
          final at = blocks.indexWhere((block) => block.id == op['block']);
          blocks[at] = blocks[at].copy(
            text: op['text'] as String?,
            byAgent: false,
          );
        case 'move':
          final moved = blocks.firstWhere((block) => block.id == op['block']);
          blocks.remove(moved);
          blocks.insert(place(), moved);
        case 'remove':
          blocks = [
            for (final block in blocks)
              if (block.id != op['block']) block,
          ];
        case 'title':
          card = card.having({'title': op['title']});
        case 'kind':
          card = card.having({'kind': op['kind']});
      }
    }
    final next = pages[id] = page.copy(card: card, blocks: blocks);
    await slowReply;
    if (dropReply) {
      dropReply = false;
      throw const ApiFailure(0, 'lost');
    }
    return (card: next.card, change: operation, blocks: next.blocks);
  }

  @override
  Future<NotePage> read(String page) async {
    _reach();
    return pages[page] ?? (throw const ApiFailure(404, 'gone'));
  }

  @override
  Future<String> delete(String page) async {
    _reach();
    removed[page] = pages.remove(page)!;
    return 'deleted';
  }

  final unpaired = <String>[];
  @override
  Future<void> removePair(String pair) async {
    _reach();
    unpaired.add(pair);
    for (final MapEntry(:key, :value) in {...pages}.entries) {
      pages[key] = value.copy(
        pairs: [
          for (final kept in value.pairs)
            if (kept.id != pair) kept,
        ],
      );
    }
  }

  @override
  Future<List<PastChange>> history(String page) async => past;

  @override
  Future<Undoing> undo(String change, {String? page}) async {
    _reach();
    if (expired) throw const ApiFailure(404, 'notebook_change_not_found');
    undone.add(change);
    return (pages: const <String>[], kept: 0);
  }

  @override
  Future<Found> find({String? words, String? book, String? before}) async =>
      (pages: const <PageCard>[], next: null);
  @override
  Future<NotebookHome> home() async => const NotebookHome();
  @override
  Future<Journal> journal(String book, {String? before}) async =>
      Journal(book: book);
  @override
  Future<KeptWay> way() async => const KeptWay();
  @override
  Future<KeptWay> chooseLayout(SheetLayout layout) async =>
      KeptWay(layout: layout);
  @override
  Future<KeptWay> addRule(RuleWish rule) => way();
  @override
  Future<KeptWay> changeRule(RuleWish rule) => way();
  @override
  Future<KeptWay> removeRule(String rule) => way();
  @override
  Future<Json> tryWay(
    String page,
    String operation, {
    String? rule,
    SheetLayout? layout,
  }) async => {'id': operation, 'status': 'done'};
  @override
  Future<KeptWay> leaveTrial() => way();
  @override
  Future<KeptTrying> keepTrial() async => (way: await way(), change: null);
}
