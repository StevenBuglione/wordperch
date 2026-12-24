import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/rendering.dart' show ScrollDirection;
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/task_feed.dart';
import '../../domain/chat_answer.dart';
import '../../domain/chat_attachment.dart';
import '../../domain/chat_shelf.dart' show startsNewDay;
import '../../domain/task_state.dart' show taskRunning;
import '../../domain/thinking.dart';
import '../../domain/wire_values.dart' show items;
import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/faded_glass.dart';
import '../../ui/wp_glyph.dart';
import '../answers/answer.dart';
import '../answers/look.dart';
import '../answers/passage.dart';
import '../answers/prose.dart';
import '../answers/waiting.dart';
import '../chat/answer_text.dart';
import '../chats/dock_line.dart';
import '../chats/words.dart' show chatDay;
import '../components.dart';
import '../i18n/language.dart';
import '../live/stage/kept.dart';
import '../page_top.dart';
import '../thinking/lead.dart';
import '../thinking/words.dart';
import 'chips.dart';
import 'desk.dart';
import 'place.dart';
import 'sources.dart';

class Turns extends StatefulWidget {
  const Turns(
    this.desk, {
    required this.colors,
    required this.top,
    required this.bottom,
    super.key,
  });
  final ChatDesk desk;
  final CoverTint colors;
  final double top, bottom;

  @override
  State<Turns> createState() => _TurnsState();
}

typedef _Turn = ({GlobalKey key, List<int> messages, bool newest});

class _TurnsState extends State<Turns> {
  late final scroll = ChatPlace(desk.spot, shifted: _shifted);
  final keys = <String, GlobalKey>{};
  final opened = <(GlobalKey, int)>{};
  GlobalKey? arriving;
  double travel = 0;
  String? landing;
  bool waited = false, reading = false;
  bool byHand = false;
  late bool pinned = desk.answering;
  late final away = ValueNotifier(desk.spot > 420);
  ChatDesk get desk => widget.desk;

  @override
  void initState() {
    super.initState();
    desk.sent.addListener(_sent);
  }

  @override
  void dispose() {
    desk.sent.removeListener(_sent);
    scroll.dispose();
    away.dispose();
    super.dispose();
  }

