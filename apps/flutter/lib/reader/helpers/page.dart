import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/helpers.dart';
import '../../domain/helper_words.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/leave_page.dart';
import '../../ui/riding_title.dart';
import '../components.dart';
import '../front/group_light.dart';
import '../front/group_parts.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../settings/phone_rows.dart';
import 'changes_page.dart';
import 'choose.dart';
import 'diary.dart';
import 'parts.dart';
import 'remove_sheet.dart';
import 'told.dart';

class HelperPage extends StatefulWidget {
  const HelperPage(this.session, this.id, this.open, {this.ready, super.key});
  final LibrarySession session;
  final String id;
  final ValueChanged<CatalogBook> open;
  final Helper? ready;

  @override
  State<HelperPage> createState() => _HelperPageState();
}

class _HelperPageState extends State<HelperPage> {
  late Helper? _helper = widget.ready;
  Object? _problem;
  bool _busy = false, _pressing = false;
  int _asked = 0;

  LibrarySession get session => widget.session;
  HelperDesk get _desk => session.helpers;

  @override
  void initState() {
    super.initState();
    _desk.addListener(_refresh);
    if (_helper == null) unawaited(_load());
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
    final asked = ++_asked;
    try {
      final found = await _desk.page(widget.id);
      if (!mounted || asked != _asked) return;
      setState(() {
        _helper = found;
        _problem = null;
      });
    } on Object catch (error) {
      if (mounted && asked == _asked) setState(() => _problem = error);
    }
  }

  Future<void> _do(Future<Helper> Function() change) async {
    if (_busy) return;
    _busy = true;
    _asked++;
    try {
      final found = await change();
      if (mounted) setState(() => _helper = found);
    } on Object catch (error) {
      if (mounted) toast(context, helperProblem(context, error));
    } finally {
      _busy = false;
    }
  }

  Future<void> _edit(HelperEdit edit) =>
      _do(() => _desk.change(widget.id, edit));

  Future<void> _turned(HelperTurn turn, String? value) async {
    if (value == null || value == turn.now) return;
    await _edit(
      HelperEdit(
        changes: [HelperChange(place: turn.place, value: value)],
      ),
    );
  }

  Future<void> _turn(BuildContext word, HelperTurn turn) async =>
      _turned(turn, await chooseWord(word, session, turn));

  Future<void> _press(HelperPress press) async {
    setState(() => _pressing = true);
    Haptics.press();
    final before = _helper?.card.books.firstOrNull?.id;
    await _do(() => _desk.press(widget.id, press));
    if (!mounted) return;
    setState(() => _pressing = false);
    if (_helper?.card.books.firstOrNull?.id == before) {
      toast(context, context.words.helpersNothingFitted);
    }
  }

  Future<void> _remove(Helper helper) async {
    final answer = await askToRemove(context, session, helper);
    if (answer == null || !mounted) return;
    if (answer == RemoveAnswer.pause) {
      return _edit(const HelperEdit(on: false));
    }
    try {
      _busy = true;
      await holdPage(context, () => _desk.remove(widget.id));
      if (mounted) leavePage(context);
    } on Object catch (error) {
      _busy = false;
      if (mounted) toast(context, helperProblem(context, error));
    }
  }

  Future<void> _mostMessages(BuildContext row, Helper helper) async {
    final words = context.words;
    final chosen = await showGlassMenu<int>(
      row,
      dismiss: words.commonClose,
      heading: words.helpersMessages,
      items: [
        for (final most in const [1, 2, 3])
          GlassMenuItem(
            most,
            words.helpersMessagesMost(most),
            null,
            checked: most == helper.messages,
          ),
      ],
    );
    if (chosen != null && chosen != helper.messages) {
      await _edit(HelperEdit(messages: chosen));
    }
  }

  void _book(HelperBook book, {bool read = false}) => unawaited(
    openHelperBook(context, session, book.id, read: read, open: widget.open),
  );

