import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'dart:math' as math;
import 'package:flutter/foundation.dart' show kIsWeb, defaultTargetPlatform;
import 'package:flutter/material.dart';
import '../../data/catalog.dart';
import '../../data/offline/platform_store.dart';
import '../../domain/reading_question.dart';
import '../../kit.dart';
import '../ask.dart';
import '../components.dart';
import '../library_session.dart';

/// X-Ray, word lookup and passage actions leave their own modal first.
Future<void> askFromReading(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, [
  String? prompt,
]) async {
  if (!session.reader.canAsk || session.offline) return;
  final host = context.findAncestorStateOfType<ReaderAskHostState>();
  if (!session.api.isDisplay && !displayOf(context).couch && host != null) {
    host.open(ReadingQuestion(prompt: prompt));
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

/// Both the reader and the chat have one stable element through resizing,
/// minimising and expanding. The layout can never trigger a second launch.
class ReaderAskHost extends StatefulWidget {
  const ReaderAskHost(
    this.session,
    this.book, {
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final Widget child;
  @override
  State<ReaderAskHost> createState() => ReaderAskHostState();
}

enum _Layout { sheet, dock, floating, full }

class ReaderAskHostState extends State<ReaderAskHost> {
  ReadingQuestion? _question;
  bool _bar = false, _full = false, _floating = false;
  Key _key = UniqueKey();

  @override
  void initState() {
    super.initState();
    if (!widget.session.api.isDisplay &&
        !widget.session.offline &&
        widget.session.reader.canAsk) {
      _preference();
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
    } catch (_) {
      /* A missing device preference uses Kotlin's docked default. */
    }
  }

  void open(ReadingQuestion question) {
    final s = widget.session;
    if (!s.reader.canAsk ||
        s.offline ||
        s.api.isDisplay ||
        displayOf(context).couch) {
      return;
    }
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      _key = UniqueKey();
      _question = question;
      _full = false;
      _bar = false;
    });
  }

  bool dismiss() {
    if (_question == null) return false;
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() => _question = null);
    return true;
  }

  void minimize() {
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() => _bar = true);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (c, b) {
      final width = b.maxWidth;
      final keyboard = MediaQuery.viewInsetsOf(c).bottom;
      final height = math.max(0.0, b.maxHeight - keyboard);
      final nativeTablet =
          !kIsWeb &&
          MediaQuery.sizeOf(c).shortestSide >= 600 &&
          {
            TargetPlatform.android,
            TargetPlatform.iOS,
          }.contains(defaultTargetPlatform);
      final layout = _full
          ? _Layout.full
          : width < 840
          ? _Layout.sheet
          : _floating
          ? _Layout.floating
          : _Layout.dock;
      final question = _question;
      final active = question != null && !_bar;
      final modal = active && (layout == _Layout.sheet || _full);
      final panelWidth = (width * .37).clamp(340.0, 440.0);
      final inset = active && layout == _Layout.dock ? panelWidth + 1 : 0.0;
      final about = 'Ask about ${widget.book.title}';
      final top = math.min(80.0, height * .18);
      final rect = switch (layout) {
        _Layout.dock => Rect.fromLTWH(
          nativeTablet ? 0 : width - panelWidth,
          0,
          panelWidth,
          height,
        ),
        _Layout.sheet => Rect.fromLTWH(
          0,
          height < 260 ? 0 : height * .28,
          width,
          height < 260 ? height : height * .72,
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
        _Layout.sheet => const BorderRadius.vertical(top: Radius.circular(20)),
        _Layout.floating => BorderRadius.circular(20),
        _ => BorderRadius.zero,
      };
      return Stack(
        fit: StackFit.expand,
        children: [
          Padding(
            padding: EdgeInsets.only(
              left: nativeTablet ? inset : 0,
              right: nativeTablet ? 0 : inset,
            ),
            child: ExcludeFocus(
              excluding: modal,
              child: ExcludeSemantics(excluding: modal, child: widget.child),
            ),
          ),
          if (question != null) ...[
            Positioned.fill(
              child: modal
                  ? ModalBarrier(
                      color: Colors.black54,
                      dismissible: !_full,
                      onDismiss: dismiss,
                      semanticsLabel: context.words.commonClose,
                    )
                  : const SizedBox.shrink(),
            ),
            Positioned.fromRect(
              rect: rect,
              child: Offstage(
                offstage: _bar,
                child: ExcludeFocus(
                  excluding: _bar,
                  child: Semantics(
                    container: true,
                    label: about,
                    child: Material(
                      color: base,
                      borderRadius: radius,
                      clipBehavior: Clip.antiAlias,
                      elevation: layout == _Layout.floating ? 18 : 0,
                      child: SafeArea(
                        top: layout != _Layout.sheet,
                        child: AskPage(
                          widget.session,
                          key: _key,
                          book: widget.book,
                          origin: question,
                          question: question.first,
                          askNow: question.first != null,
                          paneHeader: (title) => _PaneHeader(
                            title,
                            close: dismiss,
                            expand: _full
                                ? null
                                : () => setState(() => _full = true),
                            minimize: minimize,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
            if (_bar)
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
                              onPressed: () => setState(() => _bar = false),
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

class _PaneHeader extends StatefulWidget {
  const _PaneHeader(
    this.title, {
    required this.close,
    required this.minimize,
    required this.expand,
  });
  final String title;
  final VoidCallback close, minimize;
  final VoidCallback? expand;
  @override
  State<_PaneHeader> createState() => _PaneHeaderState();
}

class _PaneHeaderState extends State<_PaneHeader> {
  double distance = 0;
  @override
  Widget build(BuildContext context) => GestureDetector(
    behavior: HitTestBehavior.opaque,
    onVerticalDragStart: (_) => distance = 0,
    onVerticalDragUpdate: (e) => distance += e.delta.dy,
    onVerticalDragEnd: (e) {
      if (distance > 64 || distance > 10 && (e.primaryVelocity ?? 0) > 550) {
        widget.close();
      }
    },
    child: Row(
      children: [
        if (widget.expand == null)
          IconButton(
            tooltip: context.words.adminBackToReading,
            onPressed: widget.close,
            icon: const WpGlyph(Icons.arrow_back_ios_new, size: 18),
          ),
        Expanded(
          child: Semantics(
            header: true,
            child: text(widget.title, 15, lines: 1, bold: true, color: muted),
          ),
        ),
        if (widget.expand != null) ...[
          IconButton(
            tooltip: context.words.aiOpenFullScreen,
            onPressed: widget.expand,
            icon: const WpGlyph(Icons.open_in_new, size: 18),
          ),
          IconButton(
            tooltip: context.words.studyMinimize,
            onPressed: widget.minimize,
            icon: const WpGlyph(Icons.remove, size: 18),
          ),
          IconButton(
            tooltip: context.words.commonClose,
            onPressed: widget.close,
            icon: const WpGlyph(Icons.close, size: 18),
          ),
        ],
      ],
    ),
  );
}
