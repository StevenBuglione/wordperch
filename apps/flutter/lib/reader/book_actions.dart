import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/adding/facts.dart';
import '../data/adding/shared.dart';
import '../data/api.dart';
import '../data/book_privacy.dart';
import '../data/catalog.dart';
import '../data/lending.dart';
import '../data/remote.dart';
import '../domain/arrival.dart';
import '../kit.dart';
import '../ui/glass_menu.dart';
import '../ui/leave_page.dart';
import '../ui/spoken_return.dart';
import '../ui/whole_label.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'adding/desk.dart';
import 'adding/shared.dart';
import 'book_keep.dart';
import 'book_menu_answers.dart';
import 'collection_chrome.dart';
import 'collections/membership.dart';
import 'components.dart';
import 'download_controls.dart';
import 'finished_parts.dart';
import 'front/couch/add_to.dart';
import 'guest/hand_panel.dart';
import 'i18n/language.dart';
import 'inbox.dart';
import 'intelligence/book_privacy.dart';
import 'library_session.dart';
import 'loan_actions.dart';
import 'remote/desk.dart';
import 'settings/heading.dart';

enum BookMenuResult { finish, returned, about }

typedef BookMenuPage = Future<BookMenuResult?> Function(BuildContext context);
typedef BookMenuDoor = ({String name, IconData icon, VoidCallback open});

Future<Object?> followBookMenu(
  BuildContext context,
  Object? chosen, {
  BuildContext? trigger,
}) async {
  if (chosen is! BookMenuPage) return chosen;
  if (!context.mounted) return null;
  final after = await chosen(context);
  final spoken = trigger ?? context;
  if (after == null && spoken.mounted) unawaited(speakOnReturn(spoken));
  return after;
}

class BookActions extends StatefulWidget {
  const BookActions(
    this.session,
    this.book, {
    this.compact = false,
    this.preview = false,
    this.shared = false,
    this.asked,
    this.answers,
    this.doors = const [],
    super.key,
  });
  final List<BookMenuDoor> doors;
  final BookMenuAnswers? answers;
  final Future<Json>? asked;
  final bool compact, preview, shared;
  final LibrarySession session;
  final CatalogBook book;
  @override
  State<BookActions> createState() => _BookActions();
}

class _Places {
  _Places(BookMenuAnswers answers, {required bool readable})
    : screens = [
        for (final screen in answers.screens)
          if (readable &&
              (answers.waitsFor(screen) || answers.on(screen) != null))
            screen,
      ],
      lends = readable && (!answers.loansKnown || answers.lends),
      keeps = switch (answers.keep) {
        final keep? when readable && _here(answers) =>
          keep.known ? keep.offered : keep.downloads.allowed,
        _ => false,
      },
      keepsHeard = switch (answers.heard) {
        final keep? when readable && _here(answers) =>
          keep.known ? keep.offered : keep.downloads.allowed,
        _ => false,
      };
  final List<PairedScreen> screens;
  final bool lends, keeps, keepsHeard;

  static bool _here(BookMenuAnswers answers) =>
      answers.book.loan == null && answers.loans?.borrowed == null;
}

class _BookActions extends State<BookActions> {
  static const _unanswered = <String, dynamic>{};
  late Future<Json> request =
      widget.asked ?? (widget.compact ? answers.askMarks() : fetch());
  bool busy = false;
  late final shared = SharedBooks(widget.session.api);
  BookMenuAnswers? _own;
  late final BookMenuAnswers answers =
      widget.answers ?? (_own = BookMenuAnswers(widget.session, widget.book));
  late final _Places places = _Places(
    answers,
    readable: !widget.book.unavailable,
  );
  late final String lending = loanLabel(context, answers.loans);

  @override
  void initState() {
    super.initState();
    if (widget.compact && !widget.preview) answers.ask();
  }

  @override
  void dispose() {
    _own?.dispose();
    super.dispose();
  }

