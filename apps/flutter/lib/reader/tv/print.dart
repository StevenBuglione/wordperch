import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/print_camera.dart';
import '../../kit.dart';
import '../../ui/symbol_view.dart';
import '../components.dart';
import '../corners/icons.dart';
import '../couch/music.dart';
import '../front/couch/lit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../place_store.dart';
import '../print_controller.dart';
import '../reading_session.dart';
import 'contents.dart';
import 'foot.dart';
import 'held.dart';
import 'pages.dart';
import 'print_end.dart';
import 'print_panels.dart';
import 'print_view.dart';
import 'row.dart';

class TvPrint extends StatefulWidget {
  const TvPrint(
    this.r,
    this.session,
    this.book,
    this.places,
    this.close, {
    required this.back,
    super.key,
  });
  final ReadingSession r;
  final LibrarySession session;
  final CatalogBook book;
  final Places places;
  final Future<void> Function({CatalogBook? next}) close;
  final VoidCallback back;

  @override
  State<TvPrint> createState() => _TvPrintState();
}

class _TvPrintState extends State<TvPrint> {
  late final p = PrintController(
    r,
    widget.places,
    widget.session.notes,
    widget.book.id,
  );
  final _node = FocusNode(debugLabel: 'the pages');
  final _held = HeldKey();
  final _pressed = <LogicalKeyboardKey>{};
  Timer? _idle, _telling;
  bool _shown = false, _tells = false;
  int _at = 0;
  Size _screen = Size.zero;
  PrintCamera? _camera;
  Object? _seen;

  static const _patience = Duration(seconds: 6);
  static const _told = Duration(milliseconds: 3200);
  static const _turns = Duration(milliseconds: 420);
  static const _pans = Duration(milliseconds: 260);

  ReadingSession get r => widget.r;
  bool get _rtl => p.layout.comic && r.look.rightToLeft(p.layout.rtl);
  List<List<int>> get _views => p.views(r.look.comicLayout(true) == 'two');
  int get _current => _views.indexWhere((view) => view.contains(p.page));

  @override
  void initState() {
    super.initState();
    p.addListener(_changed);
    widget.places.addListener(_changed);
    r
      ..addListener(_changed)
      ..turnPage = _next;
    _tell();
  }

  @override
  void dispose() {
    _idle?.cancel();
    _telling?.cancel();
    widget.places.removeListener(_changed);
    r.removeListener(_changed);
    if (r.turnPage == _next) r.turnPage = null;
    if (r.cancelSeek == _step) r.cancelSeek = null;
    _held.dispose();
    _node.dispose();
    p.dispose();
    super.dispose();
  }

  void _changed() {
    if (mounted) setState(() {});
  }

  void _next(bool next) => _turn(next ? 1 : -1);

  void _tell() {
    _telling?.cancel();
    _tells = true;
    _telling = Timer(_told, () {
      if (mounted) setState(() => _tells = false);
    });
  }

  void _step() {
    if (p.end) return p.to(_views.last.first);
    if (_shown) return _hide();
    if (p.zoom > 1) p.scale(1);
  }

  void _reveal([int at = 0]) {
    setState(() {
      _shown = true;
      _tells = false;
      _at = at;
    });
    _wait();
  }

  void _hide() {
    _idle?.cancel();
    if (_shown) setState(() => _shown = false);
  }

  void _wait() {
    _idle?.cancel();
    _idle = Timer(_patience, () {
      if (!mounted || !_shown) return;
      final busy =
          ModalRoute.of(context)?.isCurrent != true ||
          MediaQuery.accessibleNavigationOf(context);
      busy ? _wait() : _hide();
    });
  }

  void _turn(int sign, {bool closer = false}) {
    if (p.end) {
      if (sign < 0) p.to(_views.last.first);
      return;
    }
    final views = _views, to = _current + sign;
    if (to >= views.length) {
      if (p.layout.comic) unawaited(p.finish());
      return;
    }
    if (to < 0) return;
    p.to(views[to].first, keepsZoom: closer);
    if (!closer) return;
    _camera = _opening(atEnd: sign < 0);
    _seen = _sight;
  }

  PrintCamera _opening({bool atEnd = false}) => PrintCamera.opening(
    screen: _screen,
    pages: TvPrintView.sizes(p, _views[_current], _screen),
    zoom: p.zoom,
    rtl: _rtl,
    atEnd: atEnd,
  );

  Object get _sight => (_views[_current].join('-'), p.zoom, _rtl, _screen);

  PrintCamera _look(Size screen) {
    _screen = screen;
    final sight = _sight;
    if (_camera case final camera? when sight == _seen) return camera;
    _seen = sight;
    return _camera = _opening();
  }

