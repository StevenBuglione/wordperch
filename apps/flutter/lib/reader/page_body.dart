import 'dart:async';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/word_lookup.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import 'chapter_scroll.dart';
import 'chapter_surface.dart';
import 'chat/phone_passage.dart';
import 'components.dart';
import 'display_options.dart';
import 'hyphenation.dart';
import 'i18n/language.dart';
import 'page_heading.dart';
import 'page_layout.dart';
import 'page_turn.dart';
import 'page_type.dart';
import 'passage_lift.dart';
import 'passage_tools.dart';
import 'player_pull.dart';
import 'reading_session.dart';

class PageBody extends StatefulWidget {
  const PageBody(
    this.reader,
    this.note, {
    this.lookup,
    this.still = false,
    this.linkedPassage,
    this.reveal,
    this.ask,
    this.highlight,
    required this.end,
    super.key,
  });
  final bool still;
  final VoidCallback? reveal;
  final String? linkedPassage;
  final ReadingSession reader;
  final Widget end;
  final ValueChanged<PickedWord>? lookup;
  final void Function(String quote, bool explain, ReadRange range)? ask;
  final ValueChanged<ReadRange> note;
  final ValueChanged<ReadRange>? highlight;
  @override
  State<PageBody> createState() => _PageBody();
}

class _PageBody extends State<PageBody> {
  PageLayout? layout;
  List<int>? _pendingBreaks;
  Future<void> _hyphenate(PageLayout page) async {
    bool current() => mounted && identical(layout, page);
    final points = await paragraphBreaks(
      page.source,
      page.style,
      page.scaler,
      page.size.width - 1,
      page.markup,
      current: current,
    );
    if (current() && points.isNotEmpty) setState(() => _pendingBreaks = points);
  }

