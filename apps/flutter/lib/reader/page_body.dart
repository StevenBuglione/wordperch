import '../speech/dictation.dart';
import 'i18n/language.dart';
import 'passage_tools.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'chapter_surface.dart';
import 'chapter_scroll.dart';
import '../data/word_lookup.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../domain/text_anchor.dart';
import '../features/reader/word_stage.dart';
import '../kit.dart';
import 'components.dart';
import 'display_options.dart';
import 'page_layout.dart';
import 'reading_session.dart';

class PageBody extends StatefulWidget {
  const PageBody(
    this.reader,
    this.note,
    this.load, {
    this.lookup,
    this.reveal,
    this.speak,
    this.ask,
    this.highlight,
    required this.end,
    super.key,
  });
  final VoidCallback? reveal;
  final ReadingSession reader;
  final Widget end;
  final ValueChanged<PickedWord>? lookup;
  final void Function(String quote, bool explain)? ask;
  final ValueChanged<ReadRange> note;
  final ValueChanged<ReadRange>? speak;
  final ValueChanged<ReadRange>? highlight;
  final void Function(int chapter, int offset) load;
  @override
  State<PageBody> createState() => _PageBody();
}

class _PageBody extends State<PageBody> {
  late final mic = Dictation().available();
  PageLayout? layout;
  final tail = GlobalKey();
  TextSelection? selection;
  (String, int, int)? selectedPage;
  Timer? _visible, _pendingTap;
  double? tapX;
  void tap(bool continuous, void Function(bool) turn) {
    _pendingTap?.cancel();
    final x = tapX;
    _pendingTap = Timer(const Duration(milliseconds: 300), () {
      if (!mounted ||
          widget.reader.focus ||
          selection?.isCollapsed == false ||
          ModalRoute.of(context)?.isCurrent != true) {
        return;
      }
      if (!continuous && x != null && (x < .22 || x > .78)) {
        turn(x > .78);
      } else {
        widget.reveal?.call();
      }
    });
  }

  (String, int, int)? _seen;
  void expose(ReadingSession r, ReadRange visible) {
    r.visiblePage = visible;
    final target = (r.href, visible.start, visible.end);
    if (_seen == target) return;
    _seen = target;
    _visible?.cancel();
    _visible = Timer(const Duration(milliseconds: 650), () {
      if (!mounted ||
          r.focus ||
          r.href != target.$1 ||
          ModalRoute.of(context)?.isCurrent != true ||
          WidgetsBinding.instance.lifecycleState != AppLifecycleState.resumed) {
        return;
      }
      if (r.offset >= visible.start && r.offset < visible.end) {
        unawaited(r.journal.observe(r.href, r.text, r.offset, visible.end));
      }
    });
  }

  double drag = 0;
  int origin = 0;
  // Browser text shortcuts expect a native editable field. The chapter
  // is painted on a canvas, with a selection local to this text run.
  Future<void> copy(int from, int to, int base) async {
    final value = selection;
    if (value == null || !value.isValid || value.isCollapsed) return;
    final start = base + value.start, end = base + value.end;
    final source = widget.reader.text;
    if (start < from || end > to || !validOffsets(source, start, end)) return;
    try {
      await Clipboard.setData(
        ClipboardData(text: source.substring(start, end)),
      );
    } on PlatformException {
      if (mounted) {
        toast(context, context.words.clientSelectTheTextToCopyIt);
      }
    }
  }