  void _sent() {
    final fresh = arriving == null;
    pinned = true;
    reading = false;
    arriving ??= GlobalKey();
    if (fresh && !MediaQuery.disableAnimationsOf(context)) {
      scroll.enters(arriving!);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _glide(520, thinkingOpens);
      });
    } else {
      latest();
    }
  }

  void latest() => _glide(420, curve);

  void _glide(int milliseconds, Curve along) {
    if (!scroll.hasClients) return;
    byHand = false;
    scroll.follow();
    unawaited(
      scroll.animateTo(
        0,
        duration: motion(context, milliseconds),
        curve: along,
      ),
    );
  }

  void _shifted() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (mounted && scroll.hasClients) _far(scroll.offset);
  });

  void _far(double at) =>
      away.value = at > 420 || !reading && at > 40 && scroll.gained > 40;

  void _toggle(GlobalKey row, int answer, {required bool working}) {
    final at = (row, answer);
    final opens = !opened.contains(at);
    final box = row.currentContext?.findRenderObject();
    final whole = context.findRenderObject();
    var seen = true;
    if (box is RenderBox && whole is RenderBox) {
      final line = lead(row, answer)?.findRenderObject();
      if (line is RenderBox) {
        seen =
            line.localToGlobal(Offset.zero, ancestor: whole).dy >=
            widget.top - 12;
      }
    }
    setState(() => opens ? opened.add(at) : opened.remove(at));
    scroll.toggles(row, opens: opens, seen: seen, working: working);
  }

  BuildContext? lead(GlobalKey row, int answer) {
    BuildContext? found;
    void look(Element element) {
      if (found != null) return;
      if (element.widget.key == ValueKey('thinking-$answer')) {
        found = element;
        return;
      }
      element.visitChildren(look);
    }

    (row.currentContext as Element?)?.visitChildren(look);
    return found;
  }

  bool moved(ScrollNotification note) {
    if (note.depth != 0) return false;
    if (note is ScrollEndNotification) {
      desk.rest(math.max(0, note.metrics.pixels));
    }
    if (note is ScrollStartNotification) {
      byHand = note.dragDetails != null;
      travel = 0;
    } else if (note is UserScrollNotification) {
      if (note.direction != ScrollDirection.idle) byHand = true;
    } else if (note is ScrollUpdateNotification) {
      final delta = note.scrollDelta ?? 0;
      if (travel.sign != delta.sign) travel = 0;
      travel += delta;
      final at = note.metrics.pixels;
      if (byHand) at > 24 ? scroll.hold() : scroll.follow();
      _far(at);
      if (!byHand && note.dragDetails == null && travel.abs() < 90) {
        return false;
      }
      final busy = desk.focus.hasFocus || desk.hasDraft || desk.answering;
      if (travel > 64 && at > 90 && !busy) desk.writing.value = false;
      if (travel < -28 || at < 24) desk.writing.value = true;
    }
    return false;
  }

  DateTime? _day(int i) {
    final messages = desk.chat.messages;
    final at = messages[i]['createdAt'] as int?;
    final before = i == 0 ? null : messages[i - 1]['createdAt'] as int?;
    return at != null && startsNewDay(before, at)
        ? DateTime.fromMillisecondsSinceEpoch(at)
        : null;
  }

  List<_Turn> _grouped({required bool unsent}) {
    final messages = desk.chat.messages;
    final groups = <List<int>>[];
    for (final (i, message) in messages.indexed) {
      if (groups.isEmpty || message['role'] == 'reader') groups.add([]);
      groups.last.add(i);
    }
    if (unsent) {
      arriving ??= GlobalKey();
    } else if (arriving case final key? when groups.isNotEmpty) {
      final id = messages[groups.last.first]['id'] as String;
      keys.putIfAbsent(id, () => key);
      arriving = null;
    }
    final turns = <_Turn>[
      if (unsent) (key: arriving!, messages: const [], newest: true),
      for (final (i, group) in groups.indexed.toList().reversed)
        (
          key: keys.putIfAbsent(
            messages[group.first]['id'] as String,
            GlobalKey.new,
          ),
          messages: group,
          newest: i == groups.length - 1 && !unsent,
        ),
    ];
    scroll.newest = turns.firstOrNull?.key;
    return turns;
  }

  Widget _turn(
    _Turn turn, {
    required double room,
    required Outgoing? out,
    required ({String? task})? live,
    required bool waiting,
  }) {
    final messages = desk.chat.messages;
    var answer = 0;
    final rows = <Widget>[
      if (out != null) _Outgoing(desk, out),
      for (final i in turn.messages)
        if (messages[i]['role'] == 'reader')
          ReaderWords(
            day: _day(i),
            bodyText(messages[i]),
            quotes: [
              for (final part in items(messages[i], 'context'))
                if (part['quote'] case final String quote) quote,
            ],
          )
        else
          _reply(turn, answer++, message: messages[i], last: !waiting),
      if (live != null) _reply(turn, answer, task: live.task),
    ];
    return ChatRow(
      scroll,
      turn.key,
      key: turn.key,
      child: ConstrainedBox(
        constraints: BoxConstraints(minHeight: room),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: rows,
        ),
      ),
    );
  }

  Widget _reply(
    _Turn turn,
    int answer, {
    Json? message,
    String? task,
    bool last = false,
  }) {
    final messages = desk.chat.messages;
    return _Reply(
      desk,
      key: ValueKey('answer-$answer'),
      at: answer,
      message: message,
      task: task,
      last: last && turn.newest && message == messages.last,
      fresh: message != null && message['id'] == landing,
      before: message == null
          ? null
          : questionBefore(messages, messages.indexOf(message)),
      colors: widget.colors,
      open: opened.contains((turn.key, answer)),
      toggle: ({required working}) =>
          _toggle(turn.key, answer, working: working),
      begins: scroll.hold,
      grows: (opens) {
        reading = true;
        scroll.toggles(turn.key, opens: opens, seen: true, working: false);
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final chat = desk.chat;
    final out = desk.outgoing;
    final lastAsk = chat.messages
        .where((m) => m['role'] == 'reader')
        .lastOrNull;
    final landed =
        out != null &&
        lastAsk != null &&
        bodyText(lastAsk).trim() == out.question.trim() &&
        chat.messages.last['role'] == 'reader';
    final waiting =
        chat.responding || out != null && out.problem == null && chat.busy;
    final live = chat.thread?['liveTask'] as String?;
    if (waited && !waiting && chat.messages.lastOrNull?['role'] != 'reader') {
      landing = chat.messages.lastOrNull?['id'] as String?;
    }
    waited = waiting;
    final unsent = out != null && !landed;
    final turns = _grouped(unsent: unsent);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        NotificationListener<ScrollNotification>(
          onNotification: moved,
          child: LayoutBuilder(
            builder: (context, box) => ReachTop((context, status) {
              final top = widget.top + 14 + status;
              final bottom = widget.bottom + 20;
              final room = math.max(
                0.0,
                box.maxHeight - widget.top - 14 - bottom,
              );
              scroll.within(room);
              return AnswerRoom(
                top: top,
                bottom: bottom,
                child: Align(
                  alignment: Alignment.topCenter,
                  child: ListView.builder(
                    controller: scroll,
                    reverse: true,
                    shrinkWrap: true,
                    keyboardDismissBehavior:
                        ScrollViewKeyboardDismissBehavior.onDrag,
                    padding: EdgeInsets.fromLTRB(20, top, 20, bottom),
                    itemCount: turns.length,
                    findChildIndexCallback: (key) {
                      final at = turns.indexWhere((turn) => turn.key == key);
                      return at < 0 ? null : at;
                    },
                    itemBuilder: (_, i) => _turn(
                      turns[i],
                      room: i == 0 && pinned ? room : 0,
                      out: i == 0 && unsent ? out : null,
                      live: i == 0 && waiting ? (task: live) : null,
                      waiting: waiting,
                    ),
                  ),
                ),
              );
            }),
          ),
        ),
        ValueListenableBuilder(
          valueListenable: away,
          builder: (context, far, child) {
            final button = IgnorePointer(
              ignoring: !far,
              child: ExcludeSemantics(
                excluding: !far,
                child: FadedGlass.towards(
                  far ? 1 : 0,
                  duration: motion(context, 180),
                  child: AnimatedScale(
                    scale: far ? 1 : .7,
                    duration: motion(context, 260),
                    curve: curve,
                    child: child,
                  ),
                ),
              ),
            );
            Widget above(double top) => Align(
              alignment: Alignment.bottomCenter,
              child: Padding(
                padding: EdgeInsets.only(bottom: top + 12),
                child: button,
              ),
            );
            return Positioned.fill(
              child: DockLine.around(context)
                  ? DockTop((_, top) => above(top))
                  : above(widget.bottom),
            );
          },
          child: GlassSurface(
            child: circle(
              context.words.composerLatest,
              Icons.arrow_downward,
              latest,
              flat: true,
              size: 44,
            ),
          ),
        ),
      ],
    );
  }
}

