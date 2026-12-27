import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/free_models.dart';
import '../../data/reading_models.dart';
import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/foot_room.dart';
import '../chat/phone_sheet.dart';
import '../chat/terms.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../intelligence/accounts.dart';
import '../intelligence/missing_account.dart';
import '../library_session.dart';
import '../live/talk.dart';
import '../notebook/doors.dart';
import '../phone_chrome.dart';
import '../still_heard.dart';
import 'desk.dart';
import 'dock.dart';
import 'extras.dart';
import 'listening_capsule.dart';
import 'model_picker.dart';
import 'music_capsule.dart';
import 'open_book.dart';
import 'page.dart';

class ChatHub {
  ChatHub(
    this.context,
    this.session, {
    this.opened,
    this.read,
    this.listen,
    this.resumes = false,
    this.page,
    this.notes,
  }) {
    desk.chat.addListener(_remember);
    (_all[session] ??= []).add(this);
    if (page != null) live;
  }
  static final _all = Expando<List<ChatHub>>();

  final BuildContext context;
  final bool resumes;
  final LibrarySession session;
  final ValueChanged<String>? opened;
  final ReadAt? read;
  final HearFrom? listen;
  final OpenBook? page;
  final NotesDoors Function()? notes;
  PagePassage? _passage;
  ChatAttachment? _quoted;
  String? _last;
  late final desk = ChatDesk(
    session,
    consent: consent,
    connect: connect,
    phrase: phrase,
    resumes: resumes,
    within: page?.book,
    notes: notes,
  );
  late final live = LiveTalk(
    desk,
    read: read,
    listen: listen,
    page: page == null ? null : _talkPage,
    ended: page?.talked,
    cutOff: (listening) => offerListening(context, listening.carryOn),
  );

  static void offerListening(BuildContext context, VoidCallback carryOn) {
    if (!context.mounted) return;
    toast(
      context,
      context.words.listenPausedForCall,
      action: (label: context.words.listenCarryOn, tap: carryOn),
    );
  }

  TalkPage? _talkPage() => page!.talkPage(
    desk.attachments.contains(_quoted) ? _passage : null,
    plays: () => unawaited(live.end()),
  );

  void _remember() {
    final id = desk.chat.thread?['id'] as String?;
    if (id == null || id == _last) return;
    _last = id;
    opened?.call(id);
  }

  String phrase(ChatAction action) => switch (action) {
    ChatAction.recap => context.words.composerSayRecap,
    ChatAction.quiz => context.words.composerSayQuiz,
    ChatAction.people => context.words.composerSayPeople,
    ChatAction.explain => context.words.composerSayExplain,
  };

  Future<bool> consent() =>
      reviewTerms(context, FreeModels(session.api, session.reader.id));

  Future<void> connect() async {
    desk.focus.unfocus();
    final chat = desk.chat, models = chat.models;
    final picked = desk.unconnected
        ? null
        : chat.selected?.id.account ??
              models?.missing(chat.thread, mode: chat.mode);
    if (picked != null && await _choosesAnother(picked)) return;
    if (!context.mounted) return;
    final w = context.words;
    final reason = desk.unconnected
        ? '${w.composerNeedsAccount} ${w.composerWithoutAccount}'
        : null;
    await showChatSheet<void>(
      context,
      (w) => w.composerConnect,
      (_) => IntelligenceAccounts(
        session,
        fromChat: true,
        embedded: true,
        reason: reason,
      ),
    );
    await desk.chat.refreshModels();
  }

  Future<bool> _choosesAnother(String picked) async {
    final ModelSettings known;
    try {
      known = await ReadingModels(session.api, session.reader.id).read();
    } on Object catch (_) {
      return false;
    }
    if (!known.isMissing(picked) || !context.mounted) return false;
    final name = known.find(picked)?.service;
    final another = await showPanel<bool>(
      context,
      Builder(
        builder: (panel) => MissingAccount(
          name,
          choose: () => Navigator.pop(panel, true),
          reset: null,
        ),
      ),
    );
    if ((another ?? false) && context.mounted) await models(context);
    if (context.mounted) _keysReturnToTheDraft();
    return true;
  }

  void _keysReturnToTheDraft() {
    final byKeys =
        FocusManager.instance.highlightMode == FocusHighlightMode.traditional;
    if (byKeys && !displayOf(context).couch) desk.focus.requestFocus();
  }

  Future<void> models(BuildContext button) async {
    if (desk.chat.busy) return;
    desk.focus.unfocus();
    final models = desk.chat.models;
    if (models == null) return desk.chat.refreshModels();
    if (!button.mounted) return;
    final picked = await pickModel(
      button,
      models,
      desk.chat.selected?.id,
      thinking: ChatExtras.of(context)?.thinking,
      leaving: desk.moved,
    );
    if (picked == null) return;
    if (picked.connect) return connect();
    final model = picked.model;
    if (model == null || model.free && !await consent()) return;
    await desk.chat.choose(model);
  }

  void talk({TalkReason? reason}) => unawaited(_talk(reason));

  Future<void> _talk(TalkReason? reason) async {
    if (live.on.value) return live.expand();
    for (final other in [...?_all[session]]) {
      if (other == this || !other.live.active) continue;
      if (page == null || other.live.book?.id == page?.book.id) {
        return other.live.expand();
      }
      await other.live.end();
    }
    if (!desk.placed) await desk.settled;
    if (context.mounted) live.start(context, reason: reason);
  }

  Future<void> talkAbout(CatalogBook book, TalkReason reason) async {
    if (live.on.value) return live.expand();
    if (!live.reachable) await live.settled();
    if (!context.mounted) return;
    if (!live.reachable) return toast(context, live.whyNot(context.words));
    live.startAbout(context, book, reason);
  }