  @override
  Widget build(BuildContext context) => PushedPage(
    most: helperColumn,
    ReachTop(
      heading: HelperTop(
        GroupTop(_helper?.name_ ?? '', edge: HelperTop.edge(context)),
      ),
      (context, status) => switch (_helper) {
        final helper? => _shown(context, helper, status),
        null => Padding(
          padding: EdgeInsets.only(top: status + 12),
          child: switch (_problem) {
            final error? => Notice(helperProblem(context, error), retry: _load),
            null => const SingleChildScrollView(
              physics: NeverScrollableScrollPhysics(),
              child: FrontWaiting([186, 54, 160]),
            ),
          },
        ),
      },
    ),
  );

  Widget _shown(BuildContext context, Helper helper, double status) {
    final lost = helper.state == HelperState.waiting
        ? lostWord(helper.sentences.followedBy(helper.also))
        : null;
    final book =
        helper.card.books.firstOrNull ??
        helper.card.quote?.book ??
        helper.card.diary?.entries.firstOrNull?.book;
    return GroupLight(
      session,
      book == null ? null : coverOf(book),
      child: HelperRoom(
        (context, side) => ListView(
          key: PageStorageKey(('helper', helper.id)),
          clipBehavior: Clip.none,
          padding: EdgeInsets.fromLTRB(
            side,
            status + 14,
            side,
            PhoneChrome.clearanceOf(context) + 24,
          ),
          children: lost == null
              ? _whole(context, helper)
              : _waiting(context, helper, lost),
        ),
      ),
    );
  }

