import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/films.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/browse_layout.dart';
import '../../ui/glass_menu.dart';
import '../../ui/text_ruler.dart';
import '../../ui/top_middle.dart';
import '../../ui/wp_glyph.dart';
import '../front/book_shelf.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../library_grid.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../rereads.dart';
import '../search/library_answers.dart';
import '../search/library_find.dart';
import '../shelves.dart';
import '../watch/history_page.dart';
import '../watch/wide_films.dart';
import '../watch/words.dart';
import 'arrows.dart';
import 'find_field.dart';
import 'library_find_field.dart';
import 'parts.dart';
import 'room.dart';

typedef LibraryDoor = ({String name, IconData icon, VoidCallback open});

class WideLibrary extends StatefulWidget {
  const WideLibrary(
    this.session,
    this.grid,
    this.open, {
    required this.tools,
    required this.doors,
    required this.listed,
    this.toolRoom = 0,
    this.above,
    this.note,
    super.key,
  });
  final LibrarySession session;
  final LibraryGridState grid;
  final BookAction open;
  final Widget tools;
  final double toolRoom;
  final List<LibraryDoor> doors;
  final bool listed;
  final Widget? above, note;

  static const _cover = 138.0;

  static int across(BuildContext context, double width) {
    final grown = MediaQuery.textScalerOf(context).scale(10) / 13.5;
    final cover = _cover * math.max(1, grown);
    return (width / cover).floor().clamp(grown > 1 ? 3 : 4, 14);
  }

  static bool fits(BuildContext context) {
    final display = displayOf(context);
    return display.roomy &&
        MediaQuery.sizeOf(context).width >= 600 &&
        MediaQuery.textScalerOf(context).scale(17) < 30;
  }

  @override
  State<WideLibrary> createState() => _WideLibraryState();
}

class _WideLibraryState extends State<WideLibrary> with Rereads<WideLibrary> {
  static const _line = 400.0;
  static const _field = 280.0, _least = 210.0;

  LibraryGridState get grid => widget.grid;
  BookAction get open => widget.open;

  late final find = LibraryFind(widget.session, list: grid.scroll);
  final _typing = FocusNode(debugLabel: 'Search the library');
  bool _opens = false, _asksFilms = false;
  double? _left;

  Films get _films => widget.session.films;
  bool get _there => !widget.session.offline && _films.any;
  bool get _onFilms => _asksFilms && _there;
  FindIn get _within => _onFilms
      ? const FindIn.films()
      : grid.status == 'all'
      ? const FindIn.library()
      : FindIn.shelf(grid.status);

  @override
  LibrarySession get source => widget.session;
  @override
  void reread() {
    find.refresh();
    unawaited(_films.look());
  }

  @override
  void initState() {
    super.initState();
    find.addListener(_found);
    _typing.addListener(_rested);
    _films.addListener(_filmsMoved);
    unawaited(_films.look());
  }

  @override
  void didUpdateWidget(WideLibrary old) {
    super.didUpdateWidget(old);
    find.look(_within);
  }

  @override
  void dispose() {
    _films.removeListener(_filmsMoved);
    grid.aside = false;
    find.dispose();
    _typing.dispose();
    super.dispose();
  }

  void _filmsMoved() {
    if (!mounted) return;
    setState(() => grid.aside = find.searching || _onFilms);
    find.look(_within);
  }

  void _turn(String? status) {
    final films = status == null;
    if (films == _onFilms && (films || status == grid.status)) return;
    setState(() => _asksFilms = films);
    grid.aside = find.searching || films;
    if (grid.scroll.hasClients) grid.scroll.jumpTo(0);
    if (status != null) grid.turn(status: status);
    find.look(_within);
  }

  void _rested() {
    if (!_typing.hasFocus && !find.searching) _left = null;
  }