class ReaderWords extends StatelessWidget {
  const ReaderWords(
    this.words, {
    this.quotes = const [],
    this.day,
    this.foot,
    super.key,
  });
  final DateTime? day;
  final String words;
  final List<String> quotes;
  final Widget? foot;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final width = MediaQuery.sizeOf(context).width;
    return Padding(
      padding: const EdgeInsets.only(top: 30, bottom: 6),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.end,
        spacing: 8,
        children: [
          if (day case final day?)
            SizedBox(
              width: double.infinity,
              child: Padding(
                padding: const EdgeInsets.only(top: 10, bottom: 14),
                child: text(
                  chatDay(context, day, DateTime.now()),
                  14,
                  color: muted,
                  weight: FontWeight.w500,
                  tracking: -.05,
                  align: TextAlign.center,
                  phone: PhoneText.second,
                ),
              ),
            ),
          for (final quote in quotes)
            Padding(
              padding: const EdgeInsetsDirectional.only(start: 56, end: 4),
              child: text(
                '“${quote.trim().replaceAll(RegExp(r'^[“"]|[”"]$'), '')}”',
                17,
                book: true,
                height: 1.36,
                color: muted,
                lines: 4,
                align: TextAlign.end,
              ),
            ),
          if (words.trim().isNotEmpty)
            Container(
              constraints: BoxConstraints(maxWidth: math.min(width * .8, 330)),
              decoration: BoxDecoration(
                color: tone.ink.withValues(
                  alpha: tone == Tones.paper ? .075 : .125,
                ),
                borderRadius: BorderRadius.circular(UiCorner.group),
              ),
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
              child: text(words, 17, height: 1.34, tracking: -.15),
            ),
          ?foot,
        ],
      ),
    );
  }
}