  Future<void> ask({
    String? question,
    PagePassage? passage,
    bool explain = false,
  }) async {
    final here = page!;
    if (!desk.placed) await desk.settled;
    if (!context.mounted) return;
    desk.panel.value = ComposerPanel.none;
    desk.writing.value = true;
    desk.chat.reached(here.book.id, here.chapter);
    final quoted = passage == null
        ? null
        : ChatAttachment.quote(
            passage.quote,
            book: here.book.id,
            chapter: here.chapter,
          );
    if (question == null && !explain) {
      if (quoted != null) _carry(quoted, passage!);
      return;
    }
    if (desk.chat.models == null) await desk.chat.refreshModels();
    if (!context.mounted) return;
    if (desk.offline || desk.chat.selected?.enabled != true) {
      if (quoted != null) _carry(quoted, passage!);
      if (question != null) desk.write(question);
      return desk.offline ? null : connect();
    }
    await desk.send(
      words: question,
      about: [?quoted],
      action: explain ? ChatAction.explain : null,
    );
  }

  void _carry(ChatAttachment quoted, PagePassage passage) {
    if (_quoted case final old? when desk.draft.text.trim().isEmpty) {
      desk.detach(old);
    }
    if (!desk.attachments.any((item) => item.body == quoted.body)) {
      desk.attach(quoted);
    }
    _quoted = desk.attachments
        .where((item) => item.body == quoted.body)
        .firstOrNull;
    _passage = passage;
  }

  Future<void> start(
    String? id, {
    CatalogBook? book,
    String? question,
    bool askNow = false,
    ChatAttachment? about,
  }) async {
    if (id != null) return desk.open(id);
    if (desk.opens) await desk.opened;
    if (about != null || question != null && askNow) {
      desk.begin(book);
    } else if (book != null) {
      desk.startIn(book);
    } else {
      desk.fresh();
    }
    if (about != null && !desk.chat.busy) {
      await Future<void>.value();
      desk.attach(about);
      desk.focus.requestFocus();
    }
    if (question == null) return;
    if (!askNow) return desk.write(question);
    if (desk.chat.models == null) await desk.chat.refreshModels();
    await desk.send(words: question);
  }

  void dispose() {
    _all[session]?.remove(this);
    desk.chat.removeListener(_remember);
    live.dispose();
    desk.dispose();
  }
}

class ChatRoute extends StatefulWidget {
  const ChatRoute(
    this.session, {
    this.thread,
    this.book,
    this.question,
    this.askNow = false,
    this.about,
    super.key,
  }) : hub = null,
       leave = null;

  ChatRoute.within(ChatHub this.hub, {this.leave, super.key})
    : session = hub.session,
      thread = null,
      book = null,
      question = null,
      about = null,
      askNow = false;

  final ChatHub? hub;
  final VoidCallback? leave;
  final LibrarySession session;
  final String? thread, question;
  final CatalogBook? book;
  final bool askNow;
  final ChatAttachment? about;

  @override
  State<ChatRoute> createState() => _ChatRouteState();
}

class _ChatRouteState extends State<ChatRoute> {
  late final hub = widget.hub ?? ChatHub(context, widget.session);
  late final sounding = hub.session.sounding;
  late final heard = StillHeard(sounding.changes, () => sounding.plays);
  late final music = widget.leave == null ? hub.page?.reader.music : null;
  late final played = switch (music) {
    null => null,
    final music => StillHeard(music, () => music.playing),
  };
  late final changes = Listenable.merge([
    hub.session.filmRun,
    heard,
    sounding.item,
    ?played,
  ]);

  bool get _headed =>
      hub.session.filmRun.value != null ||
      heard.value ||
      (played?.value ?? false);

  Widget? _playing() {
    if (sounding.item.value case final item? when heard.value) {
      return ListeningCapsule(hub.session, item);
    }
    final music = this.music;
    return music != null && played!.value ? MusicCapsule(music) : null;
  }

  @override
  void initState() {
    super.initState();
    if (widget.hub != null) return;
    unawaited(
      hub.start(
        widget.thread,
        book: widget.book,
        question: widget.question,
        askNow: widget.askNow,
        about: widget.about,
      ),
    );
  }

  @override
  void dispose() {
    heard.dispose();
    played?.dispose();
    if (widget.hub == null) hub.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final edge = MediaQuery.paddingOf(context);
    final foot = FootRoom.over(
      edge.bottom,
      otherwise: math.max(10, edge.bottom),
    );
    return Scaffold(
      backgroundColor: Tones.of(context).navigationCanvas,
      body: SafeArea(
        minimum: EdgeInsets.only(bottom: foot),
        child: PhoneChrome(
          button: null,
          clearance: 0,
          status: edge.top,
          backgroundInsets: EdgeInsets.only(
            top: edge.top,
            left: edge.left,
            right: edge.right,
            bottom: foot,
          ),
          child: Stack(
            fit: StackFit.expand,
            clipBehavior: Clip.none,
            children: [
              ListenableBuilder(
                listenable: changes,
                builder: (context, _) => ChatPage(
                  hub.desk,
                  active: true,
                  history: false,
                  toggleHistory: null,
                  back: widget.leave ?? () => Navigator.maybePop(context),
                  closes: widget.leave != null,
                  models: (button) => unawaited(hub.models(button)),
                  film: hub.session.filmRun.value,
                  playing: _playing(),
                  headed: _headed,
                  safeBottom: 0,
                ),
              ),
              ListenableBuilder(
                listenable: changes,
                builder: (context, _) => ChatDock(
                  hub.desk,
                  active: true,
                  safeBottom: 0,
                  headed: _headed,
                  talk: hub.talk,
                  live: hub.live,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
