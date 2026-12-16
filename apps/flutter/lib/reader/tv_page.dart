import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../speech/dictation.dart';
import 'artwork.dart';
import 'display_options.dart';
import 'focus/menu.dart';
import 'focus/remote.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'plugins/views.dart';
import 'reading_session.dart';
import 'reading_tools.dart';

/// The reader keeps its layout and focus anchor behind the controls. A remote
/// has no text selection, so the note action always starts at the visible page.
class TvPage extends StatefulWidget {
  const TvPage(
    this.session,
    this.book,
    this.r, {
    required this.expanded,
    required this.reveal,
    required this.hide,
    required this.contents,
    required this.bookmarks,
    required this.ask,
    required this.about,
    required this.note,
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;

  final bool expanded;
  final VoidCallback reveal, hide, contents, bookmarks;
  final VoidCallback? ask, about;
  final ValueChanged<bool> note;
  final Widget child;
  @override
  State<TvPage> createState() => _TvPageState();
}

class _TvPageState extends State<TvPage> {
  final page = FocusNode(debugLabel: 'reading page');
  late final speech = Dictation().available();
  Future<List<PlayerAction>>? extensions;

  Future<List<PlayerAction>> readerViews() async {
    if (widget.session.offline) return [];
    final views = PluginViews(
      widget.session.api,
      PluginSlot.reader,
      book: widget.book.id,
      href: widget.r.href,
    );
    try {
      final items = await views.load();
      if (!mounted || views.href != widget.r.href) return [];
      return [
        for (final view in items)
          (
            view.title,
            () {
              if (mounted && widget.expanded && views.href == widget.r.href) {
                open(() => showReaderPlugin(context, views, view));
              }
            },
          ),
      ];
    } on Object {
      // An unavailable extension must not prevent using the built-in controls.
      return [];
    }
  }

  @override
  void didUpdateWidget(TvPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!oldWidget.expanded && widget.expanded) extensions = readerViews();
    if (oldWidget.expanded && !widget.expanded) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && !widget.expanded) page.requestFocus();
      });
    }
  }

  @override
  void dispose() {
    page.dispose();
    super.dispose();
  }

  KeyEventResult move(FocusNode _, KeyEvent event) {
    if (widget.expanded || event is KeyUpEvent) return KeyEventResult.ignored;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.arrowRight:
      case LogicalKeyboardKey.pageDown:
      case LogicalKeyboardKey.mediaFastForward:
      case LogicalKeyboardKey.space:
        widget.r.turnPage?.call(true);
      case LogicalKeyboardKey.arrowLeft:
      case LogicalKeyboardKey.pageUp:
      case LogicalKeyboardKey.mediaRewind:
        widget.r.turnPage?.call(false);
      case LogicalKeyboardKey.arrowDown:
      case LogicalKeyboardKey.select:
      case LogicalKeyboardKey.enter:
      case LogicalKeyboardKey.numpadEnter:
      case LogicalKeyboardKey.contextMenu:
        widget.reveal();
      default:
        return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  void open(VoidCallback action) {
    widget.hide();
    action();
  }

  Future<void> menu(bool more, bool compact) async {
    final canSpeak = more && widget.session.api.isDisplay && await speech;
    if (!mounted || !widget.expanded) return;
    final w = context.words,
        tools = ReadingTools(widget.session, widget.book, widget.r);
    await focusMenu(
      context,
      widget.r,
      more: more,
      tv: true,
      inset: EdgeInsets.fromLTRB(92, 60, 92, compact ? 334 : 386),
      extensions: more ? extensions : null,
      actions: more
          ? [
              (w.tvReaderBookmarks, () => open(widget.bookmarks)),
              (
                canSpeak ? w.tvReaderSpeakNote : w.tvReaderNote,
                () => open(() => widget.note(canSpeak)),
              ),
              if (widget.about case final action?)
                (w.tvReaderAboutBook, () => open(action)),
            ]
          : [(w.readerMoreDisplay, () => open(() => tools.display(context)))],
    );
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.r, words = context.words;
    final chapter = r.chapter(r.href);
    final heading = chapter == null
        ? words.readerThisSection
        : words.readerNumberedChapter(chapter);
    final ink = pageInk(r);
    final visible = widget.expanded;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (!AccessScope.opaque(context) && PageTone.of(r) == PageTone.night)
          IgnorePointer(
            child: BookLight(
              widget.session,
              widget.book,
              const DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [Color(0x660a0a0b), base],
                    stops: [0, .55],
                  ),
                ),
              ),
              dim: .72,
            ),
          ),
        ExcludeSemantics(
          excluding: visible,
          child: ExcludeFocus(
            excluding: visible,
            child: Focus(
              focusNode: page,
              autofocus: true,
              onKeyEvent: move,
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: widget.reveal,
                child: Column(
                  children: [
                    Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 92,
                        vertical: 36,
                      ),
                      child: Row(
                        children: [
                          Expanded(
                            child: text(
                              words.tvReaderTitleChapter(
                                widget.book.title,
                                heading,
                              ),
                              22,
                              color: ink.withValues(alpha: .72),
                              lines: 1,
                            ),
                          ),
                          if (!visible)
                            text(
                              words.tvReaderSelectForControls,
                              19,
                              color: ink.withValues(alpha: .62),
                              lines: 1,
                            ),
                        ],
                      ),
                    ),
                    Expanded(child: widget.child),
                  ],
                ),
              ),
            ),
          ),
        ),
        if (visible) ...[
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: widget.hide,
            child: const DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [
                    Color(0xbd0a0a0b),
                    Color(0xbd0a0a0b),
                    Color(0xfd0a0a0b),
                    base,
                  ],
                  stops: [0, .40, .61, 1],
                ),
              ),
            ),
          ),
          RemotePlayer(
            widget.session,
            widget.book,
            r,
            page: (
              hide: widget.hide,
              contents: () => open(widget.contents),
              ask: widget.ask == null ? null : () => open(widget.ask!),
              xray: () => open(
                () =>
                    ReadingTools(widget.session, widget.book, r).xray(context),
              ),
              menu: menu,
            ),
          ),
        ],
      ],
    );
  }
}