  Widget _page(Widget child) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    child: child,
  );

  Widget _name(Helper helper, String words) => _page(
    LargeTitle(
      Semantics(
        header: true,
        child: text(
          words,
          PhoneText.page.size,
          weight: FontWeight.w700,
          tracking: -.9,
          height: 1.14,
        ),
      ),
    ),
  );

  List<Widget> _sentences(Helper helper) => [
    for (final (i, sentence) in allTold(
      helper.sentences,
      helper.also,
      22,
      _turn,
    ).indexed) ...[if (i > 0) gap(14), _page(sentence)],
  ];

  List<Widget> _waiting(BuildContext context, Helper helper, HelperTurn lost) =>
      [
        _name(helper, context.words.helpersWaiting(helper.name_)),
        gap(10),
        if (lost.kind == HelperTurnKind.collection)
          _page(
            text(
              context.words.helpersWaitingCollection,
              PhoneText.body.size,
              height: 1.35,
              color: quietOnTint(context),
            ),
          ),
        gap(28),
        ..._sentences(helper),
        gap(28),
        if (lost.kind == HelperTurnKind.collection)
          _page(
            CollectionRows(
              session,
              lost,
              (value) => unawaited(_turned(lost, value)),
            ),
          ),
        gap(28),
        _page(PhoneGroup([_removing(context, helper)])),
      ];

  List<Widget> _whole(BuildContext context, Helper helper) => [
    ..._result(context, helper),
    gap(32),
    ..._sentences(helper),
    if (helper.card.books.length > 1) ...[
      gap(34),
      FrontHeading(helper.before),
      HelperCovers(
        session,
        helper.card.books.skip(1).toList(),
        _book,
        keep: helper.id,
      ),
    ],
    gap(34),
    _page(_settings(context, helper)),
    _page(PhoneGroup([_removing(context, helper)])),
  ];

  List<Widget> _result(BuildContext context, Helper helper) {
    final card = helper.card;
    if (card.diary case final diary?) return _diary(context, helper, diary);
    if (card.quote case final quote?) {
      final book = quote.book;
      return [
        _name(helper, helper.name_),
        gap(20),
        _page(
          book == null
              ? HelperQuoteFace(quote.text, null)
              : Press(
                  [quote.text, book.title].join(', '),
                  () => _book(book),
                  SizedBox(
                    width: double.infinity,
                    child: HelperQuoteFace(quote.text, book),
                  ),
                  radius: UiCorner.group,
                  grow: false,
                ),
        ),
      ];
    }
    if (card.books.firstOrNull case final book?) {
      return [
        _page(_First(session, book, () => _book(book))),
        gap(22),
        _page(
          HelperButtons([
            HelperButton(
              context.words.helpersRead,
              () => _book(book, read: true),
              icon: Icons.menu_book_outlined,
            ),
            if (card.press case final press?)
              HelperButton(
                press.words,
                helper.state == HelperState.on
                    ? () => unawaited(_press(press))
                    : null,
                main: false,
                busy: _pressing,
              ),
          ]),
        ),
      ];
    }
    return [
      _name(helper, helper.name_),
      if (card.empty case final words?) ...[
        gap(10),
        _page(
          text(
            words,
            PhoneText.body.size,
            height: 1.35,
            color: quietOnTint(context),
          ),
        ),
      ],
      if (card.press case final press? when helper.state == HelperState.on) ...[
        gap(20),
        _page(
          HelperButton(
            press.words,
            () => unawaited(_press(press)),
            busy: _pressing,
          ),
        ),
      ],
    ];
  }

  List<Widget> _diary(BuildContext context, Helper helper, HelperDiary diary) {
    final entries = diary.entries;
    return [
      _name(helper, helper.name_),
      gap(entries.isEmpty ? 10 : 20),
      _page(
        entries.isEmpty
            ? const DiaryEmpty()
            : DiaryPaper(session, entries, open: _book),
      ),
      if ((diary.page, session.openNote) case (final id?, final open?)) ...[
        gap(18),
        _page(
          HelperButton(
            context.words.helpersOpenPage(diary.title),
            () => open(context, id),
            icon: Icons.history_edu_outlined,
          ),
        ),
      ],
    ];
  }

  Widget _settings(BuildContext context, Helper helper) {
    final words = context.words;
    final on = helper.state == HelperState.on;
    final line = switch (helper.next) {
      _ when helper.stopped != null => helper.stopped,
      _ when !on => words.helpersPaused,
      final next? => words.helpersNext(words.midway(next)),
      null => null,
    };
    return PhoneGroup([
      PhoneToggle(
        words.helpersOn,
        on,
        (on) => unawaited(_edit(HelperEdit(on: on))),
        subtitle: line,
      ),
      if (helper.card.diary == null)
        PhoneToggle(
          words.helpersOnTv,
          helper.onTv,
          (on) => unawaited(_edit(HelperEdit(onTv: on))),
        ),
      if (helper.messages case final most?)
        Builder(
          builder: (row) => PhoneRow(
            words.helpersMessages,
            value: words.helpersMessagesMost(most),
            disclosure: false,
            onTap: () => unawaited(_mostMessages(row, helper)),
          ),
        ),
      PhoneRow(
        words.helpersChanges,
        onTap: () => unawaited(
          pushHelper<void>(
            context,
            HelperChangesPage(session, helper.id, helper.name_),
          ),
        ),
      ),
    ], footer: helper.may);
  }

  Widget _removing(BuildContext context, Helper helper) => PhoneSignOut(
    context.words.helpersRemove,
    () => unawaited(_remove(helper)),
  );
}

class _First extends StatelessWidget {
  const _First(this.session, this.book, this.open);
  final LibrarySession session;
  final HelperBook book;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final giant = giantText(context);
    final cover = SeatedCover(session, coverOf(book), 186, widest: 148);
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (book.day case final day?) ...[
          text(
            day,
            PhoneText.second.size,
            weight: FontWeight.w600,
            color: quietOnTint(context),
          ),
          gap(5),
        ],
        LargeTitle(
          text(
            book.title,
            PhoneText.title.size,
            weight: FontWeight.w700,
            tracking: -.6,
            height: 1.16,
          ),
        ),
        gap(5),
        if (helperBookTime(context, book) ?? book.author case final line?)
          text(
            line,
            PhoneText.second.size,
            tracking: -.2,
            color: quietOnTint(context),
          ),
        if (book.progressPercent case final percent?) ...[
          gap(12),
          PlaceLine(percent, height: 4),
        ],
      ],
    );
    return Press(
      helperBookName(context, book),
      open,
      giant
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [cover, gap(18), words],
            )
          : Row(
              children: [
                cover,
                gap(20),
                Expanded(child: words),
              ],
            ),
      radius: UiCorner.group,
      grow: false,
    );
  }
}