  void _return(double left) => scheduleMicrotask(() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || find.searching || !grid.scroll.hasClients) return;
      grid.scroll.jumpTo(math.min(left, grid.scroll.position.maxScrollExtent));
    });
  });

  void _found() {
    if (_left case final left? when grid.aside && !find.searching) {
      _left = null;
      _return(left);
    }
    grid.aside = find.searching || _onFilms;
    if (_opens) _enter();
    if (mounted) setState(() {});
  }

  void _submit() {
    _opens = true;
    find.type(find.input.text, now: true);
    _enter();
  }

  void _enter() {
    final found = find.found;
    if (found == null || found.term != find.term) {
      _opens = find.searching && find.problem == null;
      return;
    }
    _opens = false;
    firstFound(context, widget.session, open, found)?.call();
  }

  double _besideTitle(BuildContext context) {
    final whole =
        MediaQuery.sizeOf(context).width - 2 * WideRoom.sideOf(context);
    final middle = TopMiddle.of(context);
    final free = middle > 0 ? TopMiddle.beside(whole, middle) : whole - 180;
    final account = PhoneChrome.accountOf(context) == null ? 0.0 : 54.0;
    return math.min(free - widget.toolRoom - account - 10, _field);
  }

  Widget _find(BuildContext context, {required bool glass}) => FindField(
    findHint(context.words, find.within),
    key: const ValueKey('find books'),
    field: find.input,
    focus: _typing,
    reached: () => _left = grid.scroll.hasClients && !find.searching
        ? grid.scroll.offset
        : _left,
    glass: glass,
    changed: find.type,
    entered: _submit,
  );

  @override
  Widget build(BuildContext context) {
    final beside = _besideTitle(context);
    final inBar = beside >= _least;
    final alone = !inBar && MediaQuery.sizeOf(context).width < WideRoom.columns;
    return ReachTop(
      heading: WideTitle(
        context.words.libraryLibrary,
        tools: [
          if (inBar)
            SizedBox(width: beside, child: _find(context, glass: true)),
          widget.tools,
        ],
      ),
      (context, status) => CustomScrollView(
        key: const PageStorageKey('wide-library'),
        controller: grid.scroll,
        clipBehavior: Clip.none,
        slivers: [
          SliverToBoxAdapter(child: SizedBox(height: status + 12)),
          if (widget.above case final card?)
            SliverToBoxAdapter(
              child: Padding(
                padding: const EdgeInsets.only(bottom: 18),
                child: WideRow(card),
              ),
            ),
          if (alone)
            SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.fromLTRB(
                  WideRoom.sideOf(context),
                  0,
                  WideRoom.sideOf(context),
                  14,
                ),
                child: _find(context, glass: false),
              ),
            ),
          SliverToBoxAdapter(child: _controls(context, inBar: inBar || alone)),
          if (find.searching)
            ArrowReach(LibraryAnswers(widget.session, find, open))
          else if (_onFilms) ...[
            ?_noted(context),
            _filmed(context),
            SliverToBoxAdapter(
              child: gap(PhoneChrome.clearanceOf(context) + 24),
            ),
          ] else ...[
            ?_noted(context),
            ..._books(context),
            grid.footing(PhoneChrome.clearanceOf(context) + 24, more: false),
          ],
        ],
      ),
    );
  }

  Widget? _noted(BuildContext context) => widget.note == null
      ? null
      : SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.only(bottom: 12),
            child: WideRow(widget.note!),
          ),
        );

  Widget _controls(BuildContext context, {required bool inBar}) {
    final side = WideRoom.sideOf(context);
    final words = context.words;
    final names = {
      'all': words.libraryFilterAll,
      'reading': words.libraryFilterReading,
      'unread': words.libraryUnreadShort,
      'finished': words.libraryFilterFinished,
      'listening': words.libraryFilterListening,
      'saved': words.wideLibraryOnThisPhone,
    };
    final counts = grid.tally(displayOf(context));
    final pills = [
      for (final MapEntry(:key, :value) in names.entries) ...[
        if (key == 'saved' && _there)
          _Pill(
            filmsTitle(words, _films),
            count: null,
            chosen: _onFilms,
            run: () => _turn(null),
          ),
        if (counts.containsKey(key) &&
            ((counts[key] ?? 0) > 0 || grid.status == key))
          _Pill(
            value,
            count: counts[key],
            chosen: !_onFilms && grid.status == key,
            run: () => _turn(key),
          ),
      ],
    ];
    final ruler = TextRuler(context);
    final asked =
        pills.fold(0.0, (sum, pill) => sum + pill.measure(context, ruler)) +
        8 * (pills.length - 1);
    final doors = [
      if (_onFilms)
        (
          name: words.watchHistory,
          icon: Icons.history,
          open: () =>
              unawaited(showFilmHistory(context, widget.session, widget.open)),
        ),
      ...widget.doors,
    ];
    final named = doors.fold(
      0.0,
      (sum, door) => sum + _Door.measure(ruler, door.name) + _apart,
    );
    ruler.dispose();
    final room =
        MediaQuery.sizeOf(context).width -
        2 * side -
        (inBar ? 0 : _short + _apart);
    return Padding(
      padding: const EdgeInsets.only(bottom: 22),
      child: ArrowReach(
        Row(
          children: [
            Expanded(
              child: SingleChildScrollView(
                key: const ValueKey('library pills'),
                scrollDirection: Axis.horizontal,
                padding: EdgeInsetsDirectional.only(start: side, end: _apart),
                child: Row(spacing: 8, children: pills),
              ),
            ),
            if (asked + named <= room)
              for (final door in doors)
                Padding(
                  padding: const EdgeInsetsDirectional.only(end: _apart),
                  child: _Door(door),
                )
            else
              Padding(
                padding: const EdgeInsetsDirectional.only(end: _apart),
                child: _Doors(doors),
              ),
            if (!inBar)
              SizedBox(width: _short, child: _find(context, glass: false)),
            SizedBox(width: inBar ? side - _apart : side),
          ],
        ),
      ),
    );
  }

  static const _short = 240.0, _apart = 8.0;

  Widget _filmed(BuildContext context) {
    final side = WideRoom.sideOf(context);
    final room = MediaQuery.sizeOf(context).width - 2 * side;
    return ArrowReach(
      WideFilms(
        widget.session,
        open,
        order: grid.sort == 'added' ? FilmOrder.added : FilmOrder.title,
        across: WideLibrary.across(context, room),
        side: side,
        space: displayOf(context).spacing,
      ),
    );
  }

  List<Widget> _books(BuildContext context) {
    if (widget.listed && grid.status != 'saved') {
      return [_lines(context, grid.books)];
    }
    return [ArrowReach(grid.results(displayOf(context)))];
  }

  Widget _lines(BuildContext context, List<CatalogBook> books) {
    final side = WideRoom.sideOf(context) - UiEdge.page;
    final room = MediaQuery.sizeOf(context).width - 2 * side;
    final columns = (room / _line).floor().clamp(1, 3);
    final rows = (books.length / columns).ceil();
    return SliverPadding(
      padding: EdgeInsets.symmetric(horizontal: side),
      sliver: SliverList.builder(
        itemCount: rows,
        itemBuilder: (context, row) => ArrowReach(
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (var i = row * columns; i < (row + 1) * columns; i++)
                Expanded(
                  child: i < books.length
                      ? Measured(
                          ShelfRow(
                            widget.session,
                            books[i],
                            open,
                            last: row == rows - 1,
                          ),
                        )
                      : const SizedBox.shrink(),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class WideLibraryWaiting extends StatelessWidget {
  const WideLibraryWaiting({super.key});

  @override
  Widget build(BuildContext context) {
    final fill = tabFill(Tones.of(context));
    final side = WideRoom.sideOf(context);
    final gap = displayOf(context).spacing;
    final width = MediaQuery.sizeOf(context).width - 2 * side;
    final across = WideLibrary.across(context, width);
    final cover = (width - (across - 1) * gap) / across;
    Widget shape(double wide, double tall, double corner) => DecoratedBox(
      decoration: BoxDecoration(
        color: fill,
        borderRadius: BorderRadius.circular(corner),
      ),
      child: SizedBox(width: wide, height: tall),
    );
    return Semantics(
      label: context.words.commonLoading,
      child: Padding(
        padding: EdgeInsets.symmetric(horizontal: side),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              spacing: 8,
              children: [
                for (final wide in const [70.0, 100.0, 100.0, 100.0])
                  shape(wide, 35, 20),
              ],
            ),
            const SizedBox(height: 22),
            for (var row = 0; row < 2; row++)
              Padding(
                padding: const EdgeInsets.only(bottom: 74),
                child: Row(
                  spacing: gap,
                  children: [
                    for (var i = 0; i < across; i++)
                      shape(cover, cover / .68, UiCorner.small),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Pill extends StatelessWidget {
  const _Pill(
    this.name, {
    required this.count,
    required this.chosen,
    required this.run,
  });
  final String name;
  final int? count;
  final bool chosen;
  final VoidCallback run;

  double measure(BuildContext context, TextRuler ruler) {
    double long(String words, [FontWeight weight = FontWeight.w400]) => ruler
        .width(words, PhoneText.second.size, weight: weight, tracking: -.2);
    return 30 +
        long(name, FontWeight.w600) +
        (count == null ? 0 : 7 + long(grouped(context, count!)));
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final ink = chosen ? tone.navigationCanvas : tone.ink;
    final said = count == null ? null : grouped(context, count!);
    return Semantics(
      selected: chosen,
      child: Press(
        [name, ?said].join(', '),
        run,
        DecoratedBox(
          decoration: BoxDecoration(
            color: chosen ? tone.ink : tabFill(tone),
            borderRadius: BorderRadius.circular(20),
          ),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 15, vertical: 8),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 7,
              children: [
                text(
                  name,
                  PhoneText.second.size,
                  weight: FontWeight.w600,
                  tracking: -.2,
                  color: ink,
                ),
                if (said != null)
                  text(
                    said,
                    PhoneText.second.size,
                    tracking: -.2,
                    color: chosen ? ink : quiet(context),
                  ),
              ],
            ),
          ),
        ),
        radius: 20,
        grow: false,
      ),
    );
  }
}

class _Door extends StatelessWidget {
  const _Door(this.door);
  final LibraryDoor door;

  static double measure(TextRuler ruler, String name) =>
      68 +
      ruler.width(
        name,
        PhoneText.second.size,
        weight: FontWeight.w600,
        tracking: -.2,
      );

  @override
  Widget build(BuildContext context) => Press(
    door.name,
    door.open,
    _face(context, door.name, Icons.chevron_right, sign: door.icon),
    radius: 20,
    grow: false,
  );

  static Widget _face(
    BuildContext context,
    String name,
    IconData end, {
    IconData? sign,
  }) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 7,
      children: [
        if (sign != null) WpGlyph(sign, size: 19, color: Tones.of(context).ink),
        text(
          name,
          PhoneText.second.size,
          weight: FontWeight.w600,
          tracking: -.2,
        ),
        WpGlyph(end, size: 15, color: quiet(context)),
      ],
    ),
  );
}

class _Doors extends StatelessWidget {
  const _Doors(this.doors);
  final List<LibraryDoor> doors;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Builder(
      builder: (anchor) => Press(
        words.wideBrowse,
        () async {
          final chosen = await showGlassMenu<VoidCallback>(
            anchor,
            dismiss: words.wideBrowse,
            items: [
              for (final door in doors)
                GlassMenuItem(door.open, door.name, door.icon),
            ],
          );
          chosen?.call();
        },
        _Door._face(context, words.wideBrowse, Icons.keyboard_arrow_down),
        radius: 20,
        grow: false,
      ),
    );
  }
}