class _Outgoing extends StatelessWidget {
  const _Outgoing(this.desk, this.item);
  final ChatDesk desk;
  final Outgoing item;

  @override
  Widget build(BuildContext context) {
    final failed = item.problem != null;
    final tone = Tones.of(context);
    Widget act(String label, VoidCallback run, {bool strong = false}) => Press(
      label,
      run,
      SizedBox(
        height: 44,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: Center(
            widthFactor: 1,
            child: text(
              label,
              15,
              weight: strong ? FontWeight.w600 : FontWeight.w500,
              color: tone.accent,
            ),
          ),
        ),
      ),
      grow: false,
    );
    return TweenAnimationBuilder<double>(
      tween: Tween(begin: 0, end: 1),
      duration: motion(context, 340),
      curve: const Cubic(.3, 1.2, .4, 1),
      builder: (context, t, child) => Transform.translate(
        offset: Offset(0, 46 * (1 - t)),
        child: Transform.scale(
          scale: .92 + .08 * t,
          alignment: Alignment.bottomRight,
          child: Opacity(opacity: t.clamp(0.0, 1.0), child: child),
        ),
      ),
      child: ReaderWords(
        item.question,
        quotes: [
          for (final part in item.attachments)
            if (part.quoted) part.body!,
        ],
        foot: !failed
            ? null
            : Column(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: [
                  if (item.problem!.isNotEmpty)
                    Semantics(
                      liveRegion: true,
                      child: text(
                        item.problem!,
                        15,
                        color: muted,
                        align: TextAlign.end,
                      ),
                    ),
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      act(context.words.composerEdit, desk.takeBack),
                      act(
                        context.words.composerTryAgain,
                        () => unawaited(desk.retry()),
                        strong: true,
                      ),
                    ],
                  ),
                ],
              ),
      ),
    );
  }
}

class _Reply extends StatefulWidget {
  const _Reply(
    this.desk, {
    required this.at,
    required this.message,
    required this.task,
    required this.last,
    required this.fresh,
    required this.before,
    required this.colors,
    required this.open,
    required this.toggle,
    required this.begins,
    required this.grows,
    super.key,
  });
  final ValueChanged<bool> grows;
  final ChatDesk desk;
  final int at;
  final Json? message;
  final String? task, before;
  final bool last, fresh, open;
  final CoverTint colors;
  final void Function({required bool working}) toggle;
  final VoidCallback begins;

  @override
  State<_Reply> createState() => _ReplyState();
}

class _ReplyState extends State<_Reply> with SingleTickerProviderStateMixin {
  late final Ticker ticker = createTicker(advance);
  Duration last = Duration.zero;
  double shown = 0;
  late bool worked = widget.message == null;

  TaskFeed? get feed => widget.desk.chat.feed;
  String get full {
    final id = widget.task;
    return id == null ? '' : feed?.state.answer(id) ?? '';
  }

  @override
  void initState() {
    super.initState();
    _run();
  }

  void _run() {
    if (widget.message == null) {
      if (!ticker.isActive) ticker.start().ignore();
    } else {
      ticker.stop();
    }
  }

  void advance(Duration now) {
    final seconds = math.max(0, (now - last).inMicroseconds) / 1e6;
    last = now;
    final goal =
        full.length +
        (full.isNotEmpty && AnswerLook.on(context)
            ? AnswerProse.trail.ceil()
            : 0);
    if (shown >= goal) return;
    final before = shown.floor();
    shown = math.min(
      goal.toDouble(),
      shown + seconds * math.max(46, (goal - shown) * 5),
    );
    if (shown.floor() != before) setState(() {});
  }

  @override
  void didUpdateWidget(_Reply old) {
    super.didUpdateWidget(old);
    if (old.task != widget.task && old.task != null) shown = 0;
    _run();
  }

  @override
  void dispose() {
    ticker.dispose();
    super.dispose();
  }