  void _pan(PrintCamera? to, int sign) {
    if (to == null) return _turn(sign, closer: true);
    setState(() => _camera = to);
  }

  static final _confirm = {
    LogicalKeyboardKey.select,
    LogicalKeyboardKey.enter,
    LogicalKeyboardKey.numpadEnter,
    LogicalKeyboardKey.gameButtonA,
    LogicalKeyboardKey.space,
  };

  void _zoom() => p.scale(PrintCamera.after(p.zoom));

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    if (event is KeyUpEvent) {
      _pressed.remove(key);
      return KeyEventResult.ignored;
    }
    if (event is KeyDownEvent) _pressed.add(key);
    if (!_pressed.contains(key)) return KeyEventResult.handled;
    if (key == LogicalKeyboardKey.escape) {
      if (event is KeyDownEvent) widget.back();
      return KeyEventResult.handled;
    }
    final done = _shown ? _inRow(key, event) : _onPages(key, event);
    return done ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  bool _onPages(LogicalKeyboardKey key, KeyEvent event) {
    final camera = _camera, near = p.zoom > 1 && camera != null;
    void along(int side, {bool pages = false}) {
      if (!_held.takes(event, near && !pages ? _pans : _turns)) return;
      final sign = _rtl ? -side : side;
      if (near && !pages) return _pan(camera.sideways(side), sign);
      if (_held.held) _tell();
      _turn(pages ? side : sign);
    }

    switch (key) {
      case LogicalKeyboardKey.arrowRight:
        along(1);
      case LogicalKeyboardKey.arrowLeft:
        along(-1);
      case LogicalKeyboardKey.pageDown ||
          LogicalKeyboardKey.mediaFastForward ||
          LogicalKeyboardKey.mediaTrackNext:
        along(1, pages: true);
      case LogicalKeyboardKey.pageUp ||
          LogicalKeyboardKey.mediaRewind ||
          LogicalKeyboardKey.mediaTrackPrevious:
        along(-1, pages: true);
      case LogicalKeyboardKey.arrowDown when near:
        if (_held.takes(event, _pans)) _pan(camera.vertically(1), 1);
      case LogicalKeyboardKey.arrowUp when near:
        if (_held.takes(event, _pans)) _pan(camera.vertically(-1), -1);
      case LogicalKeyboardKey.arrowDown ||
          LogicalKeyboardKey.arrowUp ||
          LogicalKeyboardKey.contextMenu:
        if (event is KeyDownEvent) _reveal();
      case _ when _confirm.contains(key):
        if (event is KeyDownEvent) _zoom();
      default:
        return false;
    }
    return true;
  }

  bool _inRow(LogicalKeyboardKey key, KeyEvent event) {
    _wait();
    final items = _items(context.words);
    final rtl = Directionality.of(context) == TextDirection.rtl;
    void to(int next) => setState(() => _at = next.clamp(0, items.length - 1));
    switch (key) {
      case LogicalKeyboardKey.arrowLeft:
        to(_at + (rtl ? 1 : -1));
      case LogicalKeyboardKey.arrowRight:
        to(_at + (rtl ? -1 : 1));
      case LogicalKeyboardKey.arrowUp || LogicalKeyboardKey.contextMenu:
        _hide();
      case _ when _confirm.contains(key):
        if (event is KeyDownEvent) items[_at.clamp(0, items.length - 1)].run();
      default:
        return key == LogicalKeyboardKey.arrowDown;
    }
    return true;
  }

