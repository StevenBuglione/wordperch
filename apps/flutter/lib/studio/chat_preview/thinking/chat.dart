import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../domain/chat_answer.dart';
import '../../../kit.dart';
import '../../../reader/artwork.dart';
import '../../../reader/chat/answer_text.dart';
import '../../../reader/chat/phone_sheet.dart';
import '../../../reader/composer/book_tint.dart';
import '../../../reader/composer/desk.dart';
import '../../../reader/composer/dock.dart';
import '../../../reader/composer/turns.dart';
import '../../../reader/i18n/language.dart';
import '../../../reader/library_session.dart';
import '../../../ui/paper_glow.dart';
import '../../../ui/wp_glyph.dart';
import '../server.dart';
import 'line.dart';
import 'player.dart';
import 'trace.dart';
import 'trail.dart';

const _earlier = (
  question: 'What did her mother always draw on a map?',
  told: 'Read chapter 1',
  body:
      'A compass rose, in the corner. It was how you could tell a map was hers.',
);

class ThinkingChat extends StatefulWidget {
  const ThinkingChat(
    this.session,
    this.book, {
    required this.player,
    required this.server,
    required this.dock,
    required this.sheet,
    required this.lead,
    required super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final TracePlayer player;
  final ChatPreviewState server;
  final ChatDock dock;
  final bool sheet, lead;

  @override
  State<ThinkingChat> createState() => ThinkingChatState();
}

class ThinkingChatState extends State<ThinkingChat>
    with TickerProviderStateMixin {
  late final desk = ChatDesk(
    widget.session,
    consent: () async => true,
    connect: () async {},
    phrase: (_) => '',
  );
  late final Ticker ticker = createTicker(_tick);
  late final unfold = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 420),
    reverseDuration: const Duration(milliseconds: 340),
  );
  late final height = CurvedAnimation(
    parent: unfold,
    curve: const Cubic(.32, .72, 0, 1),
    reverseCurve: const Cubic(.32, .72, 0, 1).flipped,
  );
  final scroll = ScrollController();
  final end = GlobalKey(), lineKey = GlobalKey(), trailKey = GlobalKey();
  final far = ValueNotifier(false);
  Duration last = Duration.zero;
  bool open = false, following = true, asked = false;
  double? _held;
  double _tall = 0;

  TracePlayer get player => widget.player;
  String get _question => player.script.question;

  @override
  void initState() {
    super.initState();
    desk
      ..begin(widget.book)
      ..sent.addListener(_sent);
    height.addListener(_hold);
    ticker.start().ignore();
  }

  @override
  void dispose() {
    ticker.dispose();
    height.dispose();
    unfold.dispose();
    desk.dispose();
    scroll.dispose();
    far.dispose();
    super.dispose();
  }

  Future<void> begin({int? at, bool opened = false}) async {
    while (desk.chat.models == null || desk.book == null) {
      await Future<void>.delayed(const Duration(milliseconds: 30));
    }
    desk.write(player.script.question);
    if (at == null) return;
    widget.server.answer = player;
    unawaited(desk.send());
    await Future<void>.delayed(const Duration(milliseconds: 500));
    if (!mounted) return;
    player.jump(at);
    if (at >= player.script.answers) following = false;
    if (opened) toggle();
  }

