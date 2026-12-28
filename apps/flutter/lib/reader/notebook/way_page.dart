import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/kept_way.dart';
import '../../domain/notebook/page_sheet.dart';
import '../../domain/notebook_visuals/note_sheet.dart';
import '../../kit.dart';
import '../../ui/notebook/visuals/way_body.dart';
import '../chapter_name.dart' show SpokenPlaces;
import '../components.dart';
import '../i18n/language.dart';
import '../intelligence/connect_here.dart';
import 'doors.dart';
import 'page/frame.dart';
import 'page/look.dart';
import 'page/view.dart' show tellUndone;
import 'visual_words.dart';
import 'way_keeping.dart';

typedef WayBook = ({String id, String title});

class WayPage extends StatefulWidget {
  const WayPage(this.doors, {this.book, super.key});
  final NotesDoors doors;
  final WayBook? book;

  @override
  State<WayPage> createState() => _WayPageState();
}

class _WayPageState extends State<WayPage> {
  late final keeping = WayKeeping(widget.doors.session);

  @override
  void initState() {
    super.initState();
    unawaited(keeping.look());
  }

  @override
  void dispose() {
    keeping.dispose();
    super.dispose();
  }

  Future<void> _told(Future<WayTrouble?> work) async {
    final trouble = await work;
    if (trouble == null || !mounted) return;
    final w = context.words;
    switch (trouble) {
      case WayTrouble.unsaved:
        toast(context, w.pagesWayUnsaved);
      case WayTrouble.full:
        toast(context, w.pagesWayFull);
      case WayTrouble.unshown:
        tellUnmade(context, keeping, w.pagesWayFailed);
    }
  }

  Future<void> _undo() async {
    final result = await keeping.undo();
    if (mounted) tellUndone(context, result);
  }

  SheetNote _sample(ReaderStrings w) => SheetNote(
    id: 'sample',
    title: w.pagesWaySampleTitle,
    points: [
      SheetPoint(
        'one',
        w.pagesWaySampleOne,
        question: w.pagesWaySampleOneAsk,
        heading: w.pagesWaySampleOneName,
      ),
      SheetPoint(
        'two',
        w.pagesWaySampleTwo,
        question: w.pagesWaySampleTwoAsk,
        heading: w.pagesWaySampleTwoName,
      ),
    ],
  );

  NotesWay _way(KeptWay way, ReaderStrings w) {
    final page = way.page, trial = keeping.trial, rule = way.rule(trial?.rule);
    final now = page == null
        ? null
        : pageSheet(page, place: w.placeOf, language: w.language);
    final after = page == null || trial == null
        ? null
        : pageSheet(
            page,
            blocks: trial.blocks,
            place: w.placeOf,
            language: w.language,
          );
    final own = now != null && now.points.length > 1;
    final fresh = keeping.fresh;
    return NotesWay(
      kept: way.layout,
      trying: keeping.trying,
      page: !own
          ? _sample(w)
          : rule == null
          ? after ?? now
          : now,
      own: own,
      tried: own && after != null,
      rules: [for (final rule in way.rules) rule.shown],
      fresh: fresh?.shown,
      canShow: fresh != null && way.canShow(fresh.id),
      trial: rule == null || after == null
          ? null
          : RuleTrial(rule.shown, after, changes: trial!.changes),
      looking: keeping.running,
      changed: keeping.changed,
      followed: keeping.followed,
    );
  }

  String? _bookOf(NoteRule? rule, {required bool only}) =>
      only ? keeping.way?.rule(rule?.id)?.book ?? widget.book?.id : null;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: keeping,
    builder: (context, _) => PageFrame(
      widget.doors,
      title: context.words.notebookLookWay,
      book: keeping.way?.page?.card.book ?? widget.book?.id,
      slivers: (context, look, talk) => [
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(UiEdge.page, 10, UiEdge.page, 0),
          sliver: SliverToBoxAdapter(child: _body(context, look, talk)),
        ),
      ],
    ),
  );

  Widget _body(BuildContext context, PageLook look, VoidCallback? talk) {
    final w = context.words, way = keeping.way, ask = widget.doors.ask;
    if (way == null) {
      return Padding(
        padding: const EdgeInsets.only(top: 40),
        child: keeping.unread
            ? text(w.pagesUnread, 17, height: 1.4, color: look.soft)
            : const Center(child: CircularProgressIndicator.adaptive()),
      );
    }
    return WayBody(
      way: _way(way, w),
      tint: look.tint,
      copy: ReaderNotebookCopy(w),
      book: widget.book?.title,
      look: (layout) => unawaited(_told(keeping.choose(layout))),
      keep: () => unawaited(_told(keeping.keep())),
      leave: () => unawaited(_told(keeping.leave())),
      undo: () => unawaited(_undo()),
      show: (rule) => unawaited(_told(keeping.show(rule.id))),
      add: (words, {required only}) =>
          unawaited(_told(keeping.add(words, _bookOf(null, only: only)))),
      change: (rule, words, {required only}) => unawaited(
        _told(keeping.change(rule.id, words, _bookOf(rule, only: only))),
      ),
      remove: (rule) => unawaited(_told(keeping.remove(rule.id))),
      talk: talk ?? (ask == null ? null : () => ask(null, w.pagesWayAsk)),
    );
  }
}
