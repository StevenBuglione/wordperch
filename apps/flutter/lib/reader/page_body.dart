import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/word_lookup.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import '../ui/clear_top.dart';
import 'book_turner.dart';
import 'chapter_scroll.dart';
import 'chat/phone_passage.dart';
import 'components.dart';
import 'display_options.dart';
import 'hyphenation.dart';
import 'i18n/language.dart';
import 'page_format.dart';
import 'page_layout.dart';
import 'page_room.dart';
import 'page_text.dart';
import 'page_turn.dart';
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
    this.turned,
    this.barsShown = false,
    this.ask,
    this.highlight,
    required this.end,
    this.endOf,
    super.key,
  });
  final Widget Function(int section)? endOf;
  final bool still, barsShown;
  final VoidCallback? reveal, turned;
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
  TextSelection? _selection;
  TextSelection? get selection => _selection;
  set selection(TextSelection? value) {
    _selection = value;
    widget.reader.openOver.show(
      this,
      open: value != null && !value.isCollapsed,
      close: letGo,
    );
  }

  void letGo() {
    FocusManager.instance.primaryFocus?.unfocus(
      disposition: UnfocusDisposition.previouslyFocusedChild,
    );
    setState(() => selection = null);
  }

  (String, int, int)? selectedPage;
  Timer? _visible, _pendingTap;
  double? tapX;
  double touchStart = 0, touchEnd = 0;
  final _turner = GlobalKey<BookTurnerState>();
  bool get _turns => _turner.currentState != null;

  void tap(bool continuous, void Function(bool) turn) {
    _pendingTap?.cancel();
    final x = tapX, edge = x != null && (x < .22 || x > .78);
    if (_turns &&
        edge &&
        !widget.barsShown &&
        selection?.isCollapsed != false) {
      return turn((x > .78) != (layout?.direction == TextDirection.rtl));
    }
    _pendingTap = Timer(const Duration(milliseconds: 300), () {
      if (!mounted ||
          widget.reader.focus ||
          selection?.isCollapsed == false ||
          ModalRoute.of(context)?.isCurrent != true) {
        return;
      }
      if (!continuous && !widget.barsShown && edge) {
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
    widget.reader.openOver.forget(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.reader, d = displayOf(context);
    final ink = PageTone.of(r).palette(context).ink;
    final question = PhoneQuestionSlot.passageOf(context, r.href, r.text);
    final format = PageFormat(context, r);
    final continuous = format.continuous, columns = format.columns;
    final gutter = format.gutter;
    final room = PageRoom.of(context);
    final above = room?.top ?? 0, below = room?.foot ?? 0;
    final turns =
        room != null &&
        !continuous &&
        columns == 1 &&
        !widget.still &&
        widget.endOf != null;
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: turns ? double.infinity : format.maxWidth,
        ),
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: turns ? 0 : format.inset),
          child: LayoutBuilder(
            builder: (c, b) {
              final height = b.maxHeight - above - below;
              final wide = turns
                  ? math.min(b.maxWidth, format.maxWidth) - 2 * format.inset
                  : b.maxWidth;
              final side = (b.maxWidth - wide) / 2;
              if (height < 50 || wide < 30) {
                return const SizedBox.shrink();
              }
              final size = Size(
                (wide - (columns - 1) * gutter) / columns,
                height,
              );
              final current = format.resolve(
                size,
                breaks: selection?.isCollapsed == false ? null : _pendingBreaks,
              );
              if (layout != current) {
                layout = current;
                _pendingBreaks = null;
                if (current.autoHyphens && current.hyphens.isEmpty) {
                  unawaited(_hyphenate(current));
                }
              }
              if (current.shape != null && !widget.still) {
                WidgetsBinding.instance.addPostFrameCallback((_) {
                  if (!mounted || layout != current) return;
                  r.numbered.follow(current);
                  if (turns) unawaited(r.beside.follow(current));
                });
              }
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
                if (_turner.currentState case final turner? when turns) {
                  return turner.turn(next: next);
                }
                widget.turned?.call();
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
                          ? context.words.readerOriginalHighlight
                          : existing.body.trim().isEmpty
                          ? context.words.readerHighlightedHere
                          : context.words.readerYourNote,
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
                      kIsWeb
                          ? context.words.readerAskSelection
                          : context.words.aiFeatureAsk,
                      Icons.chat_bubble_outline,
                      () => ask(false),
                    ),
                    (
                      context.words.aiFeatureExplain,
                      Icons.lightbulb_outline,
                      () => ask(true),
                    ),
                  ],
                  if (picked(value) case final PickedWord word)
                    (
                      context.words.clientLookUp,
                      Icons.menu_book_outlined,
                      () => widget.lookup!(word),
                    ),
                ];
              }

              final tools = kIsWeb && !d.couch
                  ? actions(selected)
                  : const <PassageAction>[];
              final writing = PageWriting(
                question: question,
                ink: ink,
                selecting: selection?.isCollapsed == false,
                tapped: d.couch ? null : () => tap(continuous, turn),
                selected: (s) {
                  if (!s.isCollapsed) _pendingTap?.cancel();
                  if (mounted) setState(() => selection = s);
                },
                actions: actions,
                copy: (from, to) => copy(from, to, selectionBase),
              );
              Widget textSurface(int start, int end) => PageText(
                r,
                current,
                start: start,
                end: end,
                base: selectionBase,
                writing: writing,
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
                      room: room,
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
              Widget pageSurface = continuous
                  ? ClearTop(
                      enabled: room != null,
                      clock: MediaQuery.paddingOf(context).top,
                      child: surface,
                    )
                  : surface;
              if (!continuous && !turns && page.end == r.text.length) {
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
                if (turns) {
                  pageSurface = BookTurner(
                    r,
                    current,
                    key: _turner,
                    writing: writing,
                    endOf: widget.endOf!,
                    margins: EdgeInsets.fromLTRB(side, above, side, below),
                    enabled: selection?.isCollapsed != false,
                    started: () {
                      widget.turned?.call();
                      if (selection != null) letGo();
                    },
                  );
                } else if (!continuous) {
                  pageSurface = Padding(
                    padding: EdgeInsets.fromLTRB(side, above, side, below),
                    child: PageFade(
                      key: ValueKey((r.href, current)),
                      start: page.start,
                      child: pageSurface,
                    ),
                  );
                }
                final canSwipe =
                    !continuous && !turns && selection?.isCollapsed != false;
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
                    if (tools.isNotEmpty)
                      Padding(
                        padding: EdgeInsets.fromLTRB(side, above, side, below),
                        child: Align(
                          alignment: d.mobile && !d.short
                              ? passageAlignment(
                                  touchStart - above,
                                  touchEnd - above,
                                  height,
                                )
                              : Alignment.bottomCenter,
                          child: PassageTools(tools, ink, letGo),
                        ),
                      )
                    else if (selected != null && !selected.isCollapsed)
                      Padding(
                        padding: EdgeInsets.fromLTRB(side, above, side, below),
                        child: Align(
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
