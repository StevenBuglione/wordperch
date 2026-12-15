import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'books.dart';
import 'kit.dart';
import 'presets.dart';

void history(BuildContext c, Session data, Open open) => sheet(
  c,
  'Recent chats',
  Column(
    children: [
      option(c, data.prompt, Icons.history, () => open(Scene.answer)),
      option(c, 'New chat', Icons.edit_outlined, () {
        data.contextBook = null;
        open(Scene.ask);
      }),
    ],
  ),
);

class Ask extends StatefulWidget {
  const Ask(
    this.d,
    this.data,
    this.open,
    this.back, {
    super.key,
    this.answered = false,
  });
  final Display d;
  final Session data;
  final Open open;
  final VoidCallback back;
  final bool answered;
  @override
  State<Ask> createState() => _AskState();
}

class _AskState extends State<Ask> {
  final draft = TextEditingController();
  Session get data => widget.data;
  bool voice = false;
  bool saved = false;
  @override
  void dispose() {
    draft.dispose();
    super.dispose();
  }

  void send(String prompt) {
    if (prompt.trim().isEmpty) return;
    data.prompt = prompt.trim();
    final id = data.contextBook;
    data.answer = id == null
        ? 'Choose a book or a passage to ground this question in your library.'
        : id < 0
        ? 'The tide controls both the ferry in The River Gate and the shoreline in A World of Tides. Both ask how much of our lives follows the rhythm of water.'
        : id != 0
        ? books[id].summary
        : prompt.contains('Catch')
        ? 'Mara has a map, a key and one last chance to cross the river. Jory is still waiting at the gate.'
        : reply;
    draft.clear();
    setState(() => voice = false);
    widget.open(Scene.answer);
  }

  void scope() => sheet(
    context,
    'Reading context',
    Column(
      children: [
        for (final (id, label) in <int?, String>{
          null: 'Empty chat',
          -1: 'My library',
          0: books.first.title,
          1: books[1].title,
          3: books[3].title,
          if ((data.contextBook ?? -1) > 3)
            data.contextBook: books[data.contextBook!].title,
        }.entries.map((e) => (e.key, e.value)))
          option(
            context,
            label,
            id == null
                ? Icons.chat_bubble_outline
                : id < 0
                ? Icons.library_books_outlined
                : Icons.menu_book,
            () => setState(() => data.contextBook = id),
            selected: id == data.contextBook,
          ),
      ],
    ),
  );
  void models() => sheet(
    context,
    'Sample model',
    Column(
      children: [
        for (final s in ['Sonnet 5.5', 'Opus 5.5', 'Haiku 5.5'])
          option(
            context,
            s,
            Icons.auto_awesome_outlined,
            () => setState(() => data.model = s),
            selected: data.model == s,
          ),
      ],
    ),
  );
  void source() {
    final id = data.contextBook ?? 0;
    sheet(
      context,
      id > 0 ? books[id].title : 'Chapter 6  ·  At the gate',
      Column(
        children: [
          text(id > 0 ? books[id].line : quote, 24, book: true, height: 1.45),
          gap(20),
          option(context, 'Read in Focus', Icons.menu_book, () {
            data.choose(id < 0 ? 0 : id, 2);
            widget.open(Scene.reader);
          }),
        ],
      ),
    );
  }

  void add() => sheet(
    context,
    'Add context',
    Column(
      children: [
        option(context, 'Choose books', Icons.menu_book, scope),
        option(context, 'Use current passage', Icons.format_quote, () {
          draft.text = data.text;
          setState(() {});
        }),
        option(context, 'Start an empty chat', Icons.edit_outlined, () {
          data.contextBook = null;
          widget.open(Scene.ask);
        }),
      ],
    ),
  );
  void save() {
    if (!saved) data.create(data.prompt, data.answer);
    setState(() => saved = true);
    if (widget.d.couch) {
      widget.open(Scene.blank);
    } else {
      widget.open(Scene.notes);
    }
  }

