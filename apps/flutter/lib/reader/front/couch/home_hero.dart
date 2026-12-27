import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../domain/evening.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../book_year.dart';
import '../../corners/icons.dart' show CornerIcons;
import '../../couch/book_notes.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../listening/recorded_line.dart';
import '../../previously/open.dart';
import '../../reading_spot.dart';
import '../../shelves.dart';
import '../../test_me/open.dart';
import '../home_opening.dart';
import 'evening_desk.dart';
import 'here_time.dart';
import 'hero.dart';
import 'hold_menu.dart';
import 'lit.dart';
import 'search.dart' show VisitPassage;
import 'tales.dart';
import 'trailer.dart';
import 'ways.dart';

typedef HeroBook = ({CatalogBook book, String reason});

class HomeHero extends StatefulWidget {
  const HomeHero(
    this.session,
    this.books, {
    required this.details,
    required this.evening,
    required this.visit,
    this.read,
    this.listen,
    super.key,
  });
  final LibrarySession session;
  final List<HeroBook> books;
  final BookAction details;
  final EveningDesk evening;
  final VisitPassage visit;
  final BookAction? read, listen;

  @override
  State<HomeHero> createState() => _HomeHeroState();
}

class _HomeHeroState extends State<HomeHero> {
  final _group = FocusNode(
    debugLabel: 'Hero',
    canRequestFocus: false,
    skipTraversal: true,
  );
  int _at = 0;
  bool _here = false;

  @override
  void initState() {
    super.initState();
    _ahead();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final here =
        (ModalRoute.isCurrentOf(context) ?? true) &&
        TickerMode.valuesOf(context).enabled;
    final arrived = here && !_here;
    _here = here;
    if (arrived) _glow();
  }

  @override
  void didUpdateWidget(HomeHero old) {
    super.didUpdateWidget(old);
    final shown = old.books[_at].book.id;
    final now = widget.books.indexWhere((one) => one.book.id == shown);
    final newFront = old.books.first.book.id != widget.books.first.book.id;
    _at = now < 0 || newFront && !_group.hasFocus ? 0 : now;
    if (_here) _glow();
  }

  @override
  void dispose() {
    _group.dispose();
    super.dispose();
  }

  void _ahead() {
    if (_at + 1 < widget.books.length) {
      unawaited(BookTales.of(widget.session).read(widget.books[_at + 1].book));
    }
  }

  void _glow({Duration after = Duration.zero}) => BookGlow.show(
    context,
    widget.session,
    CoverRef.of(widget.books[_at].book),
    after: after,
  );

  void _turn(int to) {
    setState(() => _at = to);
    _glow(after: const Duration(milliseconds: 120));
    _ahead();
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (!CouchKeys.moves(event) || !CouchKeys.sideways(event.logicalKey)) {
      return KeyEventResult.ignored;
    }
    final open = [
      for (final node in _group.traversalDescendants)
        if (node.canRequestFocus && node.context != null) node,
    ]..sort((a, b) => a.rect.center.dx.compareTo(b.rect.center.dx));
    final right = event.logicalKey == LogicalKeyboardKey.arrowRight;
    final edge = right ? open.lastOrNull : open.firstOrNull;
    if (edge == null || !edge.hasPrimaryFocus) return KeyEventResult.ignored;
    final next = _at + (right ? 1 : -1);
    if (next < 0 || next >= widget.books.length) {
      return right ? KeyEventResult.handled : KeyEventResult.ignored;
    }
    if (event is KeyDownEvent) _turn(next);
    return KeyEventResult.handled;
  }

  static bool _begun(CatalogBook book, ReadingSpot? saved) {
    final percent = saved?.percent ?? book.percent;
    return book.status != 'finished' && percent > 0 && percent < 100;
  }

