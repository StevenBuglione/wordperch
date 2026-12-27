import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/catalog.dart';
import '../../data/free_models.dart';
import '../../domain/answer_source.dart';
import '../../domain/chat_answer.dart';
import '../../domain/reader_citation.dart';
import '../../kit.dart';
import '../../speech/dictation.dart';
import '../ask_controller.dart';
import '../chat/message.dart';
import '../chat/terms.dart';
import '../components.dart';
import '../guest/hand_panel.dart';
import '../i18n/language.dart';
import '../intelligence/problem_words.dart';
import '../library_session.dart';
import '../reading_page.dart';
import '../thinking/one_line.dart';
import 'ai_off.dart';
import 'answer.dart';
import 'ask_bar.dart';
import 'notebook_page.dart';
import 'notes.dart' show couchDoors;
import 'opening.dart';
import 'panes.dart';
import 'phone_input.dart';
import 'rows.dart';

class CouchTalk extends StatefulWidget {
  const CouchTalk(
    this.session,
    this.chat, {
    this.openChat,
    this.active = true,
    this.speech,
    super.key,
  });
  final LibrarySession session;
  final AskController chat;
  final ValueChanged<String>? openChat;
  final bool active;
  final Dictation? speech;

  @override
  State<CouchTalk> createState() => CouchTalkState();
}

class CouchTalkState extends State<CouchTalk> {
  static const _shown = 5;
  final _beginning = FocusNode(debugLabel: 'Newest answer');
  final _ask = FocusNode(debugLabel: 'Ask');
  final _scroll = ScrollController();
  final _latest = GlobalKey();
  int _turns = _shown;
  int _placed = 0;
  bool _answering = false;

  AskController get chat => widget.chat;

  FocusNode get entry => _beginning.context != null ? _beginning : _ask;

  final _asking = GlobalKey<CouchAskState>();
  late final _phone = PhoneInput(
    widget.session,
    chat,
    shown: _shownByPhone,
    listens: _showListening,
  );

  void _showListening() => WidgetsBinding.instance.addPostFrameCallback((_) {
    final at = _asking.currentContext;
    if (at == null || !at.mounted) return;
    unawaited(
      Scrollable.ensureVisible(
        at,
        alignment: .5,
        duration: motion(at, 320),
        curve: Curves.easeOutCubic,
      ),
    );
  });