  void links() => sheet(
    context,
    'At the river gate',
    Column(
      children: [
        text(
          'Elin taught Mara to read the tides. Mara trusts Jory with the key because he stayed after his watch.',
          22,
          book: true,
        ),
        gap(20),
        option(context, 'Check the passage', Icons.menu_book, source),
      ],
    ),
  );
  Widget composer(Display d) {
    final typed = draft.text.trim().isNotEmpty;
    return Container(
      constraints: const BoxConstraints(maxWidth: 720),
      padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 3),
      decoration: pane(fill: const Color(0xee1c1c20), line: Colors.white24),
      child: Row(
        children: [
          circle('Add context', Icons.add, add, flat: true, size: 44),
          Expanded(
            child: TextField(
              controller: draft,
              onChanged: (_) => setState(() {}),
              onSubmitted: send,
              style: type(17),
              textInputAction: TextInputAction.send,
              decoration: InputDecoration(
                isDense: true,
                border: InputBorder.none,
                hintText: widget.answered
                    ? d.mobile
                          ? 'Reply'
                          : 'Ask a follow-up'
                    : 'Ask anything',
                hintStyle: type(17, color: muted),
              ),
            ),
          ),
          if (!d.mobile)
            action(data.model, null, models, flat: true, arrow: true),
          circle(
            'Voice sample',
            Icons.mic_none_rounded,
            () => setState(() => voice = true),
            flat: true,
          ),
          circle(
            typed ? 'Send' : 'Start voice',
            typed ? Icons.arrow_upward : Icons.graphic_eq,
            typed ? () => send(draft.text) : () => setState(() => voice = true),
            primary: true,
            size: 42,
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d, tv = d.couch, answered = widget.answered;
    final id = data.contextBook;
    final title = id == null
        ? 'What’s on your mind?'
        : id < 0
        ? 'My library'
        : books[id].title;
    final w = tv
        ? 195.0
        : d.h < 700
        ? 78.0
        : d.mobile
        ? 105.0
        : d.split && !d.wide
        ? 168.0
        : d.h >= 900
        ? 141.0
        : 110.0;
    final contextName = id == null
        ? 'Choose books'
        : id < 0
        ? 'Across all books'
        : answered
        ? title
        : 'Through Chapter 7';
    final gutter = d.short
        ? d.side + 16
        : tv
        ? 120.0
        : 18.0;
    final typed = MediaQuery.viewInsetsOf(context).bottom > 0;
    final dock = (typed
        ? 10.0
        : d.short
        ? d.bottom
        : d.footer + 8);
    final compact = d.mobile || answered;
    final pad = tv ? 72.0 : 18.0;
    void newChat() {
      data.contextBook = null;
      widget.open(Scene.ask);
    }

    void typeOnTv() => sheet(
      context,
      'Type a question',
      Column(
        children: [
          TextField(
            controller: draft,
            autofocus: true,
            onSubmitted: (s) {
              Navigator.pop(context);
              send(s);
            },
            decoration: const InputDecoration(hintText: 'Ask about this book'),
          ),
          gap(10),
          option(context, question, Icons.send_outlined, () => send(question)),
        ],
      ),
    );
    final welcome = Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!d.short && id != null) ...[
          Jacket(id < 0 ? 0 : id, w),
          gap(d.h < 700 ? 14 : 25),
        ],
        text(
          title,
          tv
              ? 72
              : d.mobile
              ? 33
              : d.h < 700
              ? 38
              : d.wide
              ? 55
              : 46,
          book: true,
          align: TextAlign.center,
        ),
        Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            action(
              contextName,
              Icons.menu_book_outlined,
              scope,
              arrow: true,
              flat: true,
              tv: tv,
            ),
            if (!tv && id != null)
              circle(
                'Clear context',
                Icons.close,
                () => setState(() => data.contextBook = null),
                flat: true,
              ),
          ],
        ),
        if (tv) ...[
          gap(20),
          Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              action(
                'Ask about this book',
                Icons.graphic_eq,
                () => setState(() => voice = true),
                primary: true,
                tv: true,
                first: true,
              ),
              gap(20),
              action('Type', Icons.keyboard_outlined, typeOnTv, tv: true),
              gap(20),
              action(
                'Use phone',
                Icons.phone_iphone,
                () => sheet(
                  context,
                  'Phone preview',
                  option(
                    context,
                    'Write a private note on phone',
                    Icons.edit_outlined,
                    () {
                      data.create();
                      widget.open(Scene.blank);
                    },
                  ),
                ),
                tv: true,
              ),
            ],
          ),
        ] else if (!d.mobile) ...[
          gap(d.h < 700 ? 12 : 27),
          composer(d),
        ],
        gap(
          tv
              ? 90
              : d.short
              ? 4
              : 16,
        ),
        Wrap(
          alignment: WrapAlignment.center,
          spacing: 10,
          children: [
            action(
              'Catch me up',
              Icons.history,
              () => send('Catch me up'),
              flat: true,
              tv: tv,
            ),
            action(
              tv ? question : 'Who’s who',
              Icons.people_outline,
              () => send(question),
              flat: true,
              tv: tv,
            ),
            if (tv)
              action(
                'My library',
                Icons.library_books_outlined,
                scope,
                tv: true,
              ),
          ],
        ),
      ],
    );
    final compactWeb = d == Display.compact;
    final answer = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (d.mobile)
          Center(
            child: action(
              contextName,
              Icons.menu_book_outlined,
              scope,
              flat: true,
              arrow: true,
            ),
          ),
        Align(
          alignment: tv ? Alignment.centerLeft : Alignment.centerRight,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
            decoration: tv ? null : pane(radius: 25),
            child: text(data.prompt, tv ? 35 : 17, color: tv ? muted : white),
          ),
        ),
        gap(14),
        text(
          data.answer,
          tv
              ? 46
              : d.mobile
              ? 18
              : 21,
          height: 1.38,
          book: tv,
        ),
        gap(8),
        if (!tv && id != null) ...[
          action(
            id == 0 ? 'Chapter 6  ·  The river gate' : 'Read passage',
            Icons.menu_book_outlined,
            source,
            flat: true,
            tint: gold,
          ),
          if (id == 0)
            Container(
              padding: const EdgeInsets.only(left: 14),
              decoration: const BoxDecoration(
                border: Border(left: BorderSide(color: gold, width: 2)),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text('Your note from Chapter 3', 14, color: muted),
                  gap(5),
                  text(insight, 21, book: true),
                ],
              ),
            ),
          gap(18),
          Wrap(
            spacing: 10,
            runSpacing: 8,
            children: [
              if (id == 0)
                action(
                  'Show connections',
                  Icons.hub_outlined,
                  links,
                  primary: true,
                ),
              action(
                'Save to Notebook',
                Icons.bookmark_border,
                save,
                flat: true,
              ),
            ],
          ),
          action(
            '${data.model}   ·   Sources & steps',
            Icons.expand_more,
            source,
            flat: true,
          ),
        ],
      ],
    );
    return Stack(
      children: [
        if (d.mobile || tv && answered)
          Positioned(
            left: gutter,
            right: gutter,
            top: d.top + 7,
            child: between([
              if (tv)
                Row(
                  children: [
                    action(title, Icons.menu_book_outlined, scope, tv: true),
                    gap(20),
                    action('New chat', Icons.edit_outlined, newChat, tv: true),
                  ],
                )
              else
                circle(
                  answered ? 'Back' : 'History',
                  answered ? Icons.chevron_left : Icons.short_text,
                  answered
                      ? widget.back
                      : () => history(context, data, widget.open),
                ),
              if (!tv)
                action(data.model, null, models, arrow: true, flat: true),
              if (tv)
                action('Back', Icons.arrow_back, widget.back, tv: true)
              else
                circle('New chat', Icons.edit_outlined, newChat, flat: true),
            ]),
          ),
        if (compactWeb)
          Positioned(
            left: gutter,
            top: d.header,
            child: Row(
              children: [
                if (answered)
                  circle('Back', Icons.chevron_left, widget.back, flat: true),
                circle(
                  'Recent chats',
                  Icons.short_text_rounded,
                  () => history(context, data, widget.open),
                  flat: true,
                ),
              ],
            ),
          ),
        if (answered && !d.mobile && !tv)
          Positioned(
            left: gutter,
            right: gutter,
            top: d.header + (compactWeb ? 48 : 0),
            child: Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 780),
                child: Row(
                  children: [
                    if (id != null)
                      Press(
                        'Reading context',
                        scope,
                        Row(
                          children: [
                            Jacket(id < 0 ? 0 : id, 28),
                            gap(10),
                            Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                text(title, 16, bold: true),
                                text(
                                  id < 0
                                      ? 'Across all books'
                                      : 'Through Chapter 7',
                                  14,
                                  color: muted,
                                ),
                              ],
                            ),
                            const Icon(Icons.expand_more, size: 18),
                          ],
                        ),
                      ),
                    if (id != null)
                      circle(
                        'Clear context',
                        Icons.close,
                        () => setState(() => data.contextBook = null),
                        flat: true,
                      ),
                    const Spacer(),
                    circle(
                      'Conversation options',
                      Icons.more_horiz,
                      add,
                      flat: true,
                    ),
                  ],
                ),
              ),
            ),
          ),
        Positioned.fill(
          top:
              d.header +
              (answered && !d.mobile && !tv
                  ? compactWeb
                        ? 122
                        : 65
                  : 2),
          bottom: compact ? dock + (tv ? 104 : 64) : d.bottom + 10,
          left: gutter,
          right: gutter,
          child: Align(
            alignment: answered && !tv && (d.wide || d.mobile)
                ? Alignment.topCenter
                : Alignment.center,
            child: SingleChildScrollView(
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  maxWidth: tv
                      ? 1260
                      : answered && d.split
                      ? 660
                      : 720,
                ),
                child: answered ? answer : welcome,
              ),
            ),
          ),
        ),
        if (compact && !tv)
          Positioned(
            bottom: dock,
            left: gutter,
            right: d.short && !typed ? d.side + 245 : gutter,
            child: Center(child: composer(d)),
          ),
        if (tv && answered)
          Positioned(
            bottom: pad,
            left: 0,
            right: 0,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                action(
                  'Read passage',
                  Icons.menu_book_outlined,
                  source,
                  primary: true,
                  tv: true,
                  first: true,
                ),
                gap(22),
                action('Show connections', Icons.hub_outlined, links, tv: true),
                gap(22),
                action(
                  'Follow up',
                  Icons.graphic_eq,
                  () => setState(() => voice = true),
                  tv: true,
                ),
                gap(22),
                action('Type', Icons.keyboard_outlined, typeOnTv, tv: true),
              ],
            ),
          ),
        if (voice)
          Positioned.fill(
            child: VoiceSample(
              d,
              () => setState(() => voice = false),
              () => send(question),
            ),
          ),
      ],
    );
  }
}

