import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/notebook/page_writer.dart';
import '../../../domain/chat_attachment.dart';
import '../../../domain/notebook/block.dart';
import '../../../domain/notebook/clear_view.dart';
import '../../../domain/notebook/editing.dart';
import '../../../domain/notebook/marks.dart';
import '../../../domain/notebook/note_page.dart';
import '../../../domain/notebook/picture_words.dart';
import '../../../domain/notebook/steps.dart';
import '../../../domain/notebook/whole_book.dart';
import '../../../domain/notebook_visuals/spoken_words.dart';
import '../../../kit.dart';
import '../../../ui/clear_top.dart';
import '../../../ui/faded_glass.dart';
import '../../../ui/glass_menu.dart';
import '../../../ui/haptics.dart';
import '../../../ui/leave_page.dart';
import '../../../ui/notebook/pen.dart';
import '../../../ui/notebook/settle.dart';
import '../../../ui/notebook/visuals/spoken_line.dart';
import '../../../ui/spoken_turn.dart';
import '../../../ui/wp_glyph.dart';
import '../../chapter_name.dart' show chapterSpoken;
import '../../components.dart';
import '../../composer/book_tint.dart';
import '../../i18n/language.dart';
import '../../live/talk.dart';
import '../../wide/beside.dart';
import '../doors.dart';
import '../light.dart';
import '../search.dart' show pageIcon;
import '../titles.dart';
import 'found.dart';
import 'line.dart';
import 'look.dart';
import 'page_picker.dart';
import 'pairs.dart';
import 'quote_picker.dart';
import 'reach.dart';
import 'sheet_view.dart';
import 'talk.dart';
import 'tools.dart';
import 'whole.dart';
import 'words_sheet.dart';

enum _Move {
  up,
  down,
  top,
  end,
  inward,
  outward,
  link,
  open,
  answer,
  words,
  delete,
}

typedef _Missed = ({Sight sight, bool added});

Future<void> openNotePage(
  BuildContext context,
  NotesDoors doors, {
  String? id,
  String? book,
  String? line,
  List<PageStep> steps = const [],
}) async {
  final desk = doors.session.pages;
  final writer = id == null ? desk.fresh(book: book) : desk.open(id);
  if (steps.isNotEmpty) writer.act(steps);
  final deleted = await showPage<String>(
    context,
    id == null || line != null
        ? NotePageView(doors, writer, line: line)
        : Builder(builder: (context) => _door(context, doors, writer)),
    allowSnapshotting: false,
  ).whenComplete(() => desk.close(writer));
  if (deleted == null || !context.mounted) return;
  toast(
    context,
    context.words.pagesPageDeleted,
    action: (
      label: context.words.readerUndo,
      tap: () => unawaited(
        desk.undo(deleted).then((result) {
          if (context.mounted) tellUndone(context, result);
        }),
      ),
    ),
  );
}

Widget _door(BuildContext context, NotesDoors doors, PageWriter writer) {
  Future<void> edit() async {
    final deleted = await showPage<String>(
      context,
      NotePageView(doors, writer),
      allowSnapshotting: false,
    );
    if (deleted != null && context.mounted) leavePage(context, deleted);
  }

  return NotePageDoor(
    writer,
    page: (_) => NotePageView(doors, writer),
    whole: (_) => WholeBookView(
      doors,
      writer,
      edit: () => unawaited(edit()),
      open: (page) => unawaited(openNotePage(context, doors, id: page)),
    ),
    sheet: (_) => PageSheetView(
      doors,
      writer,
      edit: () => unawaited(edit()),
      open: (page, [line]) =>
          unawaited(openNotePage(context, doors, id: page, line: line)),
    ),
  );
}

void tellUndone(BuildContext context, UndoResult result) {
  final w = context.words;
  final said = switch (result) {
    UndoResult.some => w.pagesUndoneSome,
    UndoResult.expired => w.pagesUndoGone,
    UndoResult.unreachable => w.pagesUndoLater,
    UndoResult.nothing || UndoResult.all => null,
  };
  if (said != null) toast(context, said);
}

class NotePageView extends StatefulWidget {
  const NotePageView(this.doors, this.writer, {this.line, super.key});
  final NotesDoors doors;
  final PageWriter writer;
  final String? line;

  @override
  State<NotePageView> createState() => NotePageViewState();
}

