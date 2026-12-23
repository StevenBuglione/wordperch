import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/task_feed.dart';
import '../../domain/chat_answer.dart';
import '../../domain/chat_attachment.dart';
import '../../domain/wire_values.dart' show items;
import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/shimmer.dart';
import '../../ui/wp_glyph.dart';
import '../chat/answer_text.dart';
import '../chat/phone_passage.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../live/stage/kept.dart';
import 'chips.dart';
import 'desk.dart';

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

class _TurnsState extends State<Turns> {
  final scroll = ScrollController();
  double travel = 0;
  bool byHand = false;
  final away = ValueNotifier(false);
  ChatDesk get desk => widget.desk;

  @override
  void initState() {
    super.initState();
    desk.sent.addListener(latest);
  }

  @override
  void dispose() {
    desk.sent.removeListener(latest);
    scroll.dispose();
    away.dispose();
    super.dispose();
  }

  void latest() {
    if (!scroll.hasClients) return;
    byHand = false;
    unawaited(
      scroll.animateTo(0, duration: motion(context, 420), curve: curve),
    );
  }

  bool moved(ScrollNotification note) {
    if (note.depth != 0) return false;
    if (note is ScrollStartNotification) {
      byHand = note.dragDetails != null;
      travel = 0;
    } else if (note is ScrollUpdateNotification) {
      final delta = note.scrollDelta ?? 0;
      if (travel.sign != delta.sign) travel = 0;
      travel += delta;
      final at = note.metrics.pixels;
      away.value = at > 420;
      if (!byHand && note.dragDetails == null && travel.abs() < 90) {
        return false;
      }
      final busy = desk.focus.hasFocus || desk.hasDraft || desk.answering;
      if (travel > 64 && at > 90 && !busy) desk.writing.value = false;
      if (travel < -28 || at < 24) desk.writing.value = true;
    }
    return false;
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
    final rows = <Widget>[
      if (waiting)
        _Pending(
          chat.feed,
          live,
          widget.colors,
          key: const ValueKey('pending'),
          refresh: chat,
        ),
      if (out != null && !landed)
        _Outgoing(desk, out, key: const ValueKey('outgoing')),
      for (var i = chat.messages.length - 1; i >= 0; i--)
        KeyedSubtree(
          key: ValueKey(chat.messages[i]['id']),
          child: chat.messages[i]['role'] == 'reader'
              ? ReaderWords(
                  bodyText(chat.messages[i]),
                  quotes: [
                    for (final part in items(chat.messages[i], 'context'))
                      if (part['quote'] case final String quote) quote,
                  ],
                )
              : Answer(
                  desk,
                  chat.messages[i],
                  last: i == chat.messages.length - 1 && !waiting,
                  before: questionBefore(chat.messages, i),
                  colors: widget.colors,
                ),
        ),
    ];
    return Stack(
      children: [
        NotificationListener<ScrollNotification>(
          onNotification: moved,
          child: Align(
            alignment: Alignment.topCenter,
            child: ListView.builder(
              controller: scroll,
              reverse: true,
              shrinkWrap: true,
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              padding: EdgeInsets.fromLTRB(
                20,
                widget.top,
                20,
                widget.bottom + 20,
              ),
              itemCount: rows.length,
              itemBuilder: (_, i) => rows[i],
            ),
          ),
        ),
        ValueListenableBuilder(
          valueListenable: away,
          builder: (context, far, child) => Positioned(
            bottom: widget.bottom + 12,
            left: 0,
            right: 0,
            child: IgnorePointer(
              ignoring: !far,
              child: AnimatedScale(
                scale: far ? 1 : .5,
                duration: motion(context, 220),
                curve: curve,
                child: Visibility(visible: far, child: child!),
              ),
            ),
          ),
          child: Center(
            child: GlassSurface(
              child: circle(
                context.words.composerLatest,
                Icons.arrow_downward,
                latest,
                flat: true,
                size: 40,
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class ReaderWords extends StatelessWidget {
  const ReaderWords(this.words, {this.quotes = const [], this.foot, super.key});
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
                borderRadius: BorderRadius.circular(22),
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
  const _Outgoing(this.desk, this.item, {super.key});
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

class _Pending extends StatefulWidget {
  const _Pending(
    this.feed,
    this.id,
    this.colors, {
    required this.refresh,
    super.key,
  });
  final String? id;
  final TaskFeed? feed;
  final Listenable refresh;
  final CoverTint colors;

  @override
  State<_Pending> createState() => _PendingState();
}

class _PendingState extends State<_Pending>
    with SingleTickerProviderStateMixin {
  late final Ticker ticker;
  Duration last = Duration.zero;
  double shown = 0;

  String get full {
    final id = widget.id;
    final feed = widget.feed;
    return id == null || feed == null ? '' : feed.state.answer(id);
  }

  @override
  void initState() {
    super.initState();
    ticker = createTicker(advance)..start().ignore();
  }

  void advance(Duration now) {
    final seconds = (now - last).inMicroseconds / 1e6;
    last = now;
    final goal = full.length;
    if (shown >= goal) return;
    final before = shown.floor();
    shown = math.min(
      goal.toDouble(),
      shown + seconds * math.max(46, (goal - shown) * 5),
    );
    if (shown.floor() != before) setState(() {});
  }

  @override
  void didUpdateWidget(_Pending old) {
    super.didUpdateWidget(old);
    if (old.id != widget.id && old.id != null) shown = 0;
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

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([
      widget.refresh,
      if (widget.feed case final Listenable feed) feed,
    ]),
    builder: (context, _) {
      final body = _visible();
      final id = widget.id;
      final task = id == null || widget.feed == null
          ? null
          : widget.feed!.state.tasks[id];
      final line = task == null
          ? null
          : stepsLine(task, DateTime.now().millisecondsSinceEpoch);
      final label = (line ?? context.words.composerStarting).split(' · ').first;
      return Padding(
        padding: const EdgeInsets.only(top: 14),
        child: AnimatedSize(
          duration: motion(context, 180),
          curve: curve,
          alignment: Alignment.topLeft,
          child: body.isEmpty
              ? Semantics(
                  liveRegion: true,
                  label: label,
                  excludeSemantics: true,
                  child: Shimmer(text(label, 17, tracking: -.15)),
                )
              : SizedBox(
                  width: double.infinity,
                  child: AnswerText(body, 20, book: true),
                ),
        ),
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
    super.key,
  });
  final CoverTint? colors;
  final ChatDesk desk;
  final Json message;
  final bool last;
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
    final task = desk.chat.feed?.state.tasks[message['task']];
    final problem = problemText(message, task);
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
      padding: const EdgeInsets.only(top: 14),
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
          if (problem != null)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: text(problem, 15, color: muted),
            ),
          for (final page in parts(message, 'moments'))
            KeptMoments(items(page, 'items').toList(), colors),
          if (cites.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Wrap(
                spacing: 14,
                children: [
                  for (final cite in cites)
                    PhoneAttribution(
                      (cite['label'] as String).replaceAll(' · ', ', '),
                      cite['quote'] as String?,
                    ),
                ],
              ),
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
                      body.split('\n').firstWhere((s) => s.trim().isNotEmpty),
                    ),
                  ),
                ],
              ),
            ),
          for (final question in next)
            Press(
              question,
              () => unawaited(desk.send(words: question)),
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 11),
                child: Row(
                  children: [
                    Expanded(
                      child: text(
                        question,
                        17,
                        tracking: -.2,
                        color: tone.accent,
                      ),
                    ),
                  ],
                ),
              ),
              grow: false,
              radius: 10,
            ),
        ],
      ),
    );
  }
}