  List<String> _standing(CatalogBook book, ReadingSpot? saved, HereTime? here) {
    final onButton = widget.listen != null && here?.time != null;
    return switch (book.recording) {
      final copy? when copy.latest && copy.playable && onButton => [
        if (copy.narrator case final reader?)
          context.words.listenReadBy(reader),
      ],
      _ => HomeOpening.standing(context, book, saved),
    };
  }

  Future<void> _test(CatalogBook book) async {
    final round = widget.evening.round;
    if (round == null) return;
    await openTestMe(context, widget.session, book, round);
    await widget.evening.askRound();
  }

  List<Widget> _choices(BuildContext context, CatalogBook book) => [
    if (widget.evening.leads(book))
      for (final choice in widget.evening.choicesAt(DateTime.now()))
        KeyedSubtree(
          key: ValueKey(choice),
          child: _choice(context, choice, book),
        ),
  ];

  Widget _choice(
    BuildContext context,
    EveningChoice choice,
    CatalogBook book,
  ) => switch (choice) {
    EveningChoice.notes => CouchButton(
      context.words.couchBookNotes,
      CornerIcons.notebook,
      () => unawaited(
        openBookNotes(context, widget.session, book, visit: widget.visit),
      ),
      round: true,
    ),
    EveningChoice.catchUp => CouchButton(
      context.words.couchCatchUp,
      null,
      () => openCatchUp(widget.session, book),
    ),
    EveningChoice.testMe => CouchButton(
      context.words.testMe,
      null,
      () => unawaited(_test(book)),
    ),
  };

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([widget.session.readingSpot, widget.evening]),
    builder: (context, _) {
      final spot = widget.session.readingSpot.value;
      final (:book, :reason) = widget.books[_at];
      final saved = spot?.book.id == book.id ? spot : null;
      final here = HereTime.listening(context, book, percent: saved?.percent);
      return CouchEdge(
        LogicalKeyboardKey.arrowLeft,
        child: CouchBand(
          child: HomeTrailer(
            widget.session,
            book,
            light: _group,
            child: GoesWithScroll(
              child: Stack(
                alignment: Alignment.topCenter,
                children: [
                  CouchHeroPage(
                    widget.session,
                    book,
                    badge: (_, _) => [reason],
                    first: (_, tale) => [?book.author, ...tale.genres],
                    second: (context, tale) => [
                      if (_begun(book, saved))
                        ..._standing(book, saved, here)
                      else ...[
                        if (tale.year case final year?) yearName(context, year),
                        if (book.recording case final copy?)
                          ...RecordedLine.facts(context, copy)
                        else
                          ?tale.length(context),
                      ],
                      ?tale.place(context.words),
                    ],
                    ways: Focus(
                      focusNode: _group,
                      includeSemantics: false,
                      onKeyEvent: _key,
                      child: CouchWays(
                        widget.session,
                        book,
                        read: widget.read,
                        listen: widget.listen,
                        here: here,
                        stopped: false,
                        about: () => widget.details(book),
                        evening: _choices(context, book),
                        more: (button) => unawaited(
                          showHoldMenu(
                            button,
                            widget.session,
                            book,
                            widget.details,
                          ),
                        ),
                      ),
                    ),
                  ),
                  if (widget.books.length > 1)
                    Positioned(
                      top: 872,
                      child: _Dots(widget.books.length, _at),
                    ),
                ],
              ),
            ),
          ),
        ),
      );
    },
  );
}

class _Dots extends StatelessWidget {
  const _Dots(this.count, this.at);
  final int count, at;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
      decoration: BoxDecoration(
        color: const Color(0x2e000000),
        borderRadius: BorderRadius.circular(14),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 9,
        children: [
          for (var i = 0; i < count; i++)
            AnimatedContainer(
              duration: motion(context, 240),
              width: i == at ? 26 : 9,
              height: 9,
              decoration: BoxDecoration(
                color: Tones.of(
                  context,
                ).ink.withValues(alpha: i == at ? 1 : .5),
                borderRadius: BorderRadius.circular(5),
              ),
            ),
        ],
      ),
    ),
  );
}
