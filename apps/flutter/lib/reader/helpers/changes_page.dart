import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/helpers.dart';
import '../../kit.dart';
import '../components.dart';
import '../front/group_parts.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../settings/phone_rows.dart';
import 'parts.dart';

class HelperChangesPage extends StatefulWidget {
  const HelperChangesPage(this.session, this.id, this.name, {super.key});
  final LibrarySession session;
  final String id, name;

  @override
  State<HelperChangesPage> createState() => _HelperChangesPageState();
}

class _HelperChangesPageState extends State<HelperChangesPage> {
  HelperHistory? _history;
  Object? _problem;
  bool _busy = false;

  HelperDesk get _desk => widget.session.helpers;

  @override
  void initState() {
    super.initState();
    _desk.addListener(_refresh);
    unawaited(_load());
  }

  @override
  void dispose() {
    _desk.removeListener(_refresh);
    super.dispose();
  }

  void _refresh() {
    if (!_busy) unawaited(_load());
  }

  Future<void> _load() async {
    try {
      final found = await _desk.history(widget.id);
      if (!mounted) return;
      setState(() {
        _history = found;
        _problem = null;
      });
    } on Object catch (error) {
      if (mounted) setState(() => _problem = error);
    }
  }

  Future<void> _do(Future<Helper> Function() change, {String? said}) async {
    if (_busy) return;
    _busy = true;
    try {
      await change();
      await _load();
      if (mounted && said != null) toast(context, said);
    } on Object catch (error) {
      if (mounted) toast(context, helperProblem(context, error));
    } finally {
      _busy = false;
    }
  }

  @override
  Widget build(BuildContext context) => PushedPage(
    most: helperColumn,
    ReachTop(
      heading: HelperTop(
        GroupTop(context.words.helpersChanges, edge: HelperTop.edge(context)),
      ),
      (context, status) => HelperRoom(
        (context, side) => ListView(
          clipBehavior: Clip.none,
          padding: EdgeInsets.fromLTRB(
            side,
            status + 6,
            side,
            PhoneChrome.clearanceOf(context) + 24,
          ),
          children: [
            ListTitle(context.words.helpersChanges, widget.name),
            ...switch (_history) {
              final history? => _shown(context, history),
              null => [
                switch (_problem) {
                  final error? => Notice(
                    helperProblem(context, error),
                    retry: _load,
                  ),
                  null => const FrontWaiting([90, 90, 90]),
                },
              ],
            },
          ],
        ),
      ),
    ),
  );

  List<Widget> _shown(BuildContext context, HelperHistory history) {
    final words = context.words;
    return [
      FrontHeading(words.helpersDid),
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: PhoneGroup([
          for (final run in history.runs)
            _RunRow(
              widget.session,
              run,
              () => unawaited(
                _do(
                  () => _desk.takeBack(widget.id, run.id),
                  said: run.told ? words.helpersToldStays : null,
                ),
              ),
            ),
          if (history.runs.isEmpty) PhoneRow(words.helpersDidNothingYet),
        ]),
      ),
      if (history.versions.length > 1) ...[
        FrontHeading(words.helpersWas),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          child: PhoneGroup([
            for (final version in history.versions)
              _VersionRow(
                version,
                () => unawaited(
                  _do(
                    () => _desk.change(
                      widget.id,
                      HelperEdit(backTo: version.version),
                    ),
                  ),
                ),
              ),
          ]),
        ),
      ],
    ];
  }
}

class _Entry extends StatelessWidget {
  const _Entry(
    this.when,
    this.words, {
    this.cover,
    this.act,
    this.note,
    this.dim = false,
  });
  final String when, words;
  final String? note;
  final Widget? cover;
  final (String, VoidCallback)? act;
  final bool dim;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 14),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 14,
      children: [
        ?cover,
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              MergeSemantics(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(when, PhoneText.note.size, color: quiet(context)),
                    gap(3),
                    text(
                      words,
                      PhoneText.body.size,
                      tracking: -.3,
                      height: 1.32,
                      color: dim ? quiet(context) : Tones.of(context).ink,
                    ),
                    if (note case final line?) ...[
                      gap(3),
                      text(line, PhoneText.second.size, color: quiet(context)),
                    ],
                  ],
                ),
              ),
              if (act case (final String name, final VoidCallback run)) ...[
                Press(
                  name,
                  run,
                  Container(
                    constraints: const BoxConstraints(minHeight: 44),
                    alignment: AlignmentDirectional.centerStart,
                    child: text(
                      name,
                      PhoneText.body.size,
                      weight: FontWeight.w500,
                      tracking: -.3,
                      color: Tones.of(context).accent,
                    ),
                  ),
                  radius: UiCorner.small,
                  grow: false,
                ),
              ],
            ],
          ),
        ),
      ],
    ),
  );
}

class _RunRow extends StatelessWidget {
  const _RunRow(this.session, this.run, this.takeBack);
  final LibrarySession session;
  final HelperRun run;
  final VoidCallback takeBack;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final book = run.books.firstOrNull;
    final did = switch (run.ended) {
      HelperRunEnded.done =>
        run.books.isEmpty
            ? run.message ?? words.helpersDid
            : run.books.map((book) => book.title).join(', '),
      HelperRunEnded.nothing => words.helpersNothingFitted,
      HelperRunEnded.missed => words.helpersMissed,
      HelperRunEnded.waiting => words.helpersWasWaiting,
      HelperRunEnded.failed => words.helpersFailed,
    };
    final undone = run.undo == HelperRunUndo.done;
    return _Entry(
      [run.when, if (run.pressed) words.helpersAsked].join(' · '),
      did,
      note: undone ? words.helpersTakenBack : null,
      dim: undone || run.ended != HelperRunEnded.done,
      cover: book == null
          ? null
          : SeatedCover(session, coverOf(book), 66, widest: 48),
      act: run.undo == HelperRunUndo.possible
          ? (words.helpersTakeBack, takeBack)
          : null,
    );
  }
}

class _VersionRow extends StatelessWidget {
  const _VersionRow(this.version, this.use);
  final HelperVersion version;
  final VoidCallback use;

  @override
  Widget build(BuildContext context) => _Entry(
    version.when,
    version.sentence,
    note: version.now ? context.words.helpersInUse : null,
    act: version.now ? null : (context.words.helpersUseAgain, use),
  );
}
