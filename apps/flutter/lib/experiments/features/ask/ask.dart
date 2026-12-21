import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../../presets.dart';
import 'answer.dart';
import 'citation.dart';
import 'composer.dart';
import 'conversation_frame.dart';
import 'conversation_header.dart';
import 'conversations.dart';
import 'history.dart';
import 'keep_answer.dart';
import 'panels.dart';
import 'source_panel.dart';
import 'source_picker.dart';
import 'voice.dart';
import 'welcome.dart';
import 'workspace.dart';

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
  LocalHistoryEntry? _sourceEntry;
  Citation? _citation;
  void _closeSource() => _sourceEntry?.remove();
  void _read(Citation citation) {
    final d = widget.d;
    Navigator.of(context).push(
      PageRouteBuilder<void>(
        transitionDuration: motion(context, 240),
        reverseTransitionDuration: motion(context, 180),
        transitionsBuilder: (_, animation, _, child) =>
            FadeTransition(opacity: animation, child: child),
        pageBuilder: (reader, _, _) => CitationReader(d, citation, () {
          final turn =
              store.latest ??
              Turn.sample(Example.why, ReadingScope.from(0), data.model, []);
          unawaited(
            sheet(
              reader,
              'Notebook',
              KeepAnswer(turn, () {
                Navigator.of(reader).pop();
                widget.open(Scene.notes);
              }),
            ),
          );
        }),
      ),
    );
  }

  void _source() {
    final d = widget.d;
    final citation = Citation.forTurn(store.latest, data.scope);
    if (!d.wide && !d.couch) {
      unawaited(
        SourcePanel.present(context, d, citation, () => _read(citation)),
      );
      return;
    }
    if (_sourceEntry == null) {
      final route = ModalRoute.of(context)!;
      _sourceEntry = LocalHistoryEntry(
        onRemove: () {
          _sourceEntry = null;
          if (mounted) setState(() => _citation = null);
        },
      );
      route.addLocalHistoryEntry(_sourceEntry!);
    }
    setState(() => _citation = citation);
  }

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
          unawaited(menus.models());
        case Destination.sceneCatalog:
          unawaited(menus.models(true));
        case Destination.sceneSource:
          _source();
        case Destination.sceneAdd:
          menus.add();
        case Destination.sceneNote:
          unawaited(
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
          history(context, widget.d);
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
    _closeSource();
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
      unawaited(
        sheet(
          context,
          'Save to Notebook',
          KeepAnswer(t, () {
            setState(() => saved = true);
            widget.open(Scene.notes);
          }),
        ),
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
    final showSource = _citation != null;
    final reserve = showSource && !tv
        ? d.w * .36 + (d.w < 1100 ? 16 : 28)
        : 0.0;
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
    final gutter = chatInset(d, answered);
    void newChat() {
      _closeSource();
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
    final menus = panels;
    final models = menus.models,
        add = menus.add,
        source = _source,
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

    Widget frame(Widget answer) => ConversationFrame(
      d,
      answered: answered,
      hasScope: !data.scope.free,
      header: ConversationHeader(
        d,
        gutter,
        title,
        answered,
        scope,
        models,
        newChat,
        () => setState(() => data.contextBook = null),
        showSource ? _closeSource : widget.back,
      ),
      composer: !tv && (d.mobile || answered) ? composer : null,
      body: tv && showSource
          ? null
          : complex
          ? Padding(
              padding: EdgeInsets.symmetric(horizontal: tv ? 34 : 0),
              child: answer,
            )
          : Align(
              alignment: answered && !tv && (d.wide || d.mobile)
                  ? Alignment.topCenter
                  : Alignment.center,
              child: SingleChildScrollView(
                padding: EdgeInsets.symmetric(
                  vertical: !answered
                      ? 0
                      : tv
                      ? 8
                      : d.short
                      ? 4
                      : 16,
                ),
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    maxWidth: tv
                        ? 1260
                        : answered && d.split
                        ? 716
                        : 720,
                  ),
                  child: answered ? answer : welcome,
                ),
              ),
            ),
      remote: tv && answered && !showSource && !(t?.example?.recapStep ?? false)
          ? Row(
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
                    Icons.people_outline,
                    () => advance(Example.bond),
                    tv: true,
                  ),
                gap(22),
                action('Follow up', Icons.graphic_eq, startVoice, tv: true),
                gap(22),
                action('Type', Icons.keyboard_outlined, typeOnTv, tv: true),
              ],
            )
          : null,
    );
    final chat = complex
        ? AnswerWorkspace(
            d,
            t,
            advance,
            source,
            save,
            () => context.read<AppNavigation>().go(Destination.page, id: 0),
            widget.back,
            frame: frame,
            showingSource: showSource,
            key: ObjectKey(t),
          )
        : frame(AskAnswer(d, source, () => advance(Example.bond), save));
    return CallbackShortcuts(
      bindings: {
        if (showSource) ...{
          const SingleActivator(LogicalKeyboardKey.escape): _closeSource,
          const SingleActivator(LogicalKeyboardKey.goBack): _closeSource,
        },
      },
      child: Stack(
        fit: StackFit.expand,
        children: [
          AnimatedPositioned(
            duration: motion(context, 220),
            curve: curve,
            top: 0,
            bottom: 0,
            left: 0,
            right: reserve,
            child: chat,
          ),
          if (_citation case final citation?)
            Positioned(
              right: tv ? 0 : gutter,
              top: tv ? 0 : d.header,
              bottom: tv ? 0 : d.bottom + (d.h < 700 ? 5 : 22),
              width: tv ? d.w : d.w * .36,
              child: DecoratedBox(
                decoration: tv
                    ? const BoxDecoration()
                    : pane(
                        radius: 24,
                        fill: const Color(0x0cffffff),
                        line: const Color(0x14ffffff),
                      ),
                child: SourcePanel(
                  d,
                  citation,
                  _closeSource,
                  () => _read(citation),
                ),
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
      ),
    );
  }
}