class NotePageViewState extends State<NotePageView>
    with WidgetsBindingObserver {
  static const _title = '', _column = 780.0;
  final scroll = ScrollController();
  final pen = PenController();
  final focus = FocusNode(debugLabel: 'Notebook pen');
  final penKey = GlobalKey();
  final places = SettlePlaces();
  String? current, carried;
  bool drawn = false;
  final talking = GlobalKey<PageTalkState>();
  final _landing = <String, WordsArrival?>{};
  String? asked;
  late String? _sought = widget.line;
  NotePage? _shown;
  late int _arrivals;
  Completer<Sight?>? _settling;
  Future<void> _turns = Future.value();
  final _unseen = <String, bool>{};
  _Missed? _missed;
  bool _gliding = false, _greeted = false, _hinting = false;
  int _hand = 0;
  Timer? _still;
  DateTime _scrolled = DateTime(0);
  bool _calling = false;

  LiveTalk? get live => widget.doors.live;
  PageWriter get writer => widget.writer;
  NotePage? get page => writer.page;
  PageBlock? get block => switch (current) {
    null || _title => null,
    final id => page?.block(id),
  };
  bool get typing => current != null;
  bool get guarded => !MediaQuery.accessibleNavigationOf(context);

  @override
  void initState() {
    super.initState();
    _arrivals = writer.arrivals;
    WidgetsBinding.instance.addObserver(this);
    writer.addListener(_changed);
    focus.addListener(_focused);
    _shown = page;
    _seek();
    live?.getReady();
    if (!writer.born) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _writeTitle();
      });
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    live?.note.leave(writer.id);
    _still?.cancel();
    _settling = null;
    writer.removeListener(_changed);
    scroll.dispose();
    pen.dispose();
    focus.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.hidden) {
      unawaited(writer.flush());
    }
  }

  void _focused() {
    if (!focus.hasFocus && current == _title) _done();
  }

  void _seek() {
    final line = _sought;
    if (line == null || page?.block(line) == null) return;
    _sought = null;
    asked = line;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(_bring([line]));
    });
  }

  List<String> _order = const [];
  void _changed() {
    if (!mounted) return;
    final now = page;
    if (writer.arrivals != _arrivals) {
      _arrivals = writer.arrivals;
      if ((_shown, now) case (final was?, final next?)) _arrive(was, next);
    }
    _shown = now;
    final order = [for (final block in now?.blocks ?? <PageBlock>[]) block.id];
    if (!_same(order, _order)) {
      if (_order.isNotEmpty) places.stir(quiet: carried != null);
      _order = order;
    }
    final at = current;
    if (at == _title) {
      if (now != null && now.title != pen.words) _refill(now.title, const []);
    } else if (at != null) {
      final held = now?.block(at);
      if (held == null) {
        current = null;
        focus.unfocus();
      } else if (held.typed && held.text != pen.words) {
        _refill(held.text, held.marks);
      } else {
        pen.marks = held.marks;
      }
    }
    _seek();
    setState(() {});
  }

  void _arrive(NotePage was, NotePage next) {
    final fresh = [
      for (final block in next.blocks)
        if (was.block(block.id) case final old
            when old == null || !block.says(old))
          block,
    ];
    asked = null;
    final watches = !typing && !_reading;
    final words = watches ? talking.currentState?.lift() : null;
    final home = words == null ? null : _written(words.said, was, fresh);
    if (home != null) talking.currentState?.landed(words!);
    for (final block in fresh) {
      _landing[block.id] = block.id == home ? words : null;
    }
    _still?.cancel();
    _still = Timer(const Duration(seconds: 5), () {
      if (mounted) setState(_landing.clear);
    });
    final settling = _settling = Completer<Sight?>();
    final anchor = _anchor(next);
    final before = scroll.hasClients ? scroll.offset : 0.0;
    final ids = [for (final block in fresh) block.id];
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && anchor != null) _steady(anchor);
      _turns = _turns.then((_) async {
        if (mounted && watches) await _bring(ids, before: before, yields: true);
        settling.complete(mounted ? _landed(ids, was, watches) : null);
      });
    });
  }

  Sight _landed(List<String> ids, NotePage was, bool watched) {
    if (!scroll.hasClients) return Sight.showing;
    var sight = Sight.showing;
    for (final id in watched ? ids.take(1) : ids) {
      final at = _sightOf(id);
      if (at == Sight.showing) continue;
      if (sight == Sight.showing) sight = at;
      _unseen[id] = was.block(id) == null;
    }
    _look();
    return sight;
  }

  Sight _sightOf(String id) {
    final box = _boxOf(id);
    if (box != null) {
      final top = box.localToGlobal(Offset.zero).dy;
      return sightOf(
        top: top,
        bottom: top + box.size.height,
        clearTop: _clearTop - _Appear.rise,
        clearBottom: _clearBottom + _Appear.rise,
      );
    }
    final now = page;
    final built = now?.blocks.indexWhere((block) => _boxOf(block.id) != null);
    if (now == null || built == null || built < 0) return Sight.below;
    return now.at(id) < built ? Sight.above : Sight.below;
  }

  void _look() {
    if (!mounted || _unseen.isEmpty && _missed == null) return;
    _unseen.removeWhere(
      (id, _) => page?.block(id) == null || _sightOf(id) == Sight.showing,
    );
    final first = _unseen.entries.firstOrNull;
    final next = first == null
        ? null
        : (sight: _sightOf(first.key), added: first.value);
    if (next != _missed) setState(() => _missed = next);
  }

  void _visitMissed() {
    final ids = [
      for (final block in page?.blocks ?? <PageBlock>[])
        if (_unseen.containsKey(block.id)) block.id,
    ];
    Haptics.press();
    if (typing) _done();
    setState(() {
      _unseen.clear();
      _missed = null;
    });
    if (ids.isNotEmpty) unawaited(_bring(ids));
  }

  bool get _reading =>
      scroll.hasClients &&
          !_gliding &&
          scroll.position.isScrollingNotifier.value ||
      DateTime.now().difference(_scrolled) < const Duration(seconds: 2);

  static String? _written(String said, NotePage was, List<PageBlock> fresh) {
    String? best;
    var most = 1;
    for (final block in fresh) {
      if (!block.typed || was.block(block.id) != null) continue;
      final score = SpokenScore.of(said, block.text);
      final shared = score.flights.length;
      if (shared <= most || shared * 4 < score.note.length) continue;
      most = shared;
      best = block.id;
    }
    return best;
  }

  RenderBox? _boxOf(String id) =>
      switch (_keys[id]?.currentContext?.findRenderObject()) {
        final RenderBox box when box.hasSize => box,
        _ => null,
      };

  ({String id, double top})? _anchor(NotePage next) {
    if (!scroll.hasClients || scroll.offset < 40 && !typing) return null;
    final edge = MediaQuery.paddingOf(context).top + 60;
    final order = [
      if (typing) ?current,
      for (final block in _shown?.blocks ?? <PageBlock>[]) block.id,
    ];
    for (final id in order) {
      if (next.at(id) < 0) continue;
      final box = _boxOf(id);
      if (box == null) continue;
      final top = box.localToGlobal(Offset.zero).dy;
      if (top + box.size.height > edge) return (id: id, top: top);
    }
    return null;
  }

  void _steady(({String id, double top}) anchor) {
    final box = _boxOf(anchor.id);
    if (box == null || !scroll.hasClients) return;
    if (scroll.position.isScrollingNotifier.value) return;
    final moved = box.localToGlobal(Offset.zero).dy - anchor.top;
    if (moved.abs() < 1) return;
    places.hold();
    scroll.jumpTo(
      (scroll.offset + moved).clamp(0, scroll.position.maxScrollExtent),
    );
  }

  double get _clearTop => MediaQuery.paddingOf(context).top + 60;
  double _foot(BuildContext context) {
    final view = MediaQuery.of(context);
    return math.max(
      math.max(view.viewInsets.bottom, view.padding.bottom) + 180,
      view.size.height - _clearTop - 60,
    );
  }

  double get _clearBottom {
    final view = MediaQuery.of(context);
    final keys = view.viewInsets.bottom;
    final covered = keys > 0
        ? keys + 86
        : live?.active ?? false
        ? PageTalk.wordsRoom(context)
        : PageTalk.orbRoom(context);
    return view.size.height - covered;
  }

  Future<void> _bring(
    List<String> ids, {
    double? before,
    bool yields = false,
  }) async {
    if (!scroll.hasClients || yields && (typing || _reading)) return;
    final hand = _hand;
    final first = ids.firstOrNull;
    if (first == null) {
      if ((before ?? 0) > scroll.position.maxScrollExtent) {
        await _rest(null, hand);
      }
      return;
    }
    final start = scroll.offset;
    await _reachLine(first, hand);
    if (!mounted || !scroll.hasClients || hand != _hand) return;
    final box = _boxOf(first);
    if (box == null) return;
    final from = box.localToGlobal(Offset.zero).dy + scroll.offset;
    var to = from + box.size.height;
    for (final id in ids.skip(1)) {
      final next = _boxOf(id);
      if (next == null) continue;
      final end =
          next.localToGlobal(Offset.zero).dy + scroll.offset + next.size.height;
      if (end - from <= _clearBottom - _clearTop) to = math.max(to, end);
    }
    await _rest((top: from, bottom: to), hand, start);
  }

  Future<void> _reachLine(String id, int hand) async {
    for (var tries = 0; tries < 12; tries++) {
      final now = page;
      if (!mounted || now == null || !scroll.hasClients) return;
      if (hand != _hand) return;
      if (_boxOf(id) != null) return;
      final at = now.at(id);
      final built = [
        for (final (i, block) in now.blocks.indexed)
          if (_boxOf(block.id) case final box?)
            (
              at: i,
              top: box.localToGlobal(Offset.zero).dy + scroll.offset,
              height: box.size.height,
            ),
      ];
      if (at < 0) return;
      final most = scroll.position.maxScrollExtent;
      if (built.isEmpty) {
        await _glide(most * at / math.max(1, now.blocks.length));
      } else {
        final first = built.first, last = built.last;
        final tall =
            (last.top + last.height - first.top) / math.max(1, built.length);
        final to = at > last.at
            ? last.top + last.height + tall * (at - last.at) - _clearBottom
            : first.top - tall * (first.at - at) - _clearTop;
        await _glide(to.clamp(0, most));
      }
      await WidgetsBinding.instance.endOfFrame;
    }
  }

  Future<void> _rest(
    ({double top, double bottom})? show,
    int hand, [
    double? start,
  ]) async {
    if (hand != _hand) return;
    await _glide(
      restingOffset(
        offset: start ?? scroll.offset,
        most: scroll.position.maxScrollExtent,
        clearTop: _clearTop,
        clearBottom: _clearBottom,
        tops: [
          for (final block in page?.blocks ?? <PageBlock>[])
            if (_boxOf(block.id) case final box?)
              box.localToGlobal(Offset.zero).dy + scroll.offset,
        ],
        show: show,
      ),
    );
  }

  Future<void> _glide(double to) async {
    if ((to - scroll.offset).abs() < 1) return;
    _gliding = true;
    try {
      await scroll.glide(to, motion(context, 360));
    } finally {
      _gliding = false;
    }
  }

  Future<void> _clearForWords(String? line) async {
    await WidgetsBinding.instance.endOfFrame;
    if (!mounted || !scroll.hasClients) return;
    final position = scroll.position;
    final left = position.maxScrollExtent - _foot(context) - scroll.offset;
    final near = left <= position.viewportDimension;
    final working = line ?? (near ? page?.blocks.lastOrNull?.id : null);
    if (working != null) await _bring([working]);
  }

  void _turnNote() {
    final note = live?.note;
    if (note == null || !mounted) return;
    if (ModalRoute.of(context)?.isCurrent == false) return;
    note
      ..settled = (() =>
          _settling?.future ?? Future<Sight?>.value(Sight.showing))
      ..turn(
        writer.born && page != null
            ? (page: writer.id, block: block?.id ?? asked)
            : null,
      );
  }

  Future<void> _talk() async {
    final live = this.live;
    if (live == null) return;
    Haptics.press();
    _learned();
    final line = switch (block) {
      final held? when held.typed && held.text.trim().isEmpty => null,
      final held => held?.id,
    };
    if (typing) _done();
    if (line != null) setState(() => asked = line);
    if (live.active) {
      if (line == null) {
        live.expand();
      } else {
        unawaited(_clearForWords(line));
      }
      return;
    }
    if (_calling) return;
    _calling = true;
    try {
      final there = await writer.bear();
      if (!mounted) return;
      if (!there) return toast(context, context.words.composerLost);
      final about = page?.card.book;
      final book = about == null ? null : await widget.doors.book(about);
      if (!mounted) return;
      _turnNote();
      live.startOnPage(context, book);
      unawaited(_clearForWords(line));
    } finally {
      _calling = false;
    }
  }

  void _greet() {
    final live = this.live;
    if (_greeted || live == null || !live.reachable || live.active) return;
    if (typing || !writer.born || (page?.blocks.isEmpty ?? true)) return;
    _greeted = true;
    unawaited(
      widget.doors.session.pages.greet().then((first) {
        if (first && mounted && !typing && !live.active) {
          setState(() => _hinting = true);
        }
      }),
    );
  }

  void _learned() {
    if (_hinting) setState(() => _hinting = false);
    _greeted = true;
    unawaited(widget.doors.session.pages.greet());
  }

  static bool _same(List<String> a, List<String> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }

  void _refill(String text, List<Mark> marks) {
    final before = pen.words;
    var tail = 0;
    final most = math.min(before.length, text.length);
    while (tail < most &&
        before.codeUnitAt(before.length - 1 - tail) ==
            text.codeUnitAt(text.length - 1 - tail)) {
      tail++;
    }
    pen.load(text, marks, caret: text.length - tail, guarded: guarded);
  }

  void _writeTitle([int? caret]) {
    _hand++;
    if (_hinting) _learned();
    _sweep(_title);
    final title = page?.title ?? '';
    pen.load(title, const [], caret: caret, guarded: guarded);
    writer.hold(null);
    setState(() => current = _title);
    _grab();
  }

  void _write(String id, [int? caret]) {
    final next = page?.block(id);
    if (next == null) return;
    asked = null;
    _hand++;
    if (_hinting) _learned();
    if (current != id) _sweep(id);
    writer.hold(next.typed ? id : null);
    if (next.typed) {
      pen.load(next.text, next.marks, caret: caret, guarded: guarded);
      setState(() => current = id);
      _grab();
    } else {
      setState(() => current = id);
      focus.unfocus();
    }
  }

  void _grab() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || current == null) return;
      if (!focus.hasFocus) {
        focus.requestFocus();
      } else {
        PenField.stateOf(penKey)?.requestKeyboard();
      }
      _follow();
    });
  }

  void _follow() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (mounted && pen.selection.isValid) {
      PenField.stateOf(penKey)?.bringIntoView(pen.selection.extent);
    }
  });

  void _sweep(String? going) {
    final left = block;
    if (left == null || left.id == going) return;
    if (left.typed &&
        left.text.trim().isEmpty &&
        left.kind != LineKind.prompt &&
        (page?.blocks.length ?? 0) > 1) {
      current = null;
      writer.act([RemoveBlock(left.id)], quiet: true);
    }
  }

  void _done() {
    _sweep(null);
    focus.unfocus();
    writer.hold(null);
    if (mounted) setState(() => current = null);
  }

  void _typed(String words) {
    _learned();
    if (current == _title) return writer.rename(words);
    final now = block;
    if (now == null) return;
    final next = now.written(words);
    pen.marks = next.marks;
    writer.write(next);
  }

  void _apply(Edit edit) {
    if (edit.steps.isEmpty && edit.caret == null) return;
    final caret = edit.caret;
    writer.hold(null);
    if (caret == null) {
      final at = page?.at(current ?? '') ?? -1;
      final before = at > 0 ? page!.blocks[at - 1].id : null;
      current = null;
      writer.act(edit.steps);
      if (before != null) _write(before);
      return;
    }
    current = null;
    writer.act(edit.steps);
    _write(caret.block, caret.offset);
  }

  void _back() {
    final now = page;
    final at = current;
    if (now == null || at == null || at == _title) return;
    if (now.at(at) == 0 && block?.kind == LineKind.paragraph) {
      return _writeTitle();
    }
    _apply(joinBack(now, at));
  }

  void _lines(String written) {
    final now = page;
    final at = current;
    if (now == null || at == null) return;
    if (at == _title) {
      final title = written.split(RegExp(r'[\r\n]+'));
      writer.rename(title.join(' ').trim());
      return _begin();
    }
    final held = block;
    if (held == null) return;
    final broken = written.split(RegExp(r'\r\n|\r|\n'));
    final typedOne =
        broken.length == 2 && broken.join().length == held.text.length;
    _apply(
      typedOne
          ? breakLine(now, at, broken.first.length, freshId())
          : pasteLines(now, at, written, freshId),
    );
  }

  void _begin() {
    final first = page?.blocks.firstOrNull;
    if (first != null && first.typed && first.text.isEmpty) {
      return _write(first.id);
    }
    _insert(PageBlock(id: freshId()), 0);
  }

  void _insert(PageBlock added, int at) {
    final now = page;
    if (now == null) return;
    final left = block;
    final swaps =
        left != null &&
        left.typed &&
        left.text.isEmpty &&
        left.kind == LineKind.paragraph &&
        at == now.at(left.id) + 1;
    current = null;
    writer
      ..hold(null)
      ..act([
        InsertBlock(added, spotOf(now, at)),
        if (swaps) RemoveBlock(left.id),
      ]);
    _write(added.id);
    if (!added.typed) _reveal(added.id);
  }

  void _after(PageBlock added) {
    final now = page;
    if (now == null) return;
    final at = now.at(current ?? '');
    _insert(added, at < 0 ? now.blocks.length : at + 1);
  }

  void _reveal(String id) => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted || !scroll.hasClients) return;
    unawaited(_bring([id]));
  });

  void _change(LineKind kind) {
    final now = block;
    if (now == null || now.kind == kind) return;
    Haptics.selection();
    writer.act([ChangeBlock(plainly(now, kind), now)]);
    _grab();
  }

  void _list() => _change(
    block?.kind == LineKind.list ? LineKind.paragraph : LineKind.list,
  );

  void _ask() => _after(PageBlock(id: freshId(), wire: LineKind.prompt.name));

  Future<void> _quote() async {
    final book = page?.card.book;
    if (book == null) return;
    final chosen = await pickQuote(context, widget.doors.session, book);
    if (chosen != null && mounted) _after(chosen.copy(id: freshId()));
  }

  void _remove(String id) {
    final now = page;
    if (now == null) return;
    final at = now.at(id);
    if (at < 0) return;
    Haptics.set();
    current = null;
    focus.unfocus();
    writer
      ..hold(null)
      ..act([RemoveBlock(id)]);
    showGlassNoticeUndo(context.words.pagesLineDeleted);
  }

  void showGlassNoticeUndo(String label) => toast(
    context,
    label,
    action: (label: context.words.readerUndo, tap: _undo),
  );

  void _shift(List<PageStep> steps, String id) {
    if (steps.isEmpty) return;
    Haptics.selection();
    writer.act(steps);
    _reveal(id);
  }

  Future<void> _undo() async {
    Haptics.press();
    _sweep(null);
    focus.unfocus();
    writer.hold(null);
    setState(() => current = null);
    final result = await writer.undo();
    if (mounted) tellUndone(context, result);
  }

  Future<void> _link() async {
    final now = page;
    if (now == null) return;
    final range = pen.chosen;
    final held = block;
    final target = await pickPage(
      context,
      widget.doors.session,
      except: writer.id,
      book: now.card.book,
    );
    if (target == null || !mounted) return;
    if (held != null && held.typed && range.isValid && !range.isCollapsed) {
      writer.act([
        ChangeBlock(
          held.copy(
            marks: marksOver(
              held.marks,
              held.text.length,
              range.start,
              range.end,
              {'href': '$linkScheme${target.id}'},
            ),
          ),
          held,
        ),
      ]);
      return;
    }
    _after(
      PageBlock(
        id: freshId(),
        wire: target.kind == PageKind.person
            ? LineKind.character.name
            : LineKind.link.name,
        text: target.title,
        fields: {'id': target.id},
      ),
    );
  }

  void _style(String look) {
    final held = block;
    final range = pen.chosen;
    if (held == null || !range.isValid || range.isCollapsed) return;
    writer.act([
      ChangeBlock(
        held.copy(
          marks: marksOver(
            held.marks,
            held.text.length,
            range.start,
            range.end,
            {look: true},
          ),
        ),
        held,
      ),
    ]);
  }

  Future<void> _words(PageBlock held) async {
    final next = await changeWords(
      context,
      held,
      unsent: writer.store.unsentWords,
    );
    if (next != null && mounted) {
      final now = page?.block(held.id);
      if (now != null && !next.says(now)) {
        writer.act([ChangeBlock(next, now)]);
      }
    }
  }

  Future<void> _answer(PageBlock held) async {
    final given = await writeAnswer(
      context,
      held,
      unsent: writer.store.unsentWords,
    );
    if (given == null || !mounted) return;
    final now = page?.block(held.id);
    if (now == null || given == now.answer) return;
    writer.act([
      ChangeBlock(
        now.copy(
          fields: {
            for (final field in now.fields.entries)
              if (field.key != 'answer') field.key: field.value,
            if (given.isNotEmpty) 'answer': given,
          },
        ),
        now,
      ),
    ]);
  }

  Future<void> _visit(PageBlock held) async {
    final spot = held.spot;
    final book = spot?.book ?? page?.card.book;
    if (spot == null || book == null) return;
    _done();
    final opened = await widget.doors.passage(
      book,
      spot.href,
      switch (pictureOf(held)?['quote']) {
        final String quote => quote,
        _ => held.kind == LineKind.picture ? null : held.text,
      },
      at: spot.start,
    );
    if (!opened && mounted) toast(context, context.words.pagesPassageAway);
  }

  Future<void> _open(String id, {String? line}) async {
    await openNotePage(context, widget.doors, id: id, line: line);
    _turnNote();
  }

  void _tapped(PageLook look, PageBlock held, int offset, String? href) {
    if (href != null && !typing) {
      if (href.startsWith(linkScheme)) {
        unawaited(_open(href.substring(linkScheme.length)));
        return;
      }
    }
    if (!typing && held.linked != null && !held.typed) {
      unawaited(_open(held.linked!));
      return;
    }
    Haptics.selection();
    final chosen = current == held.id;
    _write(held.id, offset);
    if ((held.kind == LineKind.picture || held.kind == LineKind.table) &&
        (chosen || !_moving)) {
      if (pictureOf(held) == null) {
        unawaited(_words(held));
      } else {
        _large(held, look);
      }
    }
  }

  void _large(PageBlock held, PageLook look) {
    final ask = widget.doors.ask;
    _done();
    openPictureLarge(
      context,
      held,
      look,
      words: () => unawaited(_words(held)),
      visit: held.spot == null ? null : () => unawaited(_visit(held)),
      ask: ask == null || page == null
          ? null
          : () => unawaited(_askAbout(ask, pictureAsked(context, page!, held))),
    );
  }

  Future<void> _askAbout(AskAbout ask, ChatAttachment about) async {
    final id = about.book;
    final book = id == null ? null : await widget.doors.book(id);
    if (mounted) ask(book, null, about: about);
  }

  bool get _moving => carried != null;

  Future<void> _menu(BuildContext anchor, PageBlock held) async {
    final now = page;
    if (now == null) return;
    final w = context.words;
    final at = now.at(held.id), last = now.blocks.length - 1;
    final listed = held.kind?.listed ?? false;
    final choice = await showGlassMenu<_Move>(
      anchor,
      dismiss: w.commonClose,
      items: [
        if (at > 0) GlassMenuItem(_Move.up, w.pagesMoveUp, Icons.arrow_upward),
        if (at < last)
          GlassMenuItem(_Move.down, w.pagesMoveDown, Icons.arrow_downward),
        if (at > 1)
          GlassMenuItem(_Move.top, w.pagesMoveTop, Icons.vertical_align_top),
        if (at < last - 1)
          GlassMenuItem(_Move.end, w.pagesMoveEnd, Icons.vertical_align_bottom),
        if (listed && held.depth < 4 && at > 0)
          GlassMenuItem(
            _Move.inward,
            w.pagesIndent,
            Icons.format_indent_increase,
          ),
        if (held.depth > 0)
          GlassMenuItem(
            _Move.outward,
            w.pagesOutdent,
            Icons.format_indent_decrease,
          ),
        null,
        if (held.kind == LineKind.picture || held.kind == LineKind.table)
          GlassMenuItem(_Move.words, w.pagesChangeWords, Icons.edit_outlined),
        if (held.kind == LineKind.prompt)
          GlassMenuItem(
            _Move.answer,
            held.answer.isEmpty ? w.pagesAnswer : w.pagesChangeAnswer,
            Icons.edit_outlined,
          ),
        if (held.linked != null && !held.typed)
          GlassMenuItem(_Move.open, w.pagesOpenPage, Icons.open_in_new)
        else if (held.spot != null)
          GlassMenuItem(
            _Move.open,
            w.pagesOpenPassage,
            Icons.menu_book_outlined,
          ),
        GlassMenuItem(_Move.link, w.pagesLink, Icons.link),
        GlassMenuItem(
          _Move.delete,
          w.pagesDeleteLine,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
    if (choice == null || !mounted) return;
    _do(choice, held.id);
  }

  void _do(_Move choice, String id) {
    final now = page;
    final held = now?.block(id);
    if (now == null || held == null) return;
    void nest(int by) => writer.act([
      ChangeBlock(held.copy(depth: math.max(0, held.depth + by)), held),
    ]);
    switch (choice) {
      case _Move.up:
        _shift(movedBy(now, id, -1), id);
      case _Move.down:
        _shift(movedBy(now, id, 1), id);
      case _Move.top:
        _shift(movedTo(now, id, 0), id);
      case _Move.end:
        _shift(movedTo(now, id, now.blocks.length - 1), id);
      case _Move.inward:
        nest(1);
      case _Move.outward:
        nest(-1);
      case _Move.link:
        unawaited(_link());
      case _Move.open:
        held.linked == null
            ? unawaited(_visit(held))
            : unawaited(_open(held.linked!));
      case _Move.answer:
        unawaited(_answer(held));
      case _Move.words:
        unawaited(_words(held));
      case _Move.delete:
        _remove(id);
    }
  }

  Future<void> _more(BuildContext anchor) async {
    final w = context.words;
    final ask = widget.doors.ask;
    final kind = page?.card.kind;
    final choice = await showGlassMenu<VoidCallback>(
      anchor,
      dismiss: w.commonClose,
      items: [
        if (writer.canRedo)
          GlassMenuItem(writer.redo, w.pagesRedo, Icons.redo_rounded),
        if (ask != null && page?.card.book != null)
          GlassMenuItem(
            () => unawaited(_talkAbout(ask)),
            w.pagesTalk,
            Icons.chat_bubble_outline,
          ),
        if (kind != null && (page?.card.kindCanChange ?? false))
          GlassMenuItem.submenu(w.pagesAbout, pageIcon(kind), [
            for (final one in PageKind.values)
              if (one != PageKind.book)
                GlassMenuItem(
                  () => _recast(one),
                  one == PageKind.page
                      ? w.pagesAboutAnything
                      : kindLabel(w, one),
                  pageIcon(one),
                  checked: one == kind,
                ),
          ]),
        GlassMenuItem(
          () => unawaited(_deletePage()),
          w.pagesDeletePage,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
    if (choice != null && mounted) choice();
  }

  Future<void> _talkAbout(AskAbout ask) async {
    final about = context.words.pagesTalkAbout(page!.title);
    final book = await widget.doors.book(page!.card.book!);
    if (mounted && book != null) ask(book, about);
  }

  void _recast(PageKind kind) {
    if (page?.card.kind == kind) return;
    Haptics.selection();
    writer.act([KindPage(kind)]);
  }

  Future<void> _deletePage() async {
    final navigator = Navigator.of(context);
    final desk = widget.doors.session.pages;
    _done();
    if (!writer.born) {
      writer.discard();
      navigator.pop();
      return;
    }
    try {
      final change = await desk.delete(writer);
      if (mounted) navigator.pop(change);
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
  }

  final _keys = <String, GlobalKey>{};
  GlobalKey _keyOf(String id) => _keys[id] ??= GlobalKey();

  EdgeInsets _room(BuildContext context) {
    final keys = MediaQuery.viewInsetsOf(context).bottom;
    return EdgeInsets.only(
      top: MediaQuery.paddingOf(context).top + 84,
      bottom: math.max(keys, MediaQuery.paddingOf(context).bottom) + 108,
      left: 20,
      right: 20,
    );
  }

  List<ContextMenuButtonItem> _choices(EditableTextState field) {
    final range = pen.chosen;
    if (current == _title || !range.isValid || range.isCollapsed) {
      return const [];
    }
    final w = context.words;
    ContextMenuButtonItem item(String label, VoidCallback run) =>
        ContextMenuButtonItem(
          label: label,
          onPressed: () {
            field.hideToolbar();
            run();
          },
        );
    return [
      item(w.pagesBold, () => _style('bold')),
      item(w.pagesItalic, () => _style('italic')),
      item(w.pagesLink, () => unawaited(_link())),
    ];
  }

  Widget _pen(PageLook look, LineKind? kind) => PenField(
    key: const ValueKey('pen'),
    fieldKey: penKey,
    pen: pen,
    focus: focus,
    look: current == _title ? look.titlePen : look.pen(kind),
    changed: _typed,
    back: _back,
    lines: _lines,
    room: _room(context),
    most: current == _title ? PageCard.longest : PageBlock.longest,
    label: current == _title ? context.words.pagesHintTitle : null,
    menu: _choices,
  );

  Widget _line(BuildContext context, PageLook look, int index) {
    final now = page!;
    final held = now.blocks[index];
    final chosen = current == held.id || asked == held.id;
    final writing = current == held.id;
    final lit = !typing || chosen;
    final prompt = held.kind == LineKind.prompt;
    final w = context.words;
    final line = PageLine(
      session: widget.doors.session,
      page: now,
      index: index,
      look: look,
      link: look.accent,
      pen: writing && held.typed ? _pen(look, held.kind) : null,
      landing: _land(held, look),
      tap: writing && held.typed
          ? null
          : (offset, href) => _tapped(look, held, offset, href),
      check: () {
        Haptics.selection();
        writer.act([
          ChangeBlock(
            held.copy(fields: {...held.fields, 'checked': !held.checked}),
            held,
          ),
        ]);
      },
      answer: () => unawaited(_answer(held)),
      visit: held.spot == null ? null : () => unawaited(_visit(held)),
    );
    final dressed = AnimatedOpacity(
      opacity: lit ? 1 : .3,
      duration: motion(context, 300),
      child: AnimatedContainer(
        key: _keyOf(held.id),
        duration: motion(context, 300),
        margin: EdgeInsets.only(
          left: 10,
          right: 10,
          top: switch (held.kind) {
            LineKind.heading => 14,
            LineKind.prompt || LineKind.callout => 8,
            LineKind.passage => 6,
            _ => 0,
          },
          bottom: switch (held.kind) {
            LineKind.prompt || LineKind.callout => 12,
            LineKind.passage || LineKind.picture || LineKind.table => 12,
            LineKind.list || LineKind.ordered || LineKind.checklist => 1,
            _ => 6,
          },
        ),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(
            prompt ? UiCorner.group : UiCorner.card,
          ),
          color: chosen && !prompt
              ? look.tone.ink.withValues(alpha: look.paper ? .055 : .08)
              : look.tone.ink.withValues(alpha: 0),
          border: Border.all(
            strokeAlign: BorderSide.strokeAlignOutside,
            color: look.tone.ink.withValues(alpha: chosen && !prompt ? .15 : 0),
          ),
        ),
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Padding(
              padding: prompt
                  ? const EdgeInsets.symmetric(horizontal: 6)
                  : EdgeInsets.fromLTRB(10, 5, switch (held.kind) {
                      LineKind.picture || LineKind.divider => 10,
                      _ => _Grip.room,
                    }, 6),
              child: switch (WholeBook.about(held)) {
                final about? => _about(
                  look,
                  about.names,
                  _placeOf(now, held, about.chapter),
                  line,
                ),
                null => line,
              },
            ),
            if (writing)
              PositionedDirectional(
                end: prompt ? 2 : 0,
                top: 0,
                child: _Grip(
                  index,
                  look.tone.ink,
                  label: w.pagesMoveLine,
                  menu: (anchor) => unawaited(_menu(anchor, held)),
                ),
              )
            else if (held.byAgent)
              PositionedDirectional(
                end: prompt ? 14 : 6,
                top: prompt ? 12 : 14,
                child: Semantics(
                  label: w.pagesByWordPerch,
                  child: Container(
                    width: 7,
                    height: 7,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: look.second,
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
    final acting = Semantics(
      container: true,
      customSemanticsActions: {
        if (index > 0)
          CustomSemanticsAction(label: w.pagesMoveUp): () =>
              _do(_Move.up, held.id),
        if (index < now.blocks.length - 1)
          CustomSemanticsAction(label: w.pagesMoveDown): () =>
              _do(_Move.down, held.id),
        CustomSemanticsAction(label: w.pagesDeleteLine): () =>
            _do(_Move.delete, held.id),
      },
      child: LineReach(
        write: writing && held.typed
            ? null
            : () => _tapped(look, held, held.text.length, null),
        child: Settle(
          places,
          held.id,
          child: _landing.containsKey(held.id) && _landing[held.id] == null
              ? _Appear(key: ValueKey(held.text), child: dressed)
              : dressed,
        ),
      ),
    );
    return KeyedSubtree(
      key: ValueKey(held.id),
      child: writing
          ? acting
          : ReorderableDelayedDragStartListener(index: index, child: acting),
    );
  }

  String? _placeOf(NotePage page, PageBlock held, int? chapter) =>
      chapterSpoken(
        context.words,
        chapter,
        held.chapter == chapter ? page.chapterTitles[held.id] : null,
      );

  Widget _about(
    PageLook look,
    List<String> names,
    String? place,
    Widget line,
  ) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    mainAxisSize: MainAxisSize.min,
    children: [
      Text(
        [...names, ?place].join(', '),
        style: type(14, height: 1.4, color: look.soft),
      ),
      line,
    ],
  );

  Widget? _land(PageBlock held, PageLook look) {
    final words = _landing[held.id];
    if (words == null) return null;
    final style = look.pen(held.kind).style;
    return Padding(
      padding: const EdgeInsets.only(right: penEnd),
      child: SpokenLine(
        held.text,
        tint: look.tint,
        arrival: words,
        style: style,
        strut: penStrut(style),
        onSettled: () => setState(() => _landing.remove(held.id)),
      ),
    );
  }

  Widget _lift(Widget child, int index, Animation<double> drag) =>
      AnimatedBuilder(
        animation: drag,
        child: child,
        builder: (context, child) {
          final t = Curves.easeOutCubic.transform(drag.value);
          final tone = Tones.of(this.context);
          return ToneScope(
            tone,
            child: Transform.scale(
              scale: MediaQuery.disableAnimationsOf(context) ? 1 : 1 + .02 * t,
              child: DecoratedBox(
                decoration: ShapeDecoration(
                  shape: _Inset(
                    RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(18),
                      side: BorderSide(
                        color: tone.ink.withValues(alpha: .16 * t),
                      ),
                    ),
                  ),
                  color: Color.lerp(
                    tone.navigationCanvas.withValues(alpha: 0),
                    Color.alphaBlend(
                      tone.ink.withValues(alpha: tone == Tones.paper ? 0 : .1),
                      tone == Tones.paper
                          ? const Color(0xfffffdf8)
                          : tone.navigationCanvas,
                    ),
                    t,
                  ),
                  shadows: [
                    BoxShadow(
                      color: Colors.black.withValues(
                        alpha: (tone == Tones.paper ? .22 : .7) * t,
                      ),
                      blurRadius: 40,
                      spreadRadius: -8,
                      offset: Offset(0, 22 * t),
                    ),
                  ],
                ),
                child: Material(type: MaterialType.transparency, child: child),
              ),
            ),
          );
        },
      );

  void _start(int index) {
    Haptics.press();
    _hand++;
    _learned();
    final id = page!.blocks[index].id;
    focus.unfocus();
    writer.hold(null);
    setState(() {
      carried = id;
      current = null;
    });
  }

  void _drop(int from, int to) {
    final now = page!;
    writer.act(movedTo(now, now.blocks[from].id, to));
  }

  void _end(int to) {
    final id = carried;
    if (id == null) return;
    Haptics.selection();
    final now = page;
    final unmoved = now != null && now.at(id) == to.clamp(0, now.blocks.length);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      setState(() {
        carried = null;
        if (unmoved && page?.block(id)?.typed == false) current = id;
      });
    });
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: focus,
    builder: (context, _) => BookTint(
      widget.doors.session,
      page?.card.book,
      (context, tint) => _build(context, PageLook.of(context, tint)),
    ),
  );

  Widget _build(BuildContext context, PageLook look) {
    final now = page;
    final edge = MediaQuery.paddingOf(context);
    final keys = MediaQuery.viewInsetsOf(context).bottom;
    final w = context.words;
    pen.link = look.accent;
    final top = edge.top + 8;
    final beside = BesideList.of(context) != null;
    final side = beside || !displayOf(context).roomy
        ? 0.0
        : math.max<double>(0, (MediaQuery.sizeOf(context).width - _column) / 2);
    Widget room(Widget sliver) => SliverPadding(
      padding: EdgeInsets.symmetric(horizontal: side),
      sliver: sliver,
    );
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _turnNote();
      if (mounted) _greet();
    });
    return PopScope(
      onPopInvokedWithResult: (left, _) {
        if (left) focus.unfocus();
      },
      child: Scaffold(
        backgroundColor: beside
            ? Colors.transparent
            : look.tone.navigationCanvas,
        resizeToAvoidBottomInset: false,
        body: Stack(
          fit: StackFit.expand,
          children: [
            NotesLight(
              widget.doors.session,
              now?.card.book,
              strength: typing ? .32 : .5,
            ),
            SafeArea(
              top: false,
              bottom: false,
              minimum: EdgeInsets.symmetric(horizontal: beside ? 12 : 0),
              child: Stack(
                fit: StackFit.expand,
                children: [
                  if (now == null)
                    _away(context, look)
                  else
                    SpokenTurn(
                      2,
                      child: GestureDetector(
                        behavior: HitTestBehavior.translucent,
                        excludeFromSemantics: true,
                        onTap: _below,
                        child: NotificationListener<ScrollNotification>(
                          onNotification: (moved) {
                            if (moved.depth != 0) return false;
                            if (moved is UserScrollNotification) {
                              _hand++;
                              _scrolled = DateTime.now();
                            } else if (moved is ScrollEndNotification) {
                              _look();
                            }
                            return false;
                          },
                          child: ClearTop(
                            clock: edge.top,
                            child: CustomScrollView(
                              controller: scroll,
                              physics: const AlwaysScrollableScrollPhysics(
                                parent: BouncingScrollPhysics(),
                              ),
                              slivers: [
                                SliverToBoxAdapter(
                                  child: Padding(
                                    padding: EdgeInsets.fromLTRB(
                                      76,
                                      top,
                                      124,
                                      0,
                                    ),
                                    child: ConstrainedBox(
                                      constraints: const BoxConstraints(
                                        minHeight: 44,
                                      ),
                                      child: BookPlace(widget.doors, now.card),
                                    ),
                                  ),
                                ),
                                room(
                                  SliverToBoxAdapter(
                                    child: _titleLine(context, look, now),
                                  ),
                                ),
                                if (writer.trouble case final trouble?)
                                  room(
                                    SliverToBoxAdapter(
                                      child: _trouble(context, look, trouble),
                                    ),
                                  ),
                                if (now.blocks.isEmpty)
                                  room(
                                    SliverToBoxAdapter(child: _firstLine(look)),
                                  )
                                else
                                  room(
                                    SliverReorderableList(
                                      itemCount: now.blocks.length,
                                      findChildIndexCallback: (key) {
                                        return switch (key) {
                                          GlobalObjectKey(
                                            value: ValueKey<String>(
                                              value: final id,
                                            ),
                                          ) ||
                                          ValueKey<String>(value: final id) =>
                                            now.at(id) < 0 ? null : now.at(id),
                                          _ => null,
                                        };
                                      },
                                      itemBuilder: (context, i) =>
                                          _line(context, look, i),
                                      proxyDecorator: _lift,
                                      onReorderStart: _start,
                                      onReorderItem: _drop,
                                      onReorderEnd: _end,
                                    ),
                                  ),
                                if (now.linkedFrom.isNotEmpty && !typing)
                                  room(
                                    SliverToBoxAdapter(
                                      child: _linked(context, look, now),
                                    ),
                                  ),
                                if (now.pairs.isNotEmpty && !typing)
                                  room(
                                    SliverToBoxAdapter(
                                      child: Padding(
                                        padding: const EdgeInsets.fromLTRB(
                                          UiEdge.page,
                                          30,
                                          UiEdge.page,
                                          0,
                                        ),
                                        child: PagePairs(
                                          writer,
                                          look: look,
                                          open: (page, line) => unawaited(
                                            _open(page, line: line),
                                          ),
                                        ),
                                      ),
                                    ),
                                  ),
                                SliverToBoxAdapter(child: _lastSpace(context)),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                  Positioned(
                    top: top,
                    left: 16,
                    child: SpokenTurn(
                      0,
                      child: GlassSurface(
                        overArtwork: true,
                        child: circle(
                          w.commonBack,
                          Icons.chevron_left,
                          () => Navigator.of(context).maybePop(),
                          flat: true,
                        ),
                      ),
                    ),
                  ),
                  if (now != null)
                    Positioned(
                      top: top,
                      right: 16,
                      child: SpokenTurn(
                        1,
                        child: GlassSurface(
                          overArtwork: true,
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Opacity(
                                opacity: writer.canUndo ? 1 : .36,
                                child: Semantics(
                                  enabled: writer.canUndo,
                                  child: circle(
                                    w.readerUndo,
                                    Icons.undo_rounded,
                                    () {
                                      if (writer.canUndo) unawaited(_undo());
                                    },
                                    flat: true,
                                  ),
                                ),
                              ),
                              Builder(
                                builder: (anchor) => circle(
                                  w.pagesMore,
                                  Icons.more_horiz,
                                  () => unawaited(_more(anchor)),
                                  flat: true,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  if (now != null) _toolbar(context, keys, edge.bottom),
                  if (live case final live? when now != null && live.reachable)
                    PageTalk(
                      live,
                      key: talking,
                      tap: () => unawaited(_talk()),
                      keys: keys,
                      safe: edge.bottom,
                      typing: typing,
                      tools: typing && current != _title,
                      chosen: asked != null,
                      hint: _hinting,
                      missed: switch (_missed) {
                        null => null,
                        (sight: final sight, added: final added) => (
                          label: switch ((sight, added)) {
                            (Sight.above, true) => w.pagesAddedAbove,
                            (Sight.above, false) => w.pagesChangedAbove,
                            (_, true) => w.pagesAddedBelow,
                            (_, false) => w.pagesChangedBelow,
                          },
                          up: sight == Sight.above,
                          go: _visitMissed,
                        ),
                      },
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _lastSpace(BuildContext context) => SizedBox(
    height: _foot(context),
    child: typing
        ? null
        : Align(
            alignment: Alignment.topCenter,
            child: Semantics(
              button: true,
              label: context.words.pagesHintLine,
              onTap: _below,
              child: const SizedBox(width: double.infinity, height: 48),
            ),
          ),
  );

  void _below() {
    if (typing) return _done();
    final last = page?.blocks.lastOrNull;
    if (last != null && last.typed && last.kind != LineKind.prompt) {
      return _write(last.id);
    }
    _insert(PageBlock(id: freshId()), page?.blocks.length ?? 0);
  }

  Widget _titleLine(BuildContext context, PageLook look, NotePage now) {
    final chosen = current == _title;
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 18, 17, 14),
      child: AnimatedOpacity(
        opacity: !typing || chosen ? 1 : .3,
        duration: motion(context, 300),
        child: chosen
            ? _pen(look, null)
            : Semantics(
                header: true,
                child: LineReach(
                  write: () => _writeTitle(now.title.length),
                  child: StillWords(
                    now.title,
                    const [],
                    look.titlePen,
                    link: look.accent,
                    tap: (offset, _) {
                      Haptics.selection();
                      _writeTitle(offset);
                    },
                  ),
                ),
              ),
      ),
    );
  }

  Widget _firstLine(PageLook look) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 5, 17, 6),
    child: AnimatedOpacity(
      opacity: typing ? .3 : 1,
      duration: motion(context, 300),
      child: LineReach(
        write: _begin,
        child: StillWords(
          '',
          const [],
          look.pen(null),
          link: look.accent,
          tap: (_, _) => _begin(),
        ),
      ),
    ),
  );

  Widget _trouble(BuildContext context, PageLook look, PageTrouble trouble) {
    final w = context.words;
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 12),
      child: Semantics(
        liveRegion: true,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              switch (trouble) {
                PageTrouble.waiting =>
                  displayOf(context).roomy
                      ? w.widePagesSavedHere
                      : w.pagesSavedHere,
                PageTrouble.full =>
                  displayOf(context).roomy ? w.widePagesFull : w.pagesFull,
                PageTrouble.crowded =>
                  displayOf(context).roomy
                      ? w.widePagesCrowded
                      : w.pagesCrowded,
                PageTrouble.refused =>
                  displayOf(context).roomy
                      ? w.widePagesNotSaved
                      : w.pagesNotSaved,
                PageTrouble.unkept => w.pagesNotKept,
              },
              style: type(
                15,
                height: 1.36,
                color: trouble == PageTrouble.waiting
                    ? look.soft
                    : look.tone.notice,
              ),
            ),
            if (trouble != PageTrouble.waiting)
              Press(
                w.commonTryAgain,
                writer.again,
                ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 44),
                  child: Align(
                    alignment: AlignmentDirectional.centerStart,
                    widthFactor: 1,
                    child: text(
                      w.commonTryAgain,
                      15,
                      weight: FontWeight.w600,
                      color: look.tone.accent,
                    ),
                  ),
                ),
                grow: false,
                radius: 8,
              ),
          ],
        ),
      ),
    );
  }

  Widget _linked(BuildContext context, PageLook look, NotePage now) {
    final seen = <String>{};
    final from = [
      for (final link in now.linkedFrom)
        if (seen.add(link.page)) link,
    ];
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 30, UiEdge.page, 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            child: Text(
              context.words.pagesLinkedFrom,
              style: look.style(LineKind.heading),
            ),
          ),
          gap(6),
          for (final link in from)
            Press(
              link.title,
              () => unawaited(_open(link.page)),
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 48),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        link.title.isEmpty
                            ? context.words.pagesUntitled
                            : link.title,
                        style: type(17, height: 1.3, color: look.tone.ink),
                      ),
                    ),
                    WpGlyph(Icons.chevron_right, size: 18, color: look.soft),
                  ],
                ),
              ),
              grow: false,
              radius: 8,
            ),
        ],
      ),
    );
  }

  Widget _toolbar(BuildContext context, double keys, double safe) {
    final shown = typing && current != _title;
    final low = keys > 0 ? keys + 8 : math.max<double>(safe, 10) + 8;
    return AnimatedPositioned(
      duration: motion(context, 260),
      curve: curve,
      left: 12,
      right: 12,
      bottom: shown ? low : low - 24,
      child: IgnorePointer(
        ignoring: !shown,
        child: ExcludeSemantics(
          excluding: !shown,
          child: FadedGlass.towards(
            shown ? 1 : 0,
            duration: motion(context, 200),
            child: SpokenTurn(
              3,
              child: TextFieldTapRegion(
                child: PageTools(
                  block: block,
                  change: _change,
                  list: _list,
                  quote: page?.card.book == null
                      ? null
                      : () => unawaited(_quote()),
                  ask: _ask,
                  remove: block == null ? null : () => _remove(block!.id),
                  done: _done,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _away(BuildContext context, PageLook look) {
    final w = context.words;
    if (writer.state == PageState.loading) {
      return Center(
        child: Semantics(
          label: w.commonLoading,
          child: const CircularProgressIndicator.adaptive(),
        ),
      );
    }
    final gone = writer.state == PageState.gone;
    return Center(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 44),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            text(
              gone ? w.pagesGone : w.pagesUnread,
              18,
              height: 1.4,
              align: TextAlign.center,
              color: look.soft,
            ),
            if (!gone) ...[
              gap(10),
              TextButton(
                onPressed: () => unawaited(writer.refresh()),
                child: text(
                  w.commonTryAgain,
                  17,
                  weight: FontWeight.w600,
                  color: look.tone.accent,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _Appear extends StatelessWidget {
  const _Appear({required this.child, super.key});
  final Widget child;
  static const rise = 10.0;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: motion(context, 480),
    curve: curve,
    child: child,
    builder: (context, t, child) => Opacity(
      opacity: t,
      child: Transform.translate(
        offset: Offset(0, rise * (1 - t)),
        child: child,
      ),
    ),
  );
}

class _Grip extends StatelessWidget {
  const _Grip(this.index, this.ink, {required this.label, required this.menu});
  final int index;
  final Color ink;
  final String label;
  final ValueChanged<BuildContext> menu;

  static const _bars = Size(17, 8);
  static const _edge = 10.0;
  static const room = 32.0;

  @override
  Widget build(BuildContext context) => TextFieldTapRegion(
    child: LineReach(
      write: () => menu(context),
      child: Semantics(
        button: true,
        label: label,
        onTap: () => menu(context),
        excludeSemantics: true,
        child: ReorderableDragStartListener(
          index: index,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => menu(context),
            child: SizedBox.square(
              dimension: 44,
              child: Align(
                alignment: AlignmentDirectional.centerEnd,
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(end: _edge),
                  child: CustomPaint(size: _bars, painter: _GripPainter(ink)),
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}

class _GripPainter extends CustomPainter {
  const _GripPainter(this.ink);
  final Color ink;

  @override
  void paint(Canvas canvas, Size size) {
    final pen = Paint()
      ..color = ink
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round;
    for (final y in [1.0, size.height - 1]) {
      canvas.drawLine(Offset(1, y), Offset(size.width - 1, y), pen);
    }
  }

  @override
  bool shouldRepaint(_GripPainter old) => old.ink != ink;
}

class _Inset extends ShapeBorder {
  const _Inset(this.shape);
  final OutlinedBorder shape;
  static const _by = EdgeInsets.symmetric(horizontal: 10);

  @override
  EdgeInsetsGeometry get dimensions => EdgeInsets.zero;
  @override
  Path getInnerPath(Rect rect, {TextDirection? textDirection}) =>
      shape.getInnerPath(_by.deflateRect(rect), textDirection: textDirection);
  @override
  Path getOuterPath(Rect rect, {TextDirection? textDirection}) =>
      shape.getOuterPath(_by.deflateRect(rect), textDirection: textDirection);
  @override
  void paint(Canvas canvas, Rect rect, {TextDirection? textDirection}) =>
      shape.paint(canvas, _by.deflateRect(rect), textDirection: textDirection);
  @override
  ShapeBorder scale(double t) => _Inset(shape.scale(t) as OutlinedBorder);
}