  String _visible() {
    final whole = full;
    if (MediaQuery.disableAnimationsOf(context)) return whole;
    final end = shown.floor().clamp(0, whole.length);
    if (end == whole.length) return whole;
    final space = whole.lastIndexOf(RegExp(r'\s'), end);
    return whole.substring(0, math.max(0, space));
  }

  Widget _scoped(Widget line, {required bool waiting}) => AnswerLook.on(context)
      ? WaitingScope(widget.desk, line, waiting: waiting)
      : line;

  String? _instead(Thinking thinking) {
    final words = context.words;
    final desk = widget.desk, feed = this.feed;
    if (desk.offline || feed != null && !feed.connected && feed.failures > 1) {
      return words.composerReconnecting;
    }
    final task = feed?.state.tasks[widget.task];
    if (AnswerLook.on(context) && thinking.empty) {
      if (task == null) return words.answerSending;
      if (items(task, 'steps').isEmpty && task['status'] != 'queued') {
        final model = desk.chat.selected?.label;
        if (model != null) return words.answerReadsQuestion(model);
      }
    }
    if (task == null || !taskRunning(task)) return null;
    if (task['status'] == 'queued') {
      final free = (task['provider'] as Json?)?['free'] == true;
      final line = free ? words.thinkingQueuedFree : words.thinkingQueued;
      final ahead = (task['queue'] as Json?)?['position'] as int? ?? 0;
      return ahead > 0 ? words.thinkingAhead(line, ahead) : line;
    }
    if (!thinking.empty) return null;
    final step = items(task, 'steps').where((s) => s['endedAt'] == null);
    return switch (step.lastOrNull) {
      {'kind': 'waiting' || 'sending' || 'writing'} => null,
      {'label': final String label} => words.said(label),
      _ => null,
    };
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([
      widget.desk.chat,
      if (widget.message == null) ?feed,
    ]),
    builder: (context, _) {
      final message = widget.message;
      final body = message == null ? _visible() : '';
      final id = widget.task;
      final live = id == null ? null : feed?.state.thinking(id);
      final thinking = message != null
          ? Thinking.saved(message)
          : (live ?? Thinking.none).as(
              body.isEmpty ? ThinkingState.working : ThinkingState.answering,
            );
      if (worked && !thinking.working && widget.open) widget.begins();
      worked = thinking.working;
      final leads = thinking.working || !thinking.empty;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (leads)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: _scoped(
                waiting: message == null && body.isEmpty,
                ThinkingLead(
                  thinking,
                  key: ValueKey('thinking-${widget.at}'),
                  open: widget.open,
                  toggle: () => widget.toggle(working: thinking.working),
                  instead: thinking.working ? _instead(thinking) : null,
                  chapter: message == null
                      ? widget.desk.chapter
                      : (message['scope'] as Json?)?['upToChapter'] as int?,
                ),
              ),
            ),
          if (message != null && AnswerLook.on(context))
            ClearAnswer(
              widget.desk,
              message,
              last: widget.last,
              before: widget.before,
              colors: widget.colors,
              led: leads,
              stopped: thinking.stopped,
              grows: widget.grows,
              place: AnswerPlaces.of(context),
            )
          else if (message != null)
            Answer(
              widget.desk,
              message,
              last: widget.last,
              fresh: widget.fresh,
              before: widget.before,
              colors: widget.colors,
              led: leads,
              stopped: thinking.stopped,
            )
          else if (body.isNotEmpty)
            Padding(
              padding: EdgeInsets.only(top: leads ? 4 : 14),
              child: AnimatedSize(
                duration: motion(context, 180),
                curve: curve,
                alignment: Alignment.topLeft,
                clipBehavior: Clip.none,
                child: SizedBox(
                  width: double.infinity,
                  child: AnswerLook.on(context)
                      ? AnswerProse(
                          body,
                          arriving: true,
                          ahead: MediaQuery.disableAnimationsOf(context)
                              ? double.infinity
                              : math.max(0, shown - body.length),
                        )
                      : AnswerText(body, 20, book: true, arriving: true),
                ),
              ),
            ),
        ],
      );
    },
  );
}

class Answer extends StatelessWidget {
  const Answer(
    this.desk,
    this.message, {
    required this.last,
    required this.before,
    this.colors,
    this.fresh = false,
    this.led = false,
    this.stopped = false,
    super.key,
  });
  final CoverTint? colors;
  final ChatDesk desk;
  final Json message;
  final bool last, fresh, led, stopped;
  final String? before;

