import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../app/destination.dart';
import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../accounts/profile.dart';
import 'conversations.dart';
import 'answer.dart';
import 'voice.dart';
import 'history.dart';
import 'welcome.dart';
import 'composer.dart';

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
    saved = false;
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
    context.read<Conversations>().record(
      id,
      data.prompt,
      data.answer,
      follow: widget.answered,
    );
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
        for (final (s, _) in assistantModels)
          option(context, s, Icons.auto_awesome_outlined, () {
            context.read<Profile>().choose(
              'manual',
              assistantModels.indexWhere((m) => m.$1 == s) + 1,
            );
            setState(() => data.model = s);
          }, selected: data.model == s),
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
            data.choose(id < 0 ? 0 : id, id > 0 ? 0 : 5);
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
        option(
          context,
          'Choose sources',
          Icons.attach_file,
          () => context.read<AppNavigation>().go(Destination.compose),
        ),
        option(
          context,
          'Brainstorm',
          Icons.hub_outlined,
          () => context.read<AppNavigation>().go(Destination.ideas),
        ),
        option(
          context,
          'Saved discoveries',
          Icons.bookmark_outline,
          () => context.read<AppNavigation>().go(Destination.discoveries),
        ),
        option(context, 'Choose books', Icons.menu_book, scope),
        option(context, 'Use current passage', Icons.format_quote, () {
          draft.text = data.text;
          setState(() {});
        }),
        option(context, 'Start an empty chat', Icons.edit_outlined, () {
          context.read<Conversations>().start();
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
        option(
          context,
          'Explore the relationship',
          Icons.hub_outlined,
          () => context.read<AppNavigation>().go(Destination.sceneBond),
        ),
        option(context, 'Check the passage', Icons.menu_book, source),
      ],
    ),
  );
  @override
  Widget build(BuildContext context) {
    final d = widget.d, tv = d.couch, answered = widget.answered;
    final id = data.contextBook;
    final title = id == null
        ? 'What’s on your mind?'
        : id < 0
        ? 'My library'
        : books[id].title;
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
      context.read<Conversations>().start();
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
    final compactWeb = d.narrow;
    final composer = Composer(
      d,
      draft,
      add,
      models,
      () => setState(() => voice = true),
      send,
      answered,
    );
    final answer = AskAnswer(d, contextName, scope, source, links, save);
    final welcome = AskWelcome(
      d,
      title,
      contextName,
      composer,
      scope,
      () => setState(() => data.contextBook = null),
      () => setState(() => voice = true),
      typeOnTv,
      send,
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
                      () => context.read<AppNavigation>().go(
                        Destination.manageChat,
                      ),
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
            child: Center(child: composer),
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