  @override
  void dispose() {
    _pendingTap?.cancel();
    _visible?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.reader, d = displayOf(context);
    if (r.focus) {
      r.visiblePage = wordAt(r.text, r.offset)?.sentence;
      _visible?.cancel();
      selectedPage = null;
      _seen = null;
      return GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: r.toggle,
        onVerticalDragStart: (e) {
          origin = e.localPosition.dx >= context.size!.width - 60
              ? r.look.speedIndex
              : -1;
          drag = 0;
        },
        onVerticalDragUpdate: (e) {
          drag += e.delta.dy;
          if (origin >= 0 && drag.abs() > 20) {
            r.paceStep(origin - (drag / 42).round());
          }
        },
        onHorizontalDragEnd: (s) =>
            r.sentence((s.primaryVelocity ?? 0) < 0 ? 1 : -1),
        child: Center(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 22),
            child: PivotWord(d, r.word, r.prefs, serif: r.look.focusSerif),
          ),
        ),
      );
    }
    final look = r.look, ink = pageInk(r);
    final continuous = !d.couch && !look.paged;
    final columns = !d.couch && look.paged && d.w >= 980 && look.columns == 2
        ? 2
        : 1;
    const gutter = 64.0;
    final inset = d.couch
        ? look.inset(38)
        : look.pageMargin(d.mobile).clamp(8.0, d.w * .22);
    final normal = type(
      (d.couch
              ? 34.0
              : d.mobile
              ? 19.0
              : d.w >= 1100
              ? 21.0
              : 22.0) *
          look.scale,
      book: look.serif,
      bold: MediaQuery.boldTextOf(context),
      color: ink,
      height:
          (d.couch
              ? 1.47
              : d.mobile
              ? 31 / 19
              : 1.6) *
          look.spacing,
    );
    final style = normal.copyWith(
      fontFamily: r.pageFamily,
      letterSpacing: normal.fontSize! * look.letters,
      wordSpacing: normal.fontSize! * look.wordSpace,
    );
    final scaler = MediaQuery.textScalerOf(context);
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: d.couch
              ? 1250
              : look.measure(d.mobile) * columns +
                    (columns - 1) * gutter +
                    2 * inset,
        ),
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: inset),
          child: LayoutBuilder(
            builder: (c, b) {
              if (b.maxHeight < 50 || b.maxWidth < 30) {
                return const SizedBox.shrink();
              }
              final size = Size(
                (b.maxWidth - (columns - 1) * gutter) / columns,
                b.maxHeight - (d.couch ? 48 : 0),
              );
              final old = layout;
              if (old == null ||
                  old.style != style ||
                  old.scaler != scaler ||
                  old.size != size ||
                  old.markup != r.markup ||
                  old.dropCaps != look.dropCaps ||
                  old.justify != look.justify ||
                  old.source != r.text) {
                layout = PageLayout(
                  r.text,
                  style,
                  scaler,
                  size,
                  markup: r.markup,
                  dropCaps: look.dropCaps,
                  justify: look.justify,
                );
              }
              final current = layout!;
              final page = current.page(r.offset, columns: columns);
              final selectionBase = continuous ? 0 : page.start;
              final selectionEnd = continuous ? r.text.length : page.end;
              // Selections are relative to a spread, or to the entire chapter
              // while scrolling. Late markup must not change their anchors.
              final visible = (r.href, selectionBase, selectionEnd);
              if (selectedPage != visible) {
                selection = null;
                selectedPage = visible;
              }
              if (!continuous) expose(r, (start: page.start, end: page.end));
              void turn(bool next) {
                if (selection != null) setState(() => selection = null);
                if (next) {
                  if (page.end < r.text.length) {
                    r.seek(page.end);
                  } else if (d.couch &&
                      r.section + 1 < r.edition.chapters.length) {
                    widget.load(r.section + 1, 0);
                  } else {
                    final footer = tail.currentContext;
                    if (footer != null) {
                      Scrollable.ensureVisible(
                        footer,
                        alignment: 1,
                        duration: MediaQuery.disableAnimationsOf(context)
                            ? Duration.zero
                            : const Duration(milliseconds: 220),
                      );
                    }
                    r.seek(page.end);
                  }
                } else if (page.start > 0) {
                  r.seek(page.previous);
                } else if (d.couch && r.section > 0) {
                  widget.load(r.section - 1, -1);
                }
              }

              r.turnPage = (next) {
                if (mounted) turn(next);
              };
              PickedWord? picked(TextSelection? s) {
                if (widget.lookup == null ||
                    s == null ||
                    !s.isValid ||
                    s.isCollapsed) {
                  return null;
                }
                return PickedWord.from(r.text, (
                  start: selectionBase + s.start,
                  end: selectionBase + s.end,
                ));
              }

              final selected = selection;
              final pickedWord = picked(selected);
              void annotate() {
                if (selected != null &&
                    selected.isValid &&
                    !selected.isCollapsed) {
                  widget.note((
                    start: selectionBase + selected.start,
                    end: selectionBase + selected.end,
                  ));
                } else {
                  widget.note((start: selectionBase, end: selectionEnd));
                }
              }

              List<PassageAction> actions(TextSelection? value) {
                if (value == null ||
                    !value.isValid ||
                    value.isCollapsed ||
                    value.end > selectionEnd - selectionBase) {
                  return [];
                }
                final range = (
                  start: selectionBase + value.start,
                  end: selectionBase + value.end,
                );
                if (!validOffsets(r.text, range.start, range.end)) return [];
                final existing = r.markup?.overlap(range.start, range.end);
                final quote =
                    (existing?.quote ??
                            r.text.substring(range.start, range.end))
                        .trim();
                return [
                  if (widget.highlight != null)
                    (
                      existing == null
                          ? 'Highlight'
                          : existing.body.trim().isEmpty
                          ? 'Highlighted'
                          : 'Your note',
                      Icons.border_color_outlined,
                      () => widget.highlight!(range),
                    ),
                  ('Add note', Icons.edit_note, () => widget.note(range)),
                  if (widget.ask != null && quote.isNotEmpty) ...[
                    (
                      'Ask about selection',
                      Icons.chat_bubble_outline,
                      () => widget.ask!(quote, false),
                    ),
                    (
                      'Explain',
                      Icons.lightbulb_outline,
                      () => widget.ask!(quote, true),
                    ),
                  ],
                  if (picked(value) case final PickedWord word)
                    (
                      'Look up',
                      Icons.menu_book_outlined,
                      () => widget.lookup!(word),
                    ),
                ];
              }

              final tools = kIsWeb && !d.couch
                  ? actions(selected)
                  : const <PassageAction>[];
              Widget render(int start, int end) => SizedBox(
                width: double.infinity,
                child: ClipRect(
                  child: ChapterSurface(
                    reader: r,
                    layout: current,
                    start: start,
                    end: end,
                    buildText: (from, to) {
                      TextSelection relative(TextSelection s) => !s.isValid
                          ? s
                          : s.copyWith(
                              baseOffset: s.baseOffset + from - selectionBase,
                              extentOffset:
                                  s.extentOffset + from - selectionBase,
                            );
                      final hint = r.markup?.highlighted(
                        from,
                        to,
                        full: r.look.enabled('detail'),
                      );
                      final passage = SelectableText.rich(
                        current.span(from, to),
                        key: ValueKey((r.href, from, to)),
                        // Browser assistive technology should get the text,
                        // not the framework's disabled editing field.
                        semanticsLabel: kIsWeb
                            ? r.text.substring(from, to)
                            : null,
                        style: style,
                        textAlign: look.justify
                            ? TextAlign.justify
                            : TextAlign.start,
                        onTap: d.couch ? null : () => tap(continuous, turn),
                        onSelectionChanged: (s, _) {
                          if (!s.isCollapsed) _pendingTap?.cancel();
                          if (mounted) {
                            setState(() => selection = relative(s));
                          }
                        },
                        contextMenuBuilder: (context, state) =>
                            AdaptiveTextSelectionToolbar.buttonItems(
                              anchors: state.contextMenuAnchors,
                              buttonItems: [
                                if (!kIsWeb)
                                  for (final (label, _, run) in actions(
                                    relative(state.textEditingValue.selection),
                                  ))
                                    ContextMenuButtonItem(
                                      label: label,
                                      onPressed: () {
                                        state.hideToolbar();
                                        run();
                                      },
                                    ),
                                ...state.contextMenuButtonItems,
                              ],
                            ),
                      );
                      final readable = Semantics(
                        container: true,
                        hint: hint,
                        child: passage,
                      );
                      if (!kIsWeb) return readable;
                      return CallbackShortcuts(
                        bindings: {
                          const SingleActivator(
                            LogicalKeyboardKey.keyC,
                            control: true,
                          ): () =>
                              copy(from, to, selectionBase),
                          const SingleActivator(
                            LogicalKeyboardKey.keyC,
                            meta: true,
                          ): () =>
                              copy(from, to, selectionBase),
                        },
                        child: readable,
                      );
                    },
                  ),
                ),
              );
              Widget spread() {
                if (columns == 1) return render(page.start, page.end);
                final cut = current.page(page.start).end;
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: render(page.start, cut)),
                    const SizedBox(width: gutter),
                    Expanded(
                      child: cut < page.end
                          ? render(cut, page.end)
                          : const SizedBox.shrink(),
                    ),
                  ],
                );
              }

              final tailContent = KeyedSubtree(key: tail, child: widget.end);
              final surface = continuous
                  ? ChapterScroll(current, r.offset, render, tailContent, (
                      range,
                      moved,
                    ) {
                      final highlighted = selection;
                      if (highlighted != null &&
                          (highlighted.end <= range.start ||
                              highlighted.start >= range.end)) {
                        setState(() => selection = null);
                      }
                      if (moved && r.offset != range.start) r.seek(range.start);
                      expose(r, range);
                    }, key: ValueKey((r.href, current)))
                  : spread();
              Widget pageSurface = surface;
              if (!continuous && page.end == r.text.length) {
                pageSurface = SingleChildScrollView(
                  key: ValueKey((r.href, page.start)),
                  primary: false,
                  child: Column(
                    children: [
                      ConstrainedBox(
                        constraints: BoxConstraints(maxHeight: size.height),
                        child: surface,
                      ),
                      tailContent,
                    ],
                  ),
                );
              }
              if (!d.couch) {
                return Stack(
                  fit: StackFit.expand,
                  children: [
                    Listener(
                      onPointerDown: (e) {
                        tapX = e.position.dx / d.w;
                        _pendingTap?.cancel();
                      },
                      child: GestureDetector(
                        excludeFromSemantics: true,
                        behavior: HitTestBehavior.opaque,
                        onTap: () => tap(continuous, turn),
                        onHorizontalDragEnd: continuous
                            ? null
                            : (s) {
                                if ((s.primaryVelocity ?? 0).abs() > 100) {
                                  turn(s.primaryVelocity! < 0);
                                }
                              },
                        child: pageSurface,
                      ),
                    ),
                    if (tools.isNotEmpty)
                      Align(
                        alignment: Alignment.bottomCenter,
                        child: PassageTools(tools, ink, () {
                          FocusManager.instance.primaryFocus?.unfocus();
                          setState(() => selection = null);
                        }),
                      )
                    else if (selected != null && !selected.isCollapsed)
                      Align(
                        alignment: Alignment.bottomCenter,
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            if (pickedWord != null)
                              circle(
                                context.words.clientLookUp,
                                Icons.menu_book_outlined,
                                () => widget.lookup!(pickedWord),
                              ),
                            action(
                              context.words.clientAddNote,
                              Icons.edit_note,
                              annotate,
                            ),
                          ],
                        ),
                      ),
                  ],
                );
              }
              final content = GestureDetector(
                behavior: HitTestBehavior.opaque,
                onHorizontalDragEnd: (s) {
                  if ((s.primaryVelocity ?? 0).abs() > 100) {
                    turn(s.primaryVelocity! < 0);
                  }
                },
                child: Column(
                  children: [
                    Expanded(child: pageSurface),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        circle(
                          context.words.tvRemotePreviousPage,
                          Icons.chevron_left,
                          () => turn(false),
                          flat: true,
                          tint: ink,
                        ),
                        FutureBuilder<bool>(
                          future: mic,
                          builder: (context, ready) {
                            final prompt =
                                widget.speak != null && ready.data == true;
                            return action(
                              prompt
                                  ? context.words.tvReaderSpeakNote
                                  : context.words.tvReaderNote,
                              Icons.edit_note,
                              prompt
                                  ? () => widget.speak!((
                                      start: page.start,
                                      end: page.end,
                                    ))
                                  : annotate,
                              flat: true,
                              tint: ink,
                              tv: true,
                            );
                          },
                        ),
                        text(
                          '${(100 * r.fraction).round()}%',
                          15,
                          color: ink.withValues(alpha: .7),
                        ),
                        circle(
                          context.words.tvRemoteNextPage,
                          Icons.chevron_right,
                          () => turn(true),
                          flat: true,
                          tint: ink,
                        ),
                      ],
                    ),
                  ],
                ),
              );

              return Focus(
                autofocus: true,
                onKeyEvent: (node, event) {
                  if (!node.hasPrimaryFocus || event is KeyUpEvent) {
                    return KeyEventResult.ignored;
                  }
                  final key = event.logicalKey;
                  if (key == LogicalKeyboardKey.arrowLeft ||
                      key == LogicalKeyboardKey.arrowRight) {
                    turn(key == LogicalKeyboardKey.arrowRight);
                    return KeyEventResult.handled;
                  }
                  return KeyEventResult.ignored;
                },
                child: content,
              );
            },
          ),
        ),
      ),
    );
  }
}