  void _shownByPhone() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted || !_top) return;
    if (context.findAncestorStateOfType<CouchPanesState>() case final panes?) {
      if (!panes.inDetail) panes.toDetail();
    }
  });

  bool get _top => widget.active && (ModalRoute.of(context)?.isCurrent ?? true);

  void _sit() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (mounted) _phone.place(seated: _top);
  });

  @override
  void initState() {
    super.initState();
    chat.addListener(_changed);
    _changed();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    ModalRoute.isCurrentOf(context);
    _sit();
  }

  @override
  void didUpdateWidget(CouchTalk oldWidget) {
    super.didUpdateWidget(oldWidget);
    _sit();
  }

  @override
  void dispose() {
    chat.removeListener(_changed);
    _phone.dispose();
    _beginning.dispose();
    _ask.dispose();
    _scroll.dispose();
    super.dispose();
  }

  bool get _within =>
      _ask.hasFocus ||
      (context.findAncestorStateOfType<CouchPanesState>()?.inDetail ?? true);

  void _changed() {
    final answered = _answering && !chat.responding && !chat.busy;
    _answering = chat.responding || chat.busy && _answering;
    final count = chat.messages.length;
    if (count == _placed && !answered) return;
    _placed = count;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      if (_latest.currentContext case final at?) {
        Scrollable.ensureVisible(at, alignment: .03);
      }
      if (answered && _within && _beginning.context != null) {
        _beginning.requestFocus();
      }
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  bool back() => _asking.currentState?.back() ?? false;

  void ask(String words) => unawaited(_send(words));

  Future<void> _send(String words) async {
    if (chat.busy || chat.responding) return;
    _answering = true;
    _ask.requestFocus();
    await chat.send(
      question: words,
      consent: () => reviewTerms(
        context,
        FreeModels(widget.session.api, widget.session.reader.id),
      ),
    );
    if (mounted && !chat.responding) setState(() => _answering = false);
  }

  VoidCallback? _open(AnswerSource source) => switch (source.kind) {
    SourceKind.web => switch ((widget.session.tv?.guest, source.url)) {
      (final guest?, final link?)
          when guest.canHandOver && link.startsWith('https://') =>
        () => unawaited(
          continueOnPhone(
            context,
            guest,
            HandKind.source,
            title: source.label,
            link: link,
          ),
        ),
      _ => null,
    },
    SourceKind.chat => switch ((source.thread, widget.openChat)) {
      (final thread?, final open?) => () => open(thread),
      _ => null,
    },
    SourceKind.note => switch (source.page) {
      final page? => () => unawaited(
        openCouchPage(
          context,
          couchDoors(widget.session, _turn),
          page,
          line: source.block,
        ),
      ),
      _ => null,
    },
    SourceKind.book when source.whole => switch (widget.session.showBook) {
      final show? => () => show(
        CatalogBook.fromJson({
          'id': source.book,
          'title': source.label,
          'library': '',
        }),
      ),
      _ => null,
    },
    SourceKind.book when source.placed && (source.book ?? _book) != null =>
      () => unawaited(_visit((source.book ?? _book)!, source)),
    SourceKind.book => null,
  };

  String? get _book => chat.thread?['book'] as String? ?? chat.book?.id;

  void _turn(CatalogBook book, String href, String? quote) => unawaited(
    openCitedPassage(
      context,
      widget.session,
      book,
      ReaderCitation(book.id, href, quote ?? ''),
    ),
  );

  Future<void> _visit(String id, AnswerSource source) async {
    try {
      final book = chat.book?.id == id
          ? chat.book!
          : await widget.session.catalog.book(id);
      if (!mounted) return;
      await openCitedPassage(
        context,
        widget.session,
        book,
        ReaderCitation(
          id,
          '${source.href}#${source.start}',
          source.onPage!,
          end: source.end,
        ),
      );
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) => Focus(
    canRequestFocus: false,
    skipTraversal: true,
    onFocusChange: (on) => _phone.engage(on: on),
    child: _talk(),
  );

  String? get _problem =>
      chat.error == aiNotOnThisTv && !chat.mayAsk(widget.session.lentAi)
      ? null
      : chat.error;

  Widget _talk() => ListenableBuilder(
    listenable: Listenable.merge([
      chat,
      widget.session.activity,
      _phone,
      widget.session.tv?.ai,
    ]),
    builder: (context, _) {
      final words = context.words;
      if (chat.thread == null && chat.messages.isEmpty) {
        if (chat.busy && !_answering) return const _Waiting();
        if (_problem case final problem? when !_answering) {
          return CouchNote(problem, null);
        }
        return CouchOpening(
          widget.session,
          chat,
          ask: ask,
          first: _ask,
          waiting: chat.busy,
          speech: widget.speech,
          asking: _asking,
          phone: _phone.help,
        );
      }
      final turns = chat.messages;
      final from = _startOf(turns);
      final newest = turns.lastIndexWhere((m) => m['role'] == 'assistant');
      final question = turns.lastIndexWhere((m) => m['role'] == 'reader');
      return SingleChildScrollView(
        controller: _scroll,
        padding: EdgeInsets.only(
          top: CouchScroll.lead,
          bottom: CouchScroll.foot(context),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            _Heading(
              chat.thread?['title'] as String? ?? '',
              chat.thread?['projectName'] as String? ?? chat.contextTitle,
            ),
            if (from > 0)
              CouchRow(
                words.couchEarlier,
                () => setState(() => _turns += _shown),
                icon: Icons.keyboard_arrow_up,
              ),
            for (final (i, message) in turns.indexed.skip(from))
              if (message['role'] == 'reader')
                Padding(
                  key: i == question ? _latest : null,
                  padding: const EdgeInsetsDirectional.only(
                    start: 160,
                    top: 34,
                    bottom: 18,
                  ),
                  child: ReaderTurn(message),
                )
              else
                CouchAnswer(
                  widget.session,
                  message,
                  widget.session.activity?.state.tasks[message['task']],
                  open: _open,
                  beginning: i == newest ? _beginning : null,
                ),
            if (chat.responding || chat.busy && _answering)
              Padding(
                padding: const EdgeInsets.all(ReadStep.inset),
                child: StepsLine(
                  words.workingOn(
                    widget.session.activity,
                    chat.thread?['liveTask'] as String?,
                  ),
                ),
              ),
            if (_problem case final problem?)
              Padding(
                padding: const EdgeInsets.all(ReadStep.inset),
                child: Semantics(
                  liveRegion: true,
                  child: text(problem, CouchText.body, height: 1.4),
                ),
              ),
            gap(24),
            Padding(
              padding: EdgeInsets.symmetric(
                horizontal: chat.canAsk ? 0 : ReadStep.inset,
              ),
              child: chat.canAsk && !chat.mayAsk(widget.session.lentAi)
                  ? CouchAiOff(
                      byUse: widget.session.lentAi.any,
                      focusNode: _ask,
                    )
                  : chat.canAsk
                  ? CouchAsk(
                      ask,
                      ideas: newest == turns.length - 1 && newest >= 0
                          ? suggestions(turns[newest])
                          : const [],
                      answering: chat.responding
                          ? () => unawaited(chat.stop())
                          : null,
                      first: _ask,
                      speech: widget.speech,
                      phone: _phone.help,
                      key: _asking,
                    )
                  : text(
                      words.clientConnectAnAIAccountOnYourPhone,
                      CouchText.small,
                      color: muted,
                      height: 1.4,
                    ),
            ),
          ],
        ),
      );
    },
  );

  int _startOf(List<Json> turns) {
    var left = _turns;
    for (var i = turns.length - 1; i >= 0; i--) {
      if (turns[i]['role'] == 'reader' && --left == 0) return i;
    }
    return 0;
  }
}

class _Heading extends StatelessWidget {
  const _Heading(this.title, this.book);
  final String title;
  final String? book;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: ReadStep.inset),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 6,
      children: [
        Semantics(
          header: true,
          child: text(
            title,
            CouchText.head,
            bold: true,
            tracking: -.6,
            lines: 2,
            height: 1.16,
          ),
        ),
        if (book case final name?)
          text(name, CouchText.small, color: muted, lines: 1),
      ],
    ),
  );
}

class _Waiting extends StatelessWidget {
  const _Waiting();

  @override
  Widget build(BuildContext context) => const Center(
    child: SizedBox.square(
      dimension: 44,
      child: CircularProgressIndicator(strokeWidth: 3),
    ),
  );
}