  GlobalKey _tail = GlobalKey();
  TextSelection? selection;
  (String, int, int)? selectedPage;
  Timer? _visible, _pendingTap;
  double? tapX;
  double touchStart = 0, touchEnd = 0;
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
    if (widget.still) return;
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
    final look = r.look, ink = PageTone.of(r).palette(context).ink;
    final question = PhoneQuestionSlot.passageOf(context, r.href, r.text);
    final window = PhoneQuestionSlot.windowOf(context);
    final passage = window == null || question == null
        ? null
        : PassageWindow(
            window.level,
            window.height - pageHeadingHeight(context),
          );
    final paragraphGap =
        look.paragraphGap ??
        (d.couch
            ? .8
            : d.mobile
            ? .9
            : .82);
    final continuous = d.couch || !look.paged;
    final columns = !d.couch && look.paged && d.w >= 980 && look.columns == 2
        ? 2
        : 1;
    final tabletSpread =
        columns == 2 && d.sidePanels && look.get('margins') == null;
    const columnWidth = 525.0, outerMargin = 98.0;
    final measure = tabletSpread ? columnWidth : look.measure(d.mobile);
    final gutter = tabletSpread
        ? (d.w - 2 * (measure + outerMargin)).clamp(64.0, 120.0)
        : 64.0;
    final inset = d.couch
        ? 0.0
        : d.narrow && look.get('margins') == null
        ? d.inset
        : look.pageMargin(d.mobile).clamp(8.0, d.w * .22);
    final style = pageTextStyle(context, r);
    final title = d.readerChrome
        ? chapterTitleStyle(style, tablet: d.panelLayout)
        : null;
    final scaler = MediaQuery.textScalerOf(context);
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: d.couch
              ? look.tvMeasure
              : measure * columns + (columns - 1) * gutter + 2 * inset,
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
                b.maxHeight,
              );
              final old = layout;
              old?.refreshHighlights(r.markup);
              final auto = androidHyphenation && look.hyphens;
              if (old == null ||
                  old.autoHyphens != auto ||
                  old.style != style ||
                  old.titleStyle != title ||
                  old.scaler != scaler ||
                  old.size != size ||
                  old.markup != r.markup ||
                  old.dropCaps != look.dropCaps ||
                  old.justify != look.justify ||
                  old.gap != paragraphGap ||
                  old.indent != look.indent ||
                  old.source != r.text) {
                _pendingBreaks = null;
                layout = null;
              }
              if (layout == null ||
                  _pendingBreaks != null && selection?.isCollapsed != false) {
                final initial = layout == null;
                layout = PageLayout(
                  r.text,
                  style,
                  scaler,
                  size,
                  markup: r.markup,
                  titleStyle: title,
                  dropCaps: look.dropCaps,
                  justify: look.justify,
                  gap: paragraphGap,
                  indent: look.indent,
                  autoHyphens: auto,
                  hyphens: _pendingBreaks ?? const [],
                );
                _pendingBreaks = null;
                if (initial && auto) unawaited(_hyphenate(layout!));
              }
              final current = layout!;
              final page = current.page(r.offset, columns: columns);
              final selectionBase = continuous ? 0 : page.start;
              final selectionEnd = continuous ? r.text.length : page.end;
              final visible = (r.href, selectionBase, selectionEnd);
              if (selectedPage != visible) {
                if (!continuous && page.end == r.text.length) {
                  _tail = GlobalKey();
                }
                selection = null;
                selectedPage = visible;
              }
              if (!continuous) expose(r, (start: page.start, end: page.end));
              void turn(bool next) {
                if (selection != null) setState(() => selection = null);
                if (next) {
                  if (page.end < r.text.length) {
                    r.seek(page.end);
                  } else {
                    final footer = _tail.currentContext;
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
                }
              }

              if (!d.couch) {
                r.turnPage = (next) {
                  if (mounted) turn(next);
                };
              }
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
                final source = r.text;
                final chapter = r.href;
                final words = selectedWords(source, range);
                void ask(bool explain) {
                  if (!mounted ||
                      words == null ||
                      r.text != source ||
                      r.href != chapter) {
                    return;
                  }
                  widget.ask?.call(
                    source.substring(words.start, words.end),
                    explain,
                    words,
                  );
                }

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
                  if (words != null)
                    (
                      context.words.clientAddNote,
                      Icons.edit_note,
                      () => widget.note(words),
                    ),
                  if (widget.ask != null && words != null) ...[
                    (
                      'Ask about selection',
                      Icons.chat_bubble_outline,
                      () => ask(false),
                    ),
                    ('Explain', Icons.lightbulb_outline, () => ask(true)),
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
              Widget textSurface(int start, int end) => SizedBox(
                width: double.infinity,
                child: ClipRect(
                  child: ChapterSurface(
                    reader: r,
                    layout: current,
                    start: start,
                    end: end,
                    buildText: (from, to) {
                      final visual = current.run(from, to);
                      TextSelection relative(TextSelection s) => !s.isValid
                          ? s
                          : s.copyWith(
                              baseOffset:
                                  visual.sourceIndex(s.baseOffset) +
                                  from -
                                  selectionBase,
                              extentOffset:
                                  visual.sourceIndex(s.extentOffset) +
                                  from -
                                  selectionBase,
                            );
                      final hint = r.markup?.highlighted(
                        from,
                        to,
                        full: r.look.enabled('detail'),
                      );
                      final passage = SelectableText.rich(
                        question == null ||
                                question.start >= to ||
                                question.end <= from
                            ? visual.span
                            : visual.emphasize(
                                (question.start - from).clamp(0, to - from),
                                (question.end - from).clamp(0, to - from),
                                ink.computeLuminance() > .5
                                    ? const Color(0xff64b5ff)
                                    : const Color(0xff0055b6),
                              ),
                        key: ValueKey((r.href, from, to)),
                        scrollPhysics:
                            d.mobile && selection?.isCollapsed != false
                            ? const NeverScrollableScrollPhysics()
                            : null,
                        semanticsLabel: kIsWeb || visual.remapped
                            ? r.text.substring(from, to)
                            : null,
                        style: style,
                        textAlign: look.justify
                            ? TextAlign.justify
                            : TextAlign.start,
                        onTap: d.couch ? null : () => tap(continuous, turn),
                        onSelectionChanged: (s, _) {
                          if (!s.isCollapsed) {
                            _pendingTap?.cancel();
                          }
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
                                for (final item in state.contextMenuButtonItems)
                                  if (visual.remapped &&
                                      item.type == ContextMenuButtonType.copy)
                                    ContextMenuButtonItem(
                                      type: ContextMenuButtonType.copy,
                                      onPressed: () {
                                        state.hideToolbar();
                                        unawaited(
                                          copy(from, to, selectionBase),
                                        );
                                      },
                                    )
                                  else
                                    item,
                              ],
                            ),
                      );
                      final readable = Semantics(
                        container: true,
                        hint: hint,
                        child: passage,
                      );
                      if (!kIsWeb && !visual.remapped) return readable;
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
              Widget render(int start, int end) {
                final surface = textSurface(start, end);
                if (!d.mobile) return surface;
                return ReaderPullRegion(
                  enabled: selection?.isCollapsed != false,
                  child: surface,
                );
              }

              Widget spread() {
                if (columns == 1) return render(page.start, page.end);
                final cut = current.page(page.start).end;
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: render(page.start, cut)),
                    SizedBox(width: gutter),
                    Expanded(
                      child: cut < page.end
                          ? render(cut, page.end)
                          : const SizedBox.shrink(),
                    ),
                  ],
                );
              }

              final tailContent = d.couch
                  ? const SizedBox(height: 200)
                  : KeyedSubtree(key: _tail, child: widget.end);
              final surface = continuous
                  ? ChapterScroll(
                      current,
                      r.offset,
                      render,
                      tailContent,
                      (range, moved) {
                        final highlighted = selection;
                        if (highlighted != null &&
                            (highlighted.end <= range.start ||
                                highlighted.start >= range.end)) {
                          setState(() => selection = null);
                        }
                        if (moved && r.offset != range.start) {
                          r.seek(range.start);
                        }
                        expose(r, range);
                      },
                      key: ValueKey((r.href, current)),
                      passage: passage,
                      selection: question,
                      showContext:
                          d.mobile &&
                          (r.returningToWord ||
                              widget.linkedPassage == '${r.href}#${r.offset}'),
                      remote: d.couch ? (fn) => r.turnPage = fn : null,
                      endReached: d.couch
                          ? () {
                              if (ModalRoute.of(context)?.isCurrent != true) {
                                return;
                              }
                              unawaited(
                                showDialog<void>(
                                  context: context,
                                  builder: (c) => Dialog(
                                    child: ConstrainedBox(
                                      constraints: const BoxConstraints(
                                        maxWidth: 940,
                                      ),
                                      child: widget.end,
                                    ),
                                  ),
                                ),
                              );
                            }
                          : null,
                    )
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
                if (!continuous) {
                  pageSurface = PageFade(
                    key: ValueKey((r.href, current)),
                    start: page.start,
                    child: PassageLift(
                      passage,
                      passage == null || question == null
                          ? 0
                          : passage.pageLift(
                              current,
                              page.start,
                              page.end,
                              question,
                            ),
                      pageSurface,
                    ),
                  );
                }
                final canSwipe = !continuous && selection?.isCollapsed != false;
                return Stack(
                  fit: StackFit.expand,
                  children: [
                    Listener(
                      onPointerDown: (e) {
                        tapX = e.position.dx / d.w;
                        touchStart = touchEnd = e.localPosition.dy;
                        _pendingTap?.cancel();
                      },
                      onPointerMove: (e) => touchEnd = e.localPosition.dy,
                      child: GestureDetector(
                        excludeFromSemantics: true,
                        behavior: HitTestBehavior.opaque,
                        onTap: () => tap(continuous, turn),
                        child: pageSurface,
                      ),
                    ),
                    if (canSwipe)
                      PageSwipe(
                        key: ValueKey(visible),
                        width: b.maxWidth,
                        turn: turn,
                      ),
                    if (passage != null)
                      PassageEdge(
                        passage,
                        PageTone.of(r).palette(context).background,
                      ),
                    if (tools.isNotEmpty)
                      Align(
                        alignment: d.mobile && !d.short
                            ? passageAlignment(
                                touchStart,
                                touchEnd,
                                b.maxHeight,
                              )
                            : Alignment.bottomCenter,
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
              return pageSurface;
            },
          ),
        ),
      ),
    );
  }
}