  void quote(BuildContext context, String words) {
    if (words.trim().isEmpty) return;
    desk.attach(
      ChatAttachment(
        kind: AttachmentKind.passage,
        title: ChatAttachment.excerpt(words),
        body: ChatAttachment.clip(words.trim(), ChatAttachment.quoteLimit),
      ),
    );
    desk.focus.requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    final body = bodyText(message);
    final cites = parts(message, 'citation').toList();
    final pictures = keptPictures(message);
    final task = desk.chat.feed?.state.tasks[message['task']];
    final problem = problemText(message, task);
    final unanswered = body.trim().isEmpty && problem != null;
    final next = last ? suggestions(message) : const <String>[];
    final tone = Tones.of(context);
    var chosen = '';
    Widget glyph(IconData icon) =>
        WpGlyph(icon, size: 19, color: tone.secondary);
    Widget tool(String label, Widget icon, VoidCallback run) => Press(
      label,
      run,
      SizedBox(width: 42, height: 44, child: Center(child: icon)),
      grow: false,
    );
    return Padding(
      padding: EdgeInsets.only(
        top: !led
            ? 14
            : unanswered
            ? 0
            : 4,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (body.trim().isNotEmpty)
            SelectionArea(
              onSelectionChanged: (value) => chosen = value?.plainText ?? '',
              contextMenuBuilder: (context, region) =>
                  AdaptiveTextSelectionToolbar.buttonItems(
                    anchors: region.contextMenuAnchors,
                    buttonItems: [
                      ContextMenuButtonItem(
                        label: context.words.composerQuoteAnswer,
                        onPressed: () {
                          ContextMenuController.removeAny();
                          region.clearSelection();
                          quote(context, chosen);
                        },
                      ),
                      ...region.contextMenuButtonItems,
                    ],
                  ),
              child: SizedBox(
                width: double.infinity,
                child: AnswerText(body, 20, book: true),
              ),
            ),
          if (problem != null && !(led && stopped))
            Padding(
              padding: EdgeInsets.only(top: led && unanswered ? 0 : 8),
              child: text(problem, 15, color: muted),
            ),
          _Landing(
            fresh,
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (pictures.isNotEmpty) KeptMoments(pictures, colors),
                if (cites.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 4),
                    child: AnswerSources(desk, cites),
                  ),
                if (last && body.trim().isNotEmpty)
                  Transform.translate(
                    offset: const Offset(-11, 0),
                    child: Row(
                      children: [
                        tool(
                          context.words.composerCopyAnswer,
                          glyph(Icons.content_copy),
                          () async {
                            await Clipboard.setData(ClipboardData(text: body));
                            if (context.mounted) {
                              toast(context, context.words.composerCopied);
                            }
                          },
                        ),
                        if (before case final question?)
                          tool(
                            context.words.composerAskAgain,
                            glyph(Icons.refresh),
                            () => unawaited(desk.send(words: question)),
                          ),
                        tool(
                          context.words.composerQuoteAnswer,
                          QuoteMark(18, tone.secondary),
                          () => quote(
                            context,
                            body
                                .split('\n')
                                .firstWhere((s) => s.trim().isNotEmpty),
                          ),
                        ),
                      ],
                    ),
                  ),
                for (final (label, question) in [
                  if (before case final again? when last && unanswered)
                    (context.words.composerAskAgain, again),
                  for (final question in next) (question, question),
                ])
                  Press(
                    label,
                    () => unawaited(desk.send(words: question)),
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 11),
                      child: Row(
                        children: [
                          Expanded(
                            child: text(
                              label,
                              17,
                              tracking: -.2,
                              color: tone.accent,
                            ),
                          ),
                        ],
                      ),
                    ),
                    grow: false,
                    radius: UiCorner.cell,
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Landing extends StatelessWidget {
  const _Landing(this.fresh, this.child);
  final bool fresh;
  final Widget child;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: fresh ? 0 : 1, end: 1),
    duration: motion(context, 420),
    curve: Curves.easeOut,
    builder: (context, t, child) => Opacity(
      opacity: t,
      child: Transform.translate(offset: Offset(0, 8 * (1 - t)), child: child),
    ),
    child: child,
  );
}