  Future<void> _run(Future<void> Function() act) async {
    try {
      await act();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  Future<T?> _over<T>(Future<T?> Function() open) async {
    final from = _at;
    _hide();
    final chosen = await open();
    if (chosen == null && mounted) _reveal(from);
    return chosen;
  }

  Future<void> _pages() async {
    final page = await _over(() => showTvPrintPages(context, p, widget.places));
    if (page != null && mounted) p.to(page);
  }

  Future<void> _contents() async {
    final place = await _over(
      () => showTvContents(context, r, widget.places, ways: false),
    );
    if (place == null || !mounted) return;
    p.to(p.layout.pageOf(r.edition.chapters[place.section], place.offset));
  }

  List<TvItem> _items(ReaderStrings w) {
    TvItem mark(
      String name,
      VoidCallback run, {
      IconData? icon,
      WpSymbol? symbol,
      bool chosen = false,
    }) => (
      name: name,
      icon: icon,
      symbol: symbol,
      chosen: chosen,
      spelled: false,
      run: run,
    );
    final saved = p.here.isNotEmpty, music = r.music;
    final near = PrintCamera.after(p.zoom) == 1;
    return [
      mark(
        w.pagesFoundPages,
        () => unawaited(_pages()),
        icon: Icons.grid_view_rounded,
      ),
      if (p.layout.hasText)
        mark(
          w.readerContents,
          () => unawaited(_contents()),
          icon: CornerIcons.contents,
        ),
      mark(
        saved ? w.readerRemoveBookmark : w.clientAddBookmark,
        () => unawaited(_run(p.toggleMark)),
        symbol: saved ? WpSymbol.bookmarkFilled : WpSymbol.bookmark,
        chosen: saved,
      ),
      mark(near ? w.clientResetZoom : w.clientZoomIn, () {
        _hide();
        _zoom();
      }, icon: near ? Icons.zoom_out : Icons.zoom_in),
      mark(
        w.readerComicDisplay,
        () => unawaited(_over(() => showTvPrintDisplay(context, r))),
        icon: Icons.tune,
      ),
      if (p.layout.hasText)
        mark(
          w.clientTextView,
          () => unawaited(_run(() => r.showPrinted(false))),
          icon: Icons.text_fields,
        ),
      if (music != null && music.offered)
        mark(
          w.musicTitle,
          () => unawaited(_over(() => openCouchMusic(context, music))),
          icon: CornerIcons.music,
        ),
    ];
  }

  String _place(ReaderStrings w) {
    final view = _views[_current], total = p.layout.pages.length;
    return view.length == 1
        ? w.readerComicPageOf(view.first + 1, total)
        : w.readerComicPagesOf(view.first + 1, view.last + 1, total);
  }

  @override
  Widget build(BuildContext context) {
    r.cancelSeek = _shown || p.end || p.zoom > 1 ? _step : null;
    if (p.end) {
      return TvPrintEnd(
        widget.session,
        widget.book,
        r,
        back: _step,
        close: widget.close,
      );
    }
    final words = context.words, told = _shown || _tells;
    return ToneScope(
      Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
      child: Focus(
        focusNode: _node,
        autofocus: true,
        onKeyEvent: _key,
        child: Stack(
          fit: StackFit.expand,
          children: [
            const ColoredBox(color: Colors.black),
            BookSky(widget.session, widget.book),
            LayoutBuilder(
              builder: (context, box) => TvPrintView(
                p,
                views: _views,
                current: _current,
                rtl: _rtl,
                camera: _look(box.biggest),
              ),
            ),
            IgnorePointer(
              child: AnimatedOpacity(
                opacity: told ? 1 : 0,
                duration: motion(context, 260),
                child: const _Shade(),
              ),
            ),
            Positioned(
              left: 96,
              right: 96,
              bottom:
                  TvPages.rowBottom +
                  (_shown ? TvPages.rowHeight + TvPages.rowName + 34 : 6),
              child: Semantics(
                liveRegion: true,
                child: AnimatedOpacity(
                  opacity: told ? 1 : 0,
                  duration: motion(context, 260),
                  child: _foot(words),
                ),
              ),
            ),
            Positioned(
              left: 96,
              right: 96,
              bottom: TvPages.rowBottom,
              height: TvPages.rowHeight,
              child: Center(
                child: TvRow(
                  [_items(words)],
                  at: _at,
                  shown: _shown,
                  point: (index) => setState(() => _at = index),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _foot(ReaderStrings words) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.3,
    child: Column(
      mainAxisSize: MainAxisSize.min,
      spacing: 18,
      children: [
        Row(
          spacing: 40,
          children: [
            Expanded(
              child: text(
                widget.book.title,
                28,
                weight: FontWeight.w600,
                lines: 1,
              ),
            ),
            text(
              _place(words),
              26,
              color: white.withValues(alpha: .84),
              lines: 1,
            ),
          ],
        ),
        Directionality(
          textDirection: _rtl ? TextDirection.rtl : TextDirection.ltr,
          child: TvLineOfPlace(
            (_views[_current].last + 1) / p.layout.pages.length,
            white,
          ),
        ),
      ],
    ),
  );
}

class _Shade extends StatelessWidget {
  const _Shade();

  @override
  Widget build(BuildContext context) => const Align(
    alignment: Alignment.bottomCenter,
    child: FractionallySizedBox(
      heightFactor: .46,
      widthFactor: 1,
      child: DecoratedBox(
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [Color(0x00000000), Color(0xb8000000), Color(0xf2000000)],
            stops: [0, .5, 1],
          ),
        ),
      ),
    ),
  );
}
