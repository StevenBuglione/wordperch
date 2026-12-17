import 'features/notebook/voice_editor.dart';
import 'features/notebook/desk_panel.dart';
import 'features/notebook/pinned_passages.dart';
import 'features/notebook/connections.dart';
import 'features/notebook/study_review.dart';
import 'features/notebook/study_deck.dart';
import 'features/notebook/journal_index.dart';
import 'features/notebook/document_view.dart';
import 'features/notebook/editing.dart';
import 'features/ask/conversations.dart';
import 'package:provider/provider.dart';
import 'app/destination.dart';
import 'package:flutter/material.dart';
import 'books.dart';
import 'kit.dart';
import 'presets.dart';

class Notebook extends StatefulWidget {
  const Notebook(
    this.d,
    this.data,
    this.open,
    this.back, {
    super.key,
    this.blank = false,
    this.present = true,
    this.panel,
    this.sample,
    this.chrome,
  });
  final Widget Function(Widget)? chrome;
  final Display d;
  final Destination? panel;
  final String? sample;
  final Session data;
  final Open open;
  final VoidCallback back;
  final bool blank, present;
  @override
  State<Notebook> createState() => _NotebookState();
}

class _NotebookState extends State<Notebook> {
  Session get data => widget.data;
  Note get note => data.selected;
  late bool rail = !widget.blank;
  bool large = false;
  late DeskTool? tool = switch (widget.sample) {
    'sources' => DeskTool.links,
    'compare' => DeskTool.compare,
    'voice' => DeskTool.editor,
    'card' => DeskTool.card,
    _ => null,
  };
  late bool review = widget.sample == 'review';
  StudyDeck get deck => widget.d.couch ? data.tvDeck : data.deck;
  void study() {
    deck.begin();
    setState(() => review = true);
  }

  void show(DeskTool? next) => setState(() {
    tool = next;
    if (next != null) rail = false;
  });
  void follow(Note target) {
    if (target == note) return;
    final journal = data.journal;
    journal.follow(note, target);
    note.checkpoint();
    setState(() {
      data.selected = target;
      tool = null;
    });
  }

  Widget panel(DeskTool which) {
    void close() => show(null);
    return DeskPanel(which, close, switch (which) {
      DeskTool.editor => VoiceEditor(
        data,
        ask,
        editing.link,
        key: ObjectKey(note),
      ),
      DeskTool.links || DeskTool.compare => Connections(
        data,
        follow,
        close,
        () {
          if (widget.d.split) {
            setState(() {
              tool = null;
              rail = true;
            });
          } else {
            widget.back();
          }
        },
        link: editing.link,
        other: which == DeskTool.compare
            ? data.notes.firstWhere((n) => n.book == 3)
            : null,
        key: ObjectKey(note),
      ),
      DeskTool.card => ComposeCard(
        data,
        () => setState(() {
          tool = null;
          review = true;
        }),
        close,
        key: ObjectKey(note),
      ),
    });
  }