  void _sent() {
    widget.server.answer = player;
    setState(() => asked = true);
    if (!player.started) player.now = 0;
    following = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !scroll.hasClients) return;
      unawaited(
        scroll.animateTo(
          scroll.position.maxScrollExtent,
          duration: motion(context, 520),
          curve: const Cubic(.32, .72, 0, 1),
        ),
      );
    });
  }

  void _tick(Duration now) {
    final seconds = math.min((now - last).inMicroseconds / 1e6, .25);
    last = now;
    final wrote = player.body.isNotEmpty;
    player.advance(seconds);
    if (!wrote && player.body.isNotEmpty && open) following = false;
    _follow(seconds);
  }

  double get _room => MediaQuery.sizeOf(context).height;
  double get _foot =>
      desk.height.value + 12 + MediaQuery.viewPaddingOf(context).bottom;

  void _follow(double seconds) {
    final box = end.currentContext?.findRenderObject();
    if (!scroll.hasClients || box is! RenderBox || !box.hasSize) return;
    final over = box.localToGlobal(Offset.zero).dy - (_room - _foot - 18);
    far.value = asked && !following && over > 40;
    if (!following || over <= 0 || scroll.position.isScrollingNotifier.value) {
      return;
    }
    final by = MediaQuery.disableAnimationsOf(context)
        ? over
        : over * (1 - math.exp(-7 * seconds));
    scroll.jumpTo(scroll.offset + by);
  }

  bool _moved(ScrollNotification note) {
    if (note is ScrollStartNotification && note.dragDetails != null) {
      following = false;
    }
    if (note is ScrollEndNotification && !far.value && !open) following = true;
    return false;
  }

  void latest() {
    final box = end.currentContext?.findRenderObject();
    if (box is! RenderBox) return;
    final over = box.localToGlobal(Offset.zero).dy - (_room - _foot - 18);
    unawaited(
      scroll
          .animateTo(
            scroll.offset + over,
            duration: motion(context, 420),
            curve: curve,
          )
          .then((_) => following = true),
    );
  }

  void toggle() {
    if (widget.sheet) {
      return unawaited(
        showChatSheet<void>(
          context,
          'Thinking',
          (inner) => ListenableBuilder(
            listenable: player,
            builder: (context, _) => ListView(
              controller: inner,
              padding: const EdgeInsets.fromLTRB(20, 14, 20, 40),
              children: [Trail(player.trace)],
            ),
          ),
        ),
      );
    }
    final box = lineKey.currentContext?.findRenderObject();
    final top = box is RenderBox ? box.localToGlobal(Offset.zero).dy : 0.0;
    final trail = trailKey.currentContext?.findRenderObject();
    setState(() => open = !open);
    if (!player.trace.working) following = false;
    if (MediaQuery.disableAnimationsOf(context)) {
      unfold.value = open ? 1 : 0;
      return;
    }
    _held = null;
    if (!open && top < 110 && trail is RenderBox) {
      _held = scroll.offset;
      _tall = trail.size.height;
    }
    open ? unfold.forward().ignore() : unfold.reverse().ignore();
  }

  void _hold() {
    final from = _held;
    if (from == null || open || !scroll.hasClients) return;
    scroll.jumpTo(math.max(0, from - _tall * (1 - height.value)));
    if (height.value == 0) _held = null;
  }

  @override
  Widget build(BuildContext context) {
    final edge = MediaQuery.viewPaddingOf(context);
    final tone = Tones.of(context);
    return Material(
      color: tone.navigationCanvas,
      child: BookTint(
        widget.session,
        widget.book.id,
        (context, colors) => Stack(
          fit: StackFit.expand,
          children: [
            IgnorePointer(
              child: Stack(
                fit: StackFit.expand,
                children: [
                  BookLight(
                    widget.session,
                    widget.book,
                    const SizedBox.expand(),
                    navigation: true,
                    dim: .18,
                  ),
                  if (tone == Tones.paper) PaperGlow(colors),
                  AnimatedOpacity(
                    opacity: asked || widget.lead ? .86 : .12,
                    duration: motion(context, 600),
                    child: ColoredBox(color: tone.navigationCanvas),
                  ),
                ],
              ),
            ),
            NotificationListener<ScrollNotification>(
              onNotification: _moved,
              child: ScrollConfiguration(
                behavior: ScrollConfiguration.of(
                  context,
                ).copyWith(scrollbars: false),
                child: ListenableBuilder(
                  listenable: Listenable.merge([player, desk, desk.height]),
                  builder: (context, _) => _turns(context, edge),
                ),
              ),
            ),
            if (!widget.lead)
              Positioned.fill(
                top: edge.top + 64,
                bottom: edge.bottom + 190,
                child: IgnorePointer(
                  child: AnimatedOpacity(
                    opacity: asked ? 0 : 1,
                    duration: motion(context, 220),
                    child: _About(widget.session, widget.book),
                  ),
                ),
              ),
            _latest(context),
            Positioned(
              top: edge.top + 6,
              left: 20,
              right: 20,
              child: ListenableBuilder(
                listenable: desk,
                builder: (context, _) => _Bar(desk),
              ),
            ),
            Positioned.fill(
              bottom: edge.bottom,
              child: ChatDock(
                desk,
                active: true,
                tabs: widget.dock.tabs,
                labels: widget.dock.labels,
                safeBottom: widget.dock.safeBottom,
                talk: () {},
                dock: (_, _) => null,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _turns(BuildContext context, EdgeInsets edge) {
    final top = edge.top + 64 + 14;
    final room = _room - top - _foot - 20;
    final trace = player.trace;
    final body = player.body;
    final saved = player.trace.working
        ? null
        : desk.chat.messages.where((m) => m['role'] == 'assistant').lastOrNull;
    final settled =
        saved != null && !desk.chat.responding && player.trace.state.index > 1;
    return SingleChildScrollView(
      controller: scroll,
      padding: EdgeInsets.fromLTRB(20, top, 20, _foot + 20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (widget.lead) ...[
            ReaderWords(_earlier.question),
            SizedBox(height: 44, child: _EarlierLine(_earlier.told)),
            AnswerText(_earlier.body, 20, book: true),
          ],
          if (asked)
            ConstrainedBox(
              constraints: BoxConstraints(minHeight: room),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _Landing(ReaderWords(player.script.question)),
                  const SizedBox(height: 4),
                  if (!trace.empty || trace.working)
                    _Arrive(
                      wait: .45,
                      ThoughtLine(
                        trace,
                        key: lineKey,
                        open: open,
                        toggle: toggle,
                      ),
                    ),
                  SizeTransition(
                    sizeFactor: height,
                    alignment: Alignment.topCenter,
                    child: FadeTransition(
                      opacity: height,
                      child: ExcludeSemantics(
                        excluding: !open,
                        child: GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          excludeFromSemantics: true,
                          onTap: toggle,
                          child: Padding(
                            key: trailKey,
                            padding: const EdgeInsets.only(top: 4, bottom: 22),
                            child: Trail(trace),
                          ),
                        ),
                      ),
                    ),
                  ),
                  if (settled && trace.state == TraceState.stopped)
                    _Again(() => unawaited(desk.send(words: _question)))
                  else if (settled)
                    Transform.translate(
                      offset: const Offset(0, -10),
                      child: Answer(
                        desk,
                        saved,
                        last: true,
                        fresh: true,
                        before: questionBefore(
                          desk.chat.messages,
                          desk.chat.messages.length - 1,
                        ),
                      ),
                    )
                  else if (body.isNotEmpty)
                    Padding(
                      padding: const EdgeInsets.only(top: 4),
                      child: _Arrive(AnswerText(body, 20, book: true)),
                    ),
                  SizedBox(key: end, width: double.infinity),
                ],
              ),
            ),
        ],
      ),
    );
  }

  Widget _latest(BuildContext context) => ValueListenableBuilder(
    valueListenable: far,
    builder: (context, show, child) => Positioned(
      left: 0,
      right: 0,
      bottom: _foot + 12,
      child: IgnorePointer(
        ignoring: !show,
        child: ExcludeSemantics(
          excluding: !show,
          child: AnimatedOpacity(
            opacity: show ? 1 : 0,
            duration: motion(context, 180),
            child: Center(child: child),
          ),
        ),
      ),
    ),
    child: GlassSurface(
      child: circle(
        context.words.composerLatest,
        Icons.arrow_downward,
        latest,
        flat: true,
        size: 44,
      ),
    ),
  );
}

class _Bar extends StatelessWidget {
  const _Bar(this.desk);
  final ChatDesk desk;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final title = desk.chat.thread?['title'] as String?;
    final name = desk.chat.selected?.label ?? '';
    return SizedBox(
      height: 48,
      child: Row(
        children: [
          GlassSurface(
            child: circle(
              context.words.composerHistory,
              Icons.short_text_rounded,
              () {},
              flat: true,
              size: 46,
            ),
          ),
          Expanded(
            child: Center(
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 8),
                child: _Capsule(
                  title == null,
                  SizedBox(
                    height: 46,
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 16),
                      child: BarTitle(
                        most: 1.2,
                        Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            if (title != null)
                              text(
                                title,
                                16,
                                weight: FontWeight.w600,
                                tracking: -.27,
                                height: 1.22,
                                lines: 1,
                              ),
                            Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                text(
                                  name,
                                  title == null ? 17 : 13.5,
                                  weight: FontWeight.w500,
                                  tracking: -.05,
                                  color: title == null ? white : muted,
                                  height: 1.2,
                                  lines: 1,
                                ),
                                gap(4),
                                WpGlyph(
                                  Icons.expand_more,
                                  size: 12,
                                  color: tone.secondary,
                                ),
                              ],
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
          GlassSurface(
            child: circle(
              context.words.composerFresh,
              Icons.edit_square,
              () {},
              flat: true,
              size: 46,
            ),
          ),
        ],
      ),
    );
  }
}

class _Capsule extends StatelessWidget {
  const _Capsule(this.bare, this.child);
  final bool bare;
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      bare ? child : GlassSurface(child: child);
}

class _About extends StatelessWidget {
  const _About(this.session, this.book);
  final LibrarySession session;
  final CatalogBook book;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    children: [
      BookCover(session, book, 220, lifted: true),
      gap(20),
      text(
        book.title,
        25,
        weight: FontWeight.w700,
        tracking: -.6,
        height: 1.16,
        align: TextAlign.center,
      ),
      gap(5),
      text(
        context.words.composerChapterName(3),
        16,
        color: Tones.of(context).coverCaption,
      ),
    ],
  );
}

class _Again extends StatelessWidget {
  const _Again(this.run);
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Align(
    alignment: AlignmentDirectional.centerStart,
    child: Press(
      context.words.composerAskAgain,
      run,
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 11),
        child: text(
          context.words.composerAskAgain,
          17,
          tracking: -.2,
          color: Tones.of(context).accent,
        ),
      ),
      grow: false,
      radius: 10,
    ),
  );
}

class _EarlierLine extends StatelessWidget {
  const _EarlierLine(this.words);
  final String words;

  @override
  Widget build(BuildContext context) => Row(
    children: [
      text(words, 17, color: muted, tracking: -.15, lines: 1),
      gap(5),
      WpGlyph(
        Icons.chevron_right,
        size: 14,
        color: Tones.of(context).secondary.withValues(alpha: .8),
      ),
    ],
  );
}

class _Landing extends StatelessWidget {
  const _Landing(this.child);
  final Widget child;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: motion(context, 340),
    curve: const Cubic(.3, 1.2, .4, 1),
    builder: (context, t, child) => Transform.translate(
      offset: Offset(0, 46 * (1 - t)),
      child: Opacity(opacity: t.clamp(0.0, 1.0), child: child),
    ),
    child: child,
  );
}

class _Arrive extends StatelessWidget {
  const _Arrive(this.child, {this.wait = 0});
  final Widget child;
  final double wait;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: motion(context, wait > 0 ? 700 : 360),
    curve: Interval(wait, 1),
    builder: (context, t, child) => Opacity(opacity: t, child: child),
    child: child,
  );
}
