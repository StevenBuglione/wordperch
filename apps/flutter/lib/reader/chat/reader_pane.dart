import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show kIsWeb, defaultTargetPlatform;
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/offline/platform_store.dart';
import '../../domain/reading_question.dart';
import '../../domain/text_anchor.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../ask.dart';
import '../ask_controller.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../passage_lift.dart';
import 'pane_motion.dart';
import 'parked_question.dart';
import 'passage_deck.dart';
import 'phone_passage.dart';

Future<void> askFromReading(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, [
  String? prompt,
  int? chapter,
]) async {
  if (!session.reader.canAsk || session.offline) return;
  final host = context.findAncestorStateOfType<ReaderAskHostState>();
  if (!session.api.isDisplay && !displayOf(context).couch && host != null) {
    host.open(ReadingQuestion(prompt: prompt, chapter: chapter));
    return;
  }
  await showPage<void>(
    context,
    Scaffold(
      backgroundColor: base,
      body: SafeArea(
        child: Column(
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: circle(
                context.words.adminBackToReading,
                Icons.arrow_back_ios_new,
                () => Navigator.pop(context),
                flat: true,
              ),
            ),
            Expanded(
              child: AskPage(
                session,
                book: book,
                question: prompt,
                askNow: prompt != null,
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

class ReaderAskHost extends StatefulWidget {
  const ReaderAskHost(
    this.session,
    this.book, {
    required this.child,
    this.onRestore,
    this.takeQuestion,
    this.passageActions,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final Widget child;
  final VoidCallback? onRestore;
  final ParkedQuestion? Function()? takeQuestion;
  final PassageActions Function(ReadingPassage)? passageActions;
  @override
  State<ReaderAskHost> createState() => ReaderAskHostState();
}

enum _Layout { sheet, dock, floating, full }

class ReaderAskHostState extends State<ReaderAskHost>
    with SingleTickerProviderStateMixin {
  late final _motion = PaneMotion(this);
  bool get sheet => MediaQuery.sizeOf(context).width < 840;
  @override
  void dispose() {
    _motion.dispose();
    super.dispose();
  }

  void resize(bool full) {
    setState(() => _full = full);
    _motion.move(context, full ? 2 : 1);
  }

  void restore() {
    widget.onRestore?.call();
    setState(() => _bar = false);
    _motion.move(context, _full ? 2 : 1);
  }

  void hide(VoidCallback done) {
    FocusManager.instance.primaryFocus?.unfocus();
    final d = displayOf(context);
    if (!_bar && (sheet || d.short || d.sidePanels && !_floating)) {
      _motion.move(context, 0, after: done);
    } else {
      _motion.level.value = 0;
      done();
    }
  }

  ReadingQuestion? _question;
  bool get hasQuestion => _question != null;
  bool get minimized => hasQuestion && _bar;
  ReadingPassage? _passage;
  bool _draft = false;
  bool _bar = false, _full = false, _floating = false;
  GlobalKey<AskPageState> _key = GlobalKey();
  AskController? _resume;

  ParkedQuestion? park() {
    final page = _key.currentState;
    final question = _question;
    if (page == null || question == null || !_bar) return null;
    return ParkedQuestion(
      page.park(),
      widget.book.id,
      question,
      _passage,
      _full,
    );
  }

  @override
  void initState() {
    super.initState();
    final parked = widget.takeQuestion?.call();
    if (parked != null) {
      if (parked.belongsTo(widget.session, widget.book.id)) {
        _resume = parked.controller;
        _question = parked.question;
        _bar = true;
        _full = parked.full;
        _passage = parked.passage;
        if (parked.passage case final passage?) {
          _motion.anchored = true;
          final actions = widget.passageActions?.call(passage);
          _annotate = actions?.annotate;
          _talk = actions?.talk;
        }
      } else {
        parked.controller.dispose();
      }
    }
    if (!widget.session.api.isDisplay &&
        !widget.session.offline &&
        widget.session.reader.canAsk) {
      unawaited(_preference());
    }
  }

  Future<void> _preference() async {
    const name = 'ask.pane';
    try {
      bool floating = false;
      await platformStore()?.access([
        name,
      ], (values) => floating = values[name] == 'floating');
      if (mounted && floating) setState(() => _floating = true);
    } on Object catch (_) {}
  }

  final _deck = GlobalKey<PassageDeckState<PassageChoice>>();
  AnnotatePassage? _annotate;
  Future<VoidCallback?>? _talk;
  Future<void> source(ReadingQuestion question) async {
    final quote = question.quote;
    if (quote == null) return;
    final action = _annotate;
    final talk = _talk;
    final d = displayOf(context);
    double? sheetHeight;
    final edit = d.readerChrome
        ? await showPhonePassage(
            context,
            label: question.chapter == null
                ? widget.book.title
                : context.words.studyWhenChapter(
                    widget.book.title,
                    question.chapter,
                  ),
            quote: quote,
            selected: true,
            deck: _deck.currentState,
            canAnnotate: action != null,
            onNoteHeight: d.mobile && !d.short ? (h) => sheetHeight = h : null,
            talk: talk,
          )
        : await showPanel<PassageChoice>(
            context,
            Builder(
              builder: (c) {
                final w = c.words;
                return Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: text(w.aiSelectedPassage, 20, bold: true),
                        ),
                        circle(
                          w.commonClose,
                          Icons.close,
                          () => Navigator.pop(c),
                          flat: true,
                        ),
                      ],
                    ),
                    gap(12),
                    text(quote, 21, book: true, height: 1.42),
                    gap(16),
                    text(widget.book.title, 15, color: muted),
                    if (action != null) ...[gap(20), _addNote(c)],
                  ],
                );
              },
            ),
          );
    if (!mounted || _question != question) return;
    if (edit == PassageChoice.note) {
      await action?.call(sheetHeight: sheetHeight);
    }
    if (edit == PassageChoice.talk) {
      final start = await talk;
      if (mounted && _question == question) start?.call();
    }
  }

  Widget _addNote(BuildContext c) => action(
    c.words.clientAddNote,
    Icons.edit_note,
    () => Navigator.pop(c, PassageChoice.note),
    primary: true,
  );

  void open(
    ReadingQuestion question, {
    ({String href, ReadRange range})? anchor,
    AnnotatePassage? annotate,
    Future<VoidCallback?>? talk,
  }) {
    final s = widget.session;
    if (!s.reader.canAsk ||
        s.offline ||
        s.api.isDisplay ||
        displayOf(context).couch) {
      return;
    }
    _deck.currentState?.back();
    if (_bar && question.quote == null && question.prompt == null) {
      restore();
      return;
    }
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      _draft = false;
      _key = GlobalKey();
      _resume = null;
      _question = question;
      _passage = switch ((anchor, question.quote)) {
        (final location?, final quote?) => (
          href: location.href,
          range: location.range,
          quote: quote,
        ),
        _ => null,
      };
      _annotate = annotate;
      _talk = talk;
      _motion.anchored = _passage != null;
      _full = false;
      _bar = false;
    });
    _motion.move(context, 1);
  }

  bool dismiss() {
    if (_deck.currentState?.back() ?? false) return true;
    if (_question == null) return false;
    if (!_bar && _draft && (sheet || displayOf(context).readerChrome)) {
      minimize();
      return true;
    }
    return close();
  }

  bool close() {
    if (_question == null) return false;
    hide(
      () => setState(() {
        _question = null;
        _resume = null;
        _passage = null;
        _annotate = null;
        _talk = null;
      }),
    );
    return true;
  }

  void minimize() {
    hide(() => setState(() => _bar = true));
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (c, b) {
      final width = b.maxWidth;
      final display = displayOf(c);
      final portrait = display.readerChrome && !display.short && width < 840;
      final safe = MediaQuery.paddingOf(c).top;
      final baseTone = Tones.of(c);
      final phone = portrait && display.mobile;
      final tone = phone
          ? baseTone.forPhone(increasedContrast: MediaQuery.highContrastOf(c))
          : baseTone;
      final keyboard = MediaQuery.viewInsetsOf(c).bottom;
      final height = math.max(0.0, b.maxHeight - keyboard);
      final nativeTablet =
          !kIsWeb &&
          MediaQuery.sizeOf(c).shortestSide >= 600 &&
          {
            TargetPlatform.android,
            TargetPlatform.iOS,
          }.contains(defaultTargetPlatform);
      final layout = _full || display.short && keyboard > 0
          ? _Layout.full
          : width < 840
          ? _Layout.sheet
          : _floating
          ? _Layout.floating
          : _Layout.dock;
      final question = _question;
      final active = question != null && !_bar;
      final modal =
          active && (layout == _Layout.sheet || layout == _Layout.full);
      final panelWidth = display.short
          ? width * .5
          : (width * .37).clamp(340.0, 440.0);
      final sliding = display.sidePanels && width >= 840 && !_floating;
      final onLeft = sliding
          ? Directionality.of(c) == TextDirection.rtl
          : nativeTablet;
      final inset = active && (layout == _Layout.dock || sliding)
          ? panelWidth + 1
          : 0.0;
      final about = c.words.studyAskAbout(widget.book.title);
      final top = math.min(80.0, height * .18);
      final rest = _motion.rest(Size(width, height));
      final anchored = portrait && display.mobile && _passage != null;
      final rect = switch (layout) {
        _Layout.dock => Rect.fromLTWH(
          nativeTablet ? 0 : width - panelWidth,
          0,
          panelWidth,
          height,
        ),
        _Layout.sheet => Rect.fromLTWH(
          0,
          height < 260 ? 0 : height * rest,
          width,
          height < 260 ? height : height * (1 - rest),
        ),
        _Layout.floating => Rect.fromLTWH(
          width - 444,
          top,
          420,
          math.min(height - top, (height - 240).clamp(320.0, 720.0)),
        ),
        _Layout.full => Rect.fromLTWH(0, 0, width, height),
      };
      final radius = switch (layout) {
        _Layout.sheet => const BorderRadius.vertical(top: Radius.circular(28)),
        _Layout.floating => BorderRadius.circular(20),
        _ => BorderRadius.zero,
      };
      return Stack(
        fit: StackFit.expand,
        children: [
          AnimatedBuilder(
            animation: _motion.level,
            builder: (c, child) {
              final edge = sliding
                  ? inset * _motion.level.value.clamp(0.0, 1.0)
                  : inset;
              return Padding(
                padding: EdgeInsets.only(
                  left: onLeft ? edge : 0,
                  right: onLeft ? 0 : edge,
                ),
                child: child,
              );
            },
            child: ExcludeFocus(
              excluding: modal,
              child: ExcludeSemantics(
                excluding: modal,
                child: PhoneQuestionSlot(
                  display.readerChrome && question != null && _bar
                      ? PhoneQuestionBar(about, restore, close)
                      : null,
                  passage: _passage,
                  window: anchored && !_bar
                      ? PassageWindow(
                          _motion.level,
                          b.maxHeight * _motion.rest(Size(width, b.maxHeight)) -
                              safe,
                        )
                      : null,
                  child: widget.child,
                ),
              ),
            ),
          ),
          if (question != null) ...[
            Positioned.fill(
              child: modal
                  ? AnimatedBuilder(
                      animation: _motion.level,
                      builder: (context, child) => ModalBarrier(
                        color: Colors.black.withValues(
                          alpha:
                              (anchored ||
                                      display.portraitTablet && _passage != null
                                  ? .33
                                  : .52) *
                              _motion.level.value.clamp(0.0, 1.0),
                        ),
                        dismissible: !_full,
                        onDismiss: dismiss,
                        semanticsLabel: context.words.commonClose,
                      ),
                    )
                  : const SizedBox.shrink(),
            ),
            AnimatedBuilder(
              animation: _motion.level,
              builder: (context, child) {
                final expanded = (_motion.level.value - 1).clamp(0.0, 1.0);
                final position = sliding
                    ? _motion.dock(
                        Size(width, height),
                        panelWidth,
                        fromLeft: onLeft,
                      )
                    : display.short && width >= 840
                    ? rect.translate(
                        rect.width * (1 - _motion.level.value.clamp(0.0, 1.0)),
                        0,
                      )
                    : _motion.place(
                        rect,
                        Size(width, height),
                        sheet: width < 840,
                      );
                return Positioned.fromRect(
                  rect: position,
                  child: Offstage(
                    offstage: _bar,
                    child: Material(
                      color: portrait
                          ? Color.lerp(
                              tone.raised,
                              phone ? tone.navigationCanvas : tone.canvas,
                              expanded,
                            )
                          : base,
                      borderRadius: portrait
                          ? BorderRadius.vertical(
                              top: Radius.circular(32 * (1 - expanded)),
                            )
                          : radius,
                      clipBehavior: Clip.antiAlias,
                      elevation: layout == _Layout.floating ? 18 : 0,
                      child: Padding(
                        padding: EdgeInsets.only(
                          top: portrait ? safe * expanded : 0,
                        ),
                        child: ToneScope(tone, child: child!),
                      ),
                    ),
                  ),
                );
              },
              child: ExcludeFocus(
                excluding: _bar,
                child: Semantics(
                  container: true,
                  label: about,
                  child: SafeArea(
                    top: !portrait && layout != _Layout.sheet,
                    bottom: !portrait || keyboard == 0,
                    child: PassageDeck<PassageChoice>(
                      key: _deck,
                      child: AskPage(
                        widget.session,
                        key: _key,
                        resume: _resume,
                        book: widget.book,
                        origin: question,
                        onDraftChanged: (v) => _draft = v,
                        question: question.first,
                        askNow: question.first != null,
                        paneHeader: (title) => _PaneHeader(
                          title,
                          close: _full || anchored ? dismiss : close,
                          annotate: anchored ? _annotate : null,
                          motion: width < 840 || sliding ? _motion : null,
                          height: height,
                          resize: resize,
                          source: question.quote == null
                              ? null
                              : () => source(question),
                          expand: _full ? null : () => resize(true),
                          minimize: minimize,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
            if (_bar && !display.readerChrome)
              Positioned(
                left: 16,
                right: 16,
                top: top,
                child: Center(
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 520),
                    child: Material(
                      color: Tones.of(c).raised,
                      elevation: 12,
                      borderRadius: BorderRadius.circular(28),
                      child: Padding(
                        padding: const EdgeInsets.fromLTRB(20, 6, 8, 6),
                        child: Row(
                          children: [
                            Expanded(child: text(about, 15, lines: 1)),
                            TextButton(
                              onPressed: restore,
                              child: Text(context.words.aiOpen),
                            ),
                            TextButton(
                              onPressed: dismiss,
                              child: Text(context.words.commonClose),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ],
      );
    },
  );
}

class _PaneHeader extends StatelessWidget {
  const _PaneHeader(
    this.title, {
    required this.close,
    required this.height,
    required this.resize,
    required this.motion,
    required this.minimize,
    required this.expand,
    required this.source,
    required this.annotate,
  });
  final String title;
  final VoidCallback close, minimize;
  final VoidCallback? expand, source, annotate;
  final PaneMotion? motion;
  final double height;
  final ValueChanged<bool> resize;
  @override
  Widget build(BuildContext context) {
    final travel = motion;
    void finish([double? velocity]) =>
        travel?.finish(context, expand == null, velocity, resize, minimize);
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onVerticalDragStart: travel == null ? null : (_) => travel.begin(height),
      onVerticalDragUpdate: travel == null
          ? null
          : (d) => travel.update(context, d.delta.dy, height),
      onVerticalDragEnd: travel == null
          ? null
          : (d) => finish(d.primaryVelocity ?? 0),
      onVerticalDragCancel: travel == null ? null : finish,
      child: Listener(
        behavior: HitTestBehavior.opaque,
        onPointerCancel: (_) => finish(),
        child: displayOf(context).readerChrome
            ? PhoneAskHeader(
                title: title,
                draggable: travel != null,
                close: close,
                minimize: minimize,
                expand: expand,
                source: source,
                annotate: annotate,
                restore: () => resize(false),
              )
            : Stack(
                alignment: Alignment.topCenter,
                children: [
                  if (travel != null && expand != null)
                    Container(
                      width: 38,
                      height: 4,
                      decoration: BoxDecoration(
                        color: muted.withValues(alpha: .44),
                        borderRadius: BorderRadius.circular(4),
                      ),
                    ),
                  Padding(
                    padding: EdgeInsets.only(
                      top: travel != null && expand != null ? 6 : 0,
                    ),
                    child: Row(
                      children: [
                        if (expand == null)
                          IconButton(
                            tooltip: context.words.adminBackToReading,
                            onPressed: close,
                            icon: const WpGlyph(
                              Icons.arrow_back_ios_new,
                              size: 18,
                            ),
                          ),
                        Expanded(
                          child: source == null
                              ? Semantics(
                                  header: true,
                                  child: text(
                                    title,
                                    15,
                                    lines: 1,
                                    bold: true,
                                    color: muted,
                                  ),
                                )
                              : Press(
                                  context.words.aiSelectedPassage,
                                  source!,
                                  SizedBox(
                                    height: 44,
                                    child: Row(
                                      spacing: 6,
                                      children: [
                                        const WpGlyph(
                                          Icons.format_quote_rounded,
                                          size: 19,
                                        ),
                                        Flexible(
                                          child: text(
                                            context.words.aiSelectedPassage,
                                            15,
                                            lines: 1,
                                            bold: true,
                                          ),
                                        ),
                                        const WpGlyph(
                                          Icons.expand_more,
                                          size: 16,
                                        ),
                                      ],
                                    ),
                                  ),
                                ),
                        ),
                        if (expand != null) ...[
                          IconButton(
                            tooltip: context.words.aiOpenFullScreen,
                            onPressed: expand,
                            icon: const WpGlyph(Icons.open_in_new, size: 18),
                          ),
                          IconButton(
                            tooltip: context.words.studyMinimize,
                            onPressed: minimize,
                            icon: const WpGlyph(Icons.remove, size: 18),
                          ),
                          IconButton(
                            tooltip: context.words.commonClose,
                            onPressed: close,
                            icon: const WpGlyph(Icons.close, size: 18),
                          ),
                        ],
                      ],
                    ),
                  ),
                ],
              ),
      ),
    );
  }
}