  final bodyFocus = FocusNode();
  @override
  void initState() {
    super.initState();
    if (widget.sample == 'table') {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && widget.present) {
          jump.value = note.manuscript.nodes.length - 1;
        }
      });
    }
    final panel = widget.panel;
    if (panel != Destination.outline && panel != Destination.block) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !widget.present || widget.d.couch) return;
      if (panel == Destination.block) {
        editing.blocks();
      } else {
        editing.outline();
      }
    });
  }

  @override
  void dispose() {
    jump.dispose();
    bodyFocus.dispose();
    super.dispose();
  }

  void create() {
    data.journal.trail.clear();
    data.create();
    widget.open(Scene.blank);
  }

  void select(Note n) {
    tool = null;
    data.journal.trail.clear();
    data.journal.opened(n);
    note.checkpoint();
    setState(() => data.selected = n);
    if (!widget.d.split) widget.open(Scene.blank);
  }

  final jump = ValueNotifier(-1);
  Editing get editing => Editing(
    context,
    note,
    jump,
    () => setState(() => large = !large),
    show,
    ask,
  );
  void ask() {
    final chats = context.read<Conversations>();
    final thread = chats.threadFor(note);
    if (thread != null && thread.turns.isNotEmpty) {
      chats.open(thread);
      data.scope = thread.turns.last.scope;
      data.prompt = thread.turns.last.prompt;
      data.answer = thread.turns.last.answer;
      widget.open(Scene.answer);
      return;
    }
    data.contextBook = note.book;
    widget.open(Scene.ask);
  }

  Widget index(Display d) => JournalIndex(d, data, select, create, study);

  Widget editor(Display d) {
    // The active visit owns the buffer's selection, scroll and keyboard
    // services. Retained history pages must not mount a second editor.
    if (!widget.present) return const SizedBox.shrink();
    final compact = !d.split;
    final blocks = editing.blocks, style = editing.format;
    void toggleRail() {
      if (compact) {
        widget.back();
      } else {
        setState(() {
          tool = null;
          rail = !rail;
        });
      }
    }

    final bar = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (compact)
          circle('Insert', Icons.add, blocks, flat: true)
        else
          action('Insert', Icons.add, blocks, flat: true),
        if (compact)
          circle('Format', Icons.text_fields, style, flat: true)
        else
          action('Format', Icons.text_fields, style, flat: true),
        circle('Link note', Icons.link, editing.link, flat: true),
        circle(
          'Research view',
          Icons.lightbulb_outline,
          editing.addResearch,
          flat: true,
        ),
        if (!compact)
          circle(
            'Outline',
            Icons.format_list_bulleted,
            editing.outline,
            flat: true,
          ),
        action(
          'Ask',
          Icons.graphic_eq,
          () => show(DeskTool.editor),
          tint: gold,
          flat: true,
        ),
      ],
    );
    return Column(
      children: [
        Row(
          children: [
            if (data.journal.trail.isNotEmpty)
              circle(
                'Previous note',
                Icons.chevron_left,
                () => follow(data.journal.trail.last),
                flat: true,
              ),
            if (!compact || data.journal.trail.isEmpty)
              circle(
                compact ? 'Back to notes' : 'Toggle sidebar',
                compact ? Icons.chevron_left : Icons.view_sidebar_outlined,
                toggleRail,
                flat: true,
              ),
            Expanded(
              child: text(
                widget.sample == 'offline'
                    ? 'Offline preview'
                    : 'Reading journal',
                15,
                lines: 1,
              ),
            ),
            if (!compact)
              circle(
                'Sources and links',
                Icons.account_tree_outlined,
                () => show(DeskTool.links),
                flat: true,
              ),
            circle('Source book', Icons.menu_book_outlined, () {
              data.choose(note.book);
              widget.open(Scene.details);
            }, flat: true),
            circle('More options', Icons.more_horiz, editing.more, flat: true),
            if (compact)
              circle('Done', Icons.check, widget.back, primary: true, size: 38)
            else
              circle(
                'Focus document',
                Icons.open_in_full,
                toggleRail,
                flat: true,
              ),
          ],
        ),
        if (!compact) ...[
          Align(
            alignment: Alignment.centerLeft,
            child: FittedBox(fit: BoxFit.scaleDown, child: bar),
          ),
          const Divider(color: glass),
        ],
        PinnedPassages(note, short: d.short),
        Expanded(
          child: DocumentView(
            note,
            d,
            follow,
            blocks,
            large: large,
            showRelated: tool != DeskTool.links,
            focus: bodyFocus,
            jump: jump,
            key: ObjectKey(note),
          ),
        ),
        if (compact)
          FittedBox(
            fit: BoxFit.scaleDown,
            child: Container(decoration: pane(), child: bar),
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    if (review) {
      final gutter =
          d.side +
          (d.couch
              ? 20.0
              : d.short
              ? 8.0
              : d.wide
              ? (d.w < 1200 ? 38.0 : 64.0)
              : d.split
              ? 44.0
              : 20.0);
      return Scaffold(
        backgroundColor: base,
        body: Stack(
          fit: StackFit.expand,
          children: [
            Light(d.couch ? 0 : deck.current?.page.book ?? note.book, dim: .48),
            Padding(
              padding: EdgeInsets.fromLTRB(gutter, d.top, gutter, d.bottom),
              child: _content(d),
            ),
          ],
        ),
      );
    }
    final content = _desk(d);
    return widget.chrome?.call(content) ?? content;
  }

  Widget _desk(Display d) {
    final book = d.couch ? 0 : note.book;
    return Stack(
      fit: StackFit.expand,
      children: [
        AnimatedSwitcher(
          duration: motion(context, 500),
          child: SizedBox.expand(
            key: ValueKey(book),
            child: Light(
              book,
              dim: d.couch
                  ? .13
                  : d.split || widget.blank
                  ? .64
                  : .54,
            ),
          ),
        ),
        _content(d),
      ],
    );
  }

  Widget _content(Display d) {
    if (review) {
      return StudyReview(d, deck, () => setState(() => review = false), (n) {
        setState(() {
          review = false;
          data.selected = n;
        });
        if (!d.split && !widget.blank) widget.open(Scene.blank);
      }, ask);
    }
    if (d.couch) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Jacket(0, 192),
            gap(28),
            text('Notebook', 66, book: true),
            gap(15),
            text('Two cards to review   ·   The River Gate', 27, color: muted),
            gap(28),
            Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                action(
                  'Review cards',
                  Icons.history,
                  study,
                  tv: true,
                  primary: true,
                  first: true,
                ),
                gap(22),
                action(
                  'Study a passage',
                  Icons.menu_book,
                  () => widget.open(Scene.reader),
                  tv: true,
                ),
                gap(22),
                action('Talk it through', Icons.graphic_eq, ask, tv: true),
                gap(22),
                action('Open privately', Icons.phone_iphone, create, tv: true),
              ],
            ),
          ],
        ),
      );
    }
    final side = d.short
        ? 64.0
        : d.narrow
        ? 35.0
        : 18.0;
    final current = tool;
    final narrow = !d.split && !d.short;
    final showSide =
        current != null && widget.present && (widget.blank || d.split);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        side,
        d.mobile ? d.top + 9 : d.header,
        side,
        widget.blank ? d.bottom + 10 : d.footer + 8,
      ),
      child: LayoutBuilder(
        builder: (ctx, b) {
          if (!d.split && !widget.blank) return index(d);
          final doc = ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 755),
            child: editor(d),
          );
          if (narrow) {
            if (!showSide) return doc;
            return Column(
              children: [
                if (b.maxHeight > 535) Expanded(child: doc),
                SizedBox(
                  height: b.maxHeight > 535 ? b.maxHeight * .68 : b.maxHeight,
                  child: panel(current),
                ),
              ],
            );
          }
          return Row(
            children: [
              if (d.split && rail && !showSide)
                Container(
                  width: d.w >= 1000 ? 294 : 247,
                  margin: const EdgeInsets.only(right: 22),
                  padding: const EdgeInsets.all(12),
                  decoration: pane(
                    radius: 22,
                    fill: const Color(0x14ffffff),
                    line: glass,
                  ),
                  child: index(d),
                ),
              Expanded(
                child: Align(alignment: Alignment.topCenter, child: doc),
              ),
              if (showSide) ...[
                gap(18),
                SizedBox(width: d.w >= 1080 ? 340 : 287, child: panel(current)),
              ],
            ],
          );
        },
      ),
    );
  }
}