  late final remote = RemoteControl(widget.session.api);
  late final devices = remote.live().catchError((Object _) => <RemoteNow>[]);
  Future<void> send(RemoteNow device) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await readOnTv(widget.session, device, widget.book);
      if (mounted) leavePage(context, device);
    } on Object catch (e) {
      if (mounted) {
        setState(() => busy = false);
        toast(
          context,
          e is ApiFailure && e.code == 'display_not_on'
              ? context.words.libraryMenuTvOff(device.name)
              : humanError(e),
        );
      }
    }
  }

  Future<Json> fetch() => widget.session.browse.marks(widget.book.id);

  bool get removable =>
      widget.shared &&
      !widget.preview &&
      widget.session.adding?.ofBook(widget.book.id) == null;

  void open(BookMenuPage page) {
    if (mounted && !busy) Navigator.pop(context, page);
  }

  void removeForAll() {
    final door = shared, book = widget.book.id;
    open(
      (context) async => await removeShared(context, door, book)
          ? BookMenuResult.returned
          : null,
    );
  }

  Future<void> change(Future<void> Function() task) async {
    if (!mounted || busy) return;
    setState(() => busy = true);
    try {
      await holdPage(context, task);
      widget.session.refresh();
      if (mounted) leavePage(context);
    } on Object catch (e) {
      if (mounted) {
        setState(() => busy = false);
        toast(context, humanError(e));
      }
    }
  }

  void restart() {
    final session = widget.session, book = widget.book.id;
    open((context) async {
      final sure = await confirmChange(
        context,
        (words) => words.libraryMenuStartOverTitle,
        (words) => words.clientThisClearsYourSavedPositionAndFinished,
        (words) => words.libraryMenuStartOver,
      );
      if (!sure) return null;
      try {
        await session.browse.reset(book);
        session.refresh();
      } on Object catch (error) {
        if (context.mounted) toast(context, humanError(error));
      }
      return null;
    });
  }

  void save(String field, Object value) => change(() async {
    await widget.session.browse.change(widget.book.id, field, value);
  });

  void readNext(Json marks) => change(() async {
    final now = identical(marks, _unanswered) ? await request : marks;
    await widget.session.browse.change(
      widget.book.id,
      'next',
      now['next'] != true,
    );
  });

  void report() {
    final BookActions(:session, :book) = widget;
    final sheet = FeedbackPage(session.account, book: book.id);
    open(
      bookOnPhone(session.tv?.guest, HandKind.problem, book) ??
          (context) => openPreference<Null>(context, sheet),
    );
  }

  Widget get privacy => BookPrivacySwitch(
    BookPrivacy(widget.session.api, widget.session.reader.id, widget.book.id),
    key: ValueKey(widget.book.id),
  );
  Widget get loans => LoanActions(widget.session, widget.book, open: openLoans);

  void details(Arrival? added) {
    final session = widget.session, book = widget.book;
    open((context) async {
      final gone = await (added?.book == null
          ? showBookDetails(
              context,
              session,
              CoverRef.of(book),
              ShelvedFacts(session.api, book.id, session.refresh),
            )
          : AddingDesk.inBook(
              session,
              session.adding!,
            ).details(context, added!));
      return gone ? BookMenuResult.returned : null;
    });
  }

  void addTo() {
    final BookActions(:session, :book) = widget;
    open((context) => showAddTo(context, session, book));
  }

  void membership(bool lists) {
    final session = widget.session, book = widget.book.id;
    final page = Membership(session, book, lists: lists);
    open(
      (context) =>
          showPage<Null>(context, CollectionDock.beside(context, page)),
    );
  }

  void openLoans(Lending lending, BookLoans loans) {
    final kept = widget.answers, changed = widget.session.refresh;
    open((context) async {
      final given = await showLoans(context, lending, loans, changed);
      if (given == true) return BookMenuResult.returned;
      if (context.mounted) await kept?.askLoans();
      return null;
    });
  }

  Future<void> keepBook(BookKeep keep) async {
    await keep.change(keep.saved == null, keptPixels(context));
    if (keep.notice case final notice?
        when mounted && notice != KeepNotice.removed) {
      toast(context, keepNotice(context, notice));
    }
  }

  List<GlassMenuItem<VoidCallback>> late() => [
    for (final screen in places.screens) _screenRow(screen),
    if (places.lends) _loanRow(),
    if (places.keeps) ?_keepRow(),
    if (places.keepsHeard) ?_keepHeardRow(),
  ];

  GlassMenuItem<VoidCallback> _screenRow(PairedScreen screen) {
    final now = answers.on(screen);
    return GlassMenuItem(
      now == null ? null : () => send(now),
      context.words.libraryMenuReadOn(screen.name),
      Icons.tv,
      answer: now == null ? MenuAnswer.awaited : MenuAnswer.ready,
    );
  }

  GlassMenuItem<VoidCallback> _loanRow() {
    final loans = answers.lends ? answers.loans : null;
    final label = loanLabel(context, loans);
    return GlassMenuItem(
      loans == null ? null : () => openLoans(answers.lending, loans),
      label,
      Icons.people_outline,
      answer: loans == null ? MenuAnswer.awaited : MenuAnswer.ready,
      room: [lending],
      lines: label == lending ? null : 1,
    );
  }

  GlassMenuItem<VoidCallback>? _keepRow() {
    final keep = answers.keep;
    if (keep == null) return null;
    final w = context.words;
    final saved = keep.saved != null;
    final words = [
      w.libraryKeepOnDevice,
      w.clientSavingPercent(100),
      w.clientRemoveDownload,
    ];
    return switch (keep.progress) {
      final done? => GlassMenuItem(
        null,
        w.clientSavingPercent((100 * done).floor()),
        Icons.download_outlined,
        answer: MenuAnswer.working,
        room: words,
      ),
      null => GlassMenuItem(
        () => keepBook(keep),
        saved ? words.last : words.first,
        saved ? Icons.remove_circle_outline : Icons.download_outlined,
        answer: keep.offered && answers.loans?.borrowed == null
            ? MenuAnswer.ready
            : MenuAnswer.awaited,
        room: words,
      ),
    };
  }

  GlassMenuItem<VoidCallback>? _keepHeardRow() {
    final keep = answers.heard;
    if (keep == null) return null;
    final w = context.words;
    final first = keep.alone ? w.libraryKeepOnDevice : w.libraryKeepRecording;
    final last = keep.alone ? w.clientRemoveDownload : w.libraryRemoveRecording;
    final done = keep.progress, saved = keep.saved != null;
    return GlassMenuItem(
      () => unawaited(keep.change(context)),
      done != null
          ? keep.waits == null
                ? w.clientSavingPercent((100 * done).floor())
                : w.libraryKeepWaiting((100 * done).floor())
          : keep.paused != null
          ? w.libraryKeepResumePercent((100 * keep.paused!).floor())
          : saved
          ? last
          : first,
      saved && done == null
          ? Icons.remove_circle_outline
          : Icons.download_outlined,
      answer: keep.asking
          ? MenuAnswer.working
          : keep.offered
          ? MenuAnswer.ready
          : MenuAnswer.awaited,
      room: [
        first,
        w.clientSavingPercent(100),
        w.libraryKeepWaiting(100),
        w.libraryKeepResumePercent(100),
        last,
      ],
    );
  }

  Widget compact(Json marks) {
    final w = context.words;
    final rated = marks['rating'];
    final hidden = marks['hidden'] == true;
    final next = marks['next'] == true;
    final finished = marks['finished'] == true;
    final preview = widget.preview, couch = displayOf(context).couch;
    final added = widget.session.adding?.ofBook(widget.book.id);
    final manage = !widget.session.api.isDisplay;
    final rate = GlassMenuItem<VoidCallback>.submenu(
      w.libraryShelfRuleRating,
      Icons.star_border,
      [
        for (final (key, name) in [
          ('loved', w.libraryFinishedLoved),
          ('liked', w.libraryFinishedLiked),
          ('not', w.libraryFinishedNotForMe),
        ])
          GlassMenuItem(
            () => save('rating', rated == key ? '' : key),
            name,
            null,
            checked: rated == key,
          ),
      ],
    );
    final finishing = GlassMenuItem<VoidCallback>(
      () => finished || preview
          ? save('finished', !finished)
          : Navigator.pop(context, BookMenuResult.finish),
      finished ? w.libraryMenuMarkUnfinished : w.libraryMenuMarkFinished,
      Icons.check_circle_outline,
    );
    return IgnorePointer(
      ignoring: busy,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (busy) const LinearProgressIndicator(),
          GlassMenuChoices<VoidCallback>(
            [
              if (preview)
                GlassMenuItem(
                  () => Navigator.pop(context, BookMenuResult.about),
                  w.readerAboutBook,
                  Icons.info_outline,
                ),
              for (final door in widget.doors)
                GlassMenuItem(
                  () => Navigator.pop<BookMenuPage>(context, (_) async {
                    door.open();
                    return null;
                  }),
                  door.name,
                  door.icon,
                ),
              if (widget.doors.isNotEmpty) null,
              GlassMenuItem(
                () => readNext(marks),
                w.clientReadNext,
                Icons.playlist_add,
                checked: next ? true : null,
              ),
              if (couch)
                GlassMenuItem(
                  addTo,
                  w.libraryMenuAddToCollection,
                  Icons.collections_bookmark_outlined,
                )
              else if (manage)
                GlassMenuItem.submenu(
                  w.libraryMenuAdd,
                  Icons.add_circle_outline,
                  [
                    GlassMenuItem(
                      () => membership(false),
                      w.libraryMenuAddToCollection,
                      Icons.collections_bookmark_outlined,
                    ),
                    GlassMenuItem(
                      () => membership(true),
                      w.libraryMenuAddToList,
                      Icons.playlist_add_check,
                    ),
                  ],
                ),
              if (preview && couch) ...[rate, finishing],
              if (!preview) ...[
                rate,
                if (manage) ...late(),
                null,
                finishing,
                GlassMenuItem<VoidCallback>.submenu(
                  w.settingsSectionPrivacy,
                  Icons.lock_outline,
                  [
                    GlassMenuItem(
                      () => save('hidden', !hidden),
                      hidden ? w.libraryMenuShowHome : w.libraryMenuHideHome,
                      hidden
                          ? Icons.visibility_outlined
                          : Icons.visibility_off_outlined,
                    ),
                  ],
                  body: widget.session.reader.canAsk && manage ? privacy : null,
                ),
                if (widget.book.original case final original? when manage)
                  GlassMenuItem(
                    () => change(
                      () => widget.session.browse.useOriginalCover(
                        widget.book.id,
                        !original,
                      ),
                    ),
                    original
                        ? w.addingCoverBackToDrawn
                        : w.libraryMenuOriginalCover,
                    Icons.image_outlined,
                  ),
                if (manage)
                  GlassMenuItem(
                    () => details(added),
                    w.addingDetails,
                    Icons.info_outline,
                  ),
                GlassMenuItem(
                  report,
                  w.clientReportABookIssue,
                  Icons.outlined_flag,
                ),
                GlassMenuItem(
                  restart,
                  w.libraryMenuStartOver,
                  Icons.restart_alt,
                  destructive: true,
                ),
                if (removable)
                  GlassMenuItem(
                    removeForAll,
                    w.addingRemove,
                    Icons.delete_outline,
                    destructive: true,
                  ),
              ],
            ],
            heading: preview ? widget.book.title : null,
            choose: (run) => run(),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Pending(
    request,
    (marks) {
      if (widget.compact) {
        return ListenableBuilder(
          listenable: answers,
          builder: (_, _) => compact(marks),
        );
      }
      Widget toggle(String key, IconData icon, String add, String remove) {
        final active = marks[key] == true;
        return ListTile(
          leading: WpGlyph(icon),
          title: Text(active ? remove : add),
          onTap: busy
              ? null
              : () => key == 'finished' && !active
                    ? Navigator.pop(context, BookMenuResult.finish)
                    : save(key, !active),
        );
      }

      return Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text(
            widget.book.title,
            22,
            bold: true,
            lines: 2,
            align: TextAlign.center,
            phone: PhoneText.lead,
          ),
          gap(14),
          Wrap(
            spacing: 7,
            children: [
              for (final entry in ratingNames(context.words).entries)
                ChoiceChip(
                  label: FitLine(Text(entry.value)),
                  selected: marks['rating'] == entry.key,
                  onSelected: busy
                      ? null
                      : (v) => save('rating', v ? entry.key : ''),
                ),
            ],
          ),
          if (busy) const LinearProgressIndicator(),
          if (!widget.session.api.isDisplay)
            FutureBuilder(
              future: devices,
              builder: (context, snapshot) => Column(
                children: [
                  for (final device in snapshot.data ?? const <RemoteNow>[])
                    ListTile(
                      leading: const WpGlyph(Icons.tv),
                      title: Text(context.words.libraryMenuReadOn(device.name)),
                      onTap: busy ? null : () => send(device),
                    ),
                ],
              ),
            ),
          gap(12),
          if (!widget.session.api.isDisplay)
            for (final lists in [false, true])
              ListTile(
                leading: WpGlyph(
                  lists
                      ? Icons.playlist_add_check
                      : Icons.collections_bookmark_outlined,
                ),
                title: Text(
                  lists
                      ? context.words.libraryMenuAddToList
                      : context.words.libraryMenuAddToCollection,
                ),
                onTap: busy ? null : () => membership(lists),
              ),
          toggle(
            'next',
            Icons.playlist_add,
            context.words.clientReadNext,
            context.words.readerReadNextRemove,
          ),
          toggle(
            'finished',
            Icons.check_circle_outline,
            context.words.libraryMenuMarkFinished,
            context.words.libraryMenuMarkUnfinished,
          ),
          if (!widget.session.api.isDisplay) loans,
          toggle(
            'hidden',
            Icons.visibility_off_outlined,
            context.words.libraryMenuHideHome,
            context.words.libraryMenuShowHome,
          ),
          if (widget.session.reader.canAsk && !widget.session.api.isDisplay)
            privacy,
          ListTile(
            leading: const WpGlyph(Icons.restart_alt),
            title: Text(context.words.libraryMenuStartOver),
            onTap: busy ? null : restart,
          ),
          ListTile(
            leading: const WpGlyph(Icons.outlined_flag),
            title: Text(context.words.clientReportABookIssue),
            onTap: busy ? null : report,
          ),
          if (removable)
            ListTile(
              leading: const WpGlyph(Icons.delete_outline),
              title: Text(context.words.addingRemove),
              onTap: busy ? null : removeForAll,
            ),
        ],
      );
    },
    initial: widget.compact ? answers.marks ?? _unanswered : null,
    retry: () => setState(() {
      request = fetch();
    }),
  );
}
