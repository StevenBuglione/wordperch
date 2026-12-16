import 'panels.dart';
import 'conversation_header.dart';
import 'source_picker.dart';
import 'workspace.dart';
import 'keep_answer.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../app/destination.dart';
import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';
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
    this.panel,
    this.sample,
  });
  final Display d;
  final Session data;
  final Open open;
  final VoidCallback back;
  final bool answered;
  final Destination? panel;
  final String? sample;
  @override
  State<Ask> createState() => _AskState();
}

class _AskState extends State<Ask> {
  final draft = TextEditingController();
  Session get data => widget.data;
  bool voice = false;
  bool saved = false;
  @override
  void initState() {
    super.initState();
    if (widget.sample == 'free') draft.text = Example.free.prompt;
    if (widget.sample == 'retry') draft.text = Example.wait.prompt;
    if (widget.panel == Destination.sceneDraft) {
      draft.text = 'How does my note change this reading?';
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || ModalRoute.of(context)?.isCurrent != true) return;
      final menus = panels;
      switch (widget.panel) {
        case Destination.sceneModels:
          menus.models();
        case Destination.sceneCatalog:
          menus.models(true);
        case Destination.sceneSource:
          menus.source();
        case Destination.sceneAdd:
          menus.add();
        case Destination.sceneNote:
          sheet(
            context,
            'Notebook',
            KeepAnswer(
              store.latest ??
                  Turn.sample(
                    Example.why,
                    ReadingScope.from(0),
                    data.model,
                    [],
                  ),
              () => widget.open(Scene.notes),
            ),
          );
        default:
          break;
      }
      switch (widget.sample) {
        case 'scope':
          menus.scope();
        case 'passages':
          menus.scope(PickKind.passages);
        case 'save':
          save();
        case 'history':
          history(context, data, widget.open);
        default:
          break;
      }
    });
  }

  @override
  void dispose() {
    draft.dispose();
    super.dispose();
  }

  late final store = context.read<Conversations>();
  void startVoice() {
    if (widget.d.couch) {
      context.read<AppNavigation>().go(Destination.sceneVoice);
      return;
    }
    setState(() => voice = true);
  }

  void send(String prompt) {
    if (prompt.trim().isEmpty) return;
    final type = store.retrySample
        ? Example.wait
        : data.scope.classify(
            prompt,
            hasClips: store.attachments.isNotEmpty,
            last: widget.answered ? store.latest?.example : null,
          );
    advance(type, prompt: prompt.trim());
  }

  void advance(Example type, {ReadingScope? scope, String? prompt}) {
    store.advance(
      type,
      scope ?? data.scope,
      data.model,
      prompt: prompt,
      follow: widget.answered,
    );
    final t = store.latest!;
    data.scope = t.scope;
    data.prompt = t.prompt;
    data.answer = t.answer;
    draft.clear();
    setState(() {
      voice = false;
      saved = false;
    });
    if (!widget.answered) widget.open(Scene.answer);
  }

  AskPanels get panels => AskPanels(context, widget.d, draft, () {
    if (mounted) setState(() {});
  });
  void save() {
    if (store.latest case final Turn t when t.example?.interactive == true) {
      if (widget.d.couch) {
        context.read<AppNavigation>().go(Destination.sceneNote);
        return;
      }
      sheet(
        context,
        'Save to Notebook',
        KeepAnswer(t, () {
          setState(() => saved = true);
          widget.open(Scene.notes);
        }),
      );
      return;
    }
    if (!saved) {
      data.create(data.prompt, data.answer);
      store.link(data.selected);
    }
    setState(() => saved = true);
    if (widget.d.couch) {
      widget.open(Scene.blank);
    } else {
      widget.open(Scene.notes);
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d, tv = d.couch, answered = widget.answered;
    final t = context.watch<Conversations>().latest;
    final complex =
        answered && t != null && t.example != null && t.example != Example.why;
    final split = complex && d.wide && t.example!.interactive;
    final id = data.contextBook;
    final title = id == null
        ? 'What’s on your mind?'
        : id < 0
        ? data.scope.label
        : books[id].title;
    final contextName = id == null
        ? 'Choose books'
        : id < 0
        ? 'Up to your place in each book'
        : answered
        ? title
        : limitOf(data, id);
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
    final menus = panels;
    final models = menus.models,
        add = menus.add,
        source = menus.source,
        scope = menus.scope;
    final composer = Composer(
      d,
      draft,
      add,
      models,
      startVoice,
      send,
      answered,
    );
    final answer = complex
        ? AnswerWorkspace(
            d,
            t,
            advance,
            source,
            save,
            () => context.read<AppNavigation>().go(Destination.page, id: 0),
            widget.back,
            key: ObjectKey(t),
          )
        : AskAnswer(
            d,
            contextName,
            scope,
            source,
            () => advance(Example.bond),
            save,
          );
    final welcome = AskWelcome(
      d,
      title,
      contextName,
      composer,
      scope,
      () => setState(() => data.contextBook = null),
      startVoice,
      typeOnTv,
      send,
    );

    return Stack(
      children: [
        Positioned.fill(
          child: ConversationHeader(
            d,
            gutter,
            title,
            answered,
            scope,
            models,
            newChat,
            () => setState(() => data.contextBook = null),
            widget.back,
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
          child: complex
              ? Padding(
                  padding: EdgeInsets.symmetric(
                    horizontal: tv
                        ? 34
                        : d.wide
                        ? 46
                        : 0,
                  ),
                  child: answer,
                )
              : Align(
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
            right: d.short && !typed
                ? d.side + 245
                : split
                ? d.w * .53
                : gutter,
            child: Center(child: composer),
          ),
        if (tv && answered && !(t?.example?.recapStep ?? false))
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
                if (!complex)
                  action(
                    'Show connections',
                    Icons.hub_outlined,
                    () => advance(Example.bond),
                    tv: true,
                  ),
                gap(22),
                action('Follow up', Icons.graphic_eq, startVoice, tv: true),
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
              () => send(data.scope.free ? Example.free.prompt : question),
              prompt: data.scope.free ? Example.free.prompt : question,
            ),
          ),
      ],
    );
  }
}