class VoiceSample extends StatefulWidget {
  const VoiceSample(this.d, this.close, this.hear, {super.key});
  final Display d;
  final VoidCallback close, hear;
  @override
  State<VoiceSample> createState() => _VoiceSampleState();
}

class _VoiceSampleState extends State<VoiceSample>
    with SingleTickerProviderStateMixin {
  late final AnimationController phase = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 3),
  );
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      phase.stop();
    } else {
      phase.repeat();
    }
  }

  @override
  void dispose() {
    phase.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tv = widget.d.couch;
    return ColoredBox(
      color: base,
      child: Center(
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              text('Voice sample  ·  Mic off', tv ? 25 : 16, color: gold),
              gap(20),
              text(question, tv ? 58 : 31, book: true, align: TextAlign.center),
              gap(36),
              AnimatedBuilder(
                animation: phase,
                builder: (c, _) => Row(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.center,
                  children: [
                    for (int i = 0; i < 37; i++)
                      Container(
                        width: tv ? 9 : 4,
                        margin: EdgeInsets.symmetric(horizontal: tv ? 5 : 2),
                        decoration: pane(
                          fill: Color.lerp(gold, white, i / 37)!,
                        ),
                        height:
                            (tv ? 180 : 96) *
                            (.04 +
                                math.sin(i / 36 * math.pi) *
                                    (.45 +
                                        .4 *
                                            math.sin(
                                              i * .45 +
                                                  phase.value * math.pi * 2,
                                            ))),
                      ),
                  ],
                ),
              ),
              gap(36),
              Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  circle(
                    'End voice',
                    Icons.close,
                    widget.close,
                    size: tv ? 70 : 46,
                  ),
                  gap(12),
                  action(
                    'Show answer',
                    Icons.graphic_eq,
                    widget.hear,
                    primary: true,
                    tv: tv,
                    first: true,
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
